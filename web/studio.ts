import { sessionControls } from "./sessions";
import { element, saveFile } from "./controls";
import { materials, quantities, type Catalogue } from "./materials";
import { Drawing } from "./drawing";
import { Editor, type Project } from "./editor";
import { generate, type Design, type Plan } from "./model";
import { settings } from "./settings";
import { Selection } from "./selection";
import { Viewport } from "./viewport";

const catalogue: Catalogue = await fetch("/catalogue.json").then((response) =>
  response.json(),
);
const editor = new Editor();
const drawing = new Drawing(() => editor.plan, configure);
const planView = element("plan");
const viewport = new Viewport(element("view"));
const selection = new Selection(
  viewport,
  catalogue,
  () => editor.plan,
  update,
  configure,
);
const cut = element<HTMLInputElement>("cut");
const slice = element<HTMLInputElement>("slice");
const notice = element("notice");
const filename = element<HTMLInputElement>("name");
const file = element<HTMLInputElement>("file");
const undo = element<HTMLButtonElement>("undo");
const redo = element<HTMLButtonElement>("redo");
const exportButton = element<HTMLButtonElement>("export");
let active: AbortController | undefined;
let displayed: Design | undefined;
let displayedPlan: Plan | undefined;

function update(change: (draft: Plan) => void) {
  editor.change(change);
  void refresh();
}

function configure(change: (draft: Plan) => void) {
  const proposed = structuredClone(editor.plan);
  change(proposed);
  void refresh(false, proposed);
}

function controls() {
  undo.disabled = !editor.canUndo;
  redo.disabled = !editor.canRedo;
  materials(catalogue, editor.plan, configure, displayed?.palette);
  settings(
    editor,
    configure,
    displayedPlan === editor.plan ? displayed?.blocks : undefined,
  );
  element("alternative-position").textContent =
    `${editor.alternativeIndex + 1} / ${editor.alternativeCount}`;
  element<HTMLButtonElement>("previous-alternative").disabled =
    editor.alternativeIndex === 0;
  const next = element<HTMLButtonElement>("next-alternative");
  next.disabled = !editor.plan.cells.length;
  next.title =
    editor.alternativeIndex + 1 === editor.alternativeCount
      ? "Generate a new alternative"
      : "Show the next saved alternative";
}

function changedLayers(previous: Design, current: Design): string[] {
  const old = new Map(
    previous.blocks.map((block) => [block.pos.join(), block]),
  );
  const changed = new Set<string>();
  for (const block of current.blocks) {
    const key = block.pos.join();
    const before = old.get(key);
    if (
      !before ||
      before.id !== block.id ||
      before.layer !== block.layer ||
      JSON.stringify(before.properties) !== JSON.stringify(block.properties)
    ) {
      changed.add(block.layer);
      if (before) changed.add(before.layer);
    }
    old.delete(key);
  }
  for (const removed of old.values()) changed.add(removed.layer);
  return [...changed];
}

async function refresh(fit = false, proposed?: Plan, navigation?: Project) {
  function commit() {
    if (navigation) {
      editor.project = navigation;
      selection.reset();
    } else if (proposed) editor.acceptConfiguration(proposed);
  }
  active?.abort();
  const task = new AbortController();
  active = task;
  const plan = proposed ?? editor.plan;
  controls();
  drawing.sync();

  const progress = element("progress");
  const stage = element("stage");
  progress.hidden = false;
  notice.textContent = "";
  exportButton.disabled = true;
  stage.textContent = "Designing…";

  try {
    if (!plan.cells.length) {
      await viewport.show([], task.signal, () => {}, false);
      commit();
      displayed = undefined;
      displayedPlan = undefined;
      controls();
      drawing.sync();
      element("summary").textContent = "Draw an interior to begin";
      return;
    }
    const result = await generate(plan, task.signal);
    const warnings = result.warnings;
    if (displayed) {
      const changes = changedLayers(displayed, result);
      const affected = changes.filter((key) => plan.layers[key]?.locked);
      if (affected.length) {
        warnings.push(
          `Changed dependencies affect locked settings for ${affected.join(", ")}.`,
        );
      }
      element("changes").textContent = changes.length
        ? `Updated ${changes.join(", ")}`
        : "";
    }
    const height = result.blocks.at(-1)?.pos[1] ?? 0;
    const fullHeight = slice.value === slice.max;
    slice.max = String(height);
    if (fullHeight) slice.value = slice.max;
    const visible = result.blocks.filter((block) => {
      if (cut.checked && ["roof", "details"].includes(block.layer))
        return false;
      return block.pos[1] <= slice.valueAsNumber;
    });
    await viewport.show(
      visible,
      task.signal,
      (text) => {
        stage.textContent = text;
      },
      fit || !displayed,
    );
    commit();
    displayed = result;
    displayedPlan = editor.plan;
    controls();
    selection.sync(result.blocks);
    quantities(result.blocks, catalogue);
    drawing.sync(result.zones, result.ports);
    element("summary").textContent =
      `${result.blocks.length.toLocaleString()} blocks`;
    notice.textContent = warnings.join(" ");
    exportButton.disabled = result.blocks.length === 0;
  } catch (error) {
    if (!task.signal.aborted) {
      notice.textContent =
        error instanceof Error ? error.message : String(error);
      if (proposed) {
        controls();
        drawing.sync(displayed?.zones, displayed?.ports);
      }
    }
  } finally {
    if (active === task) {
      progress.hidden = true;
      exportButton.disabled =
        displayedPlan !== editor.plan || !displayed?.blocks.length;
    }
  }
}

async function exportStructure() {
  const name = filename.value.trim();
  if (!name || /[^a-zA-Z0-9 _-]/.test(name)) {
    notice.textContent =
      "Use letters, digits, spaces, hyphens or underscores in the filename.";
    return;
  }

  const unresolved =
    displayed && editor.plan.layers.openings.enabled
      ? editor.plan.ports.length - displayed.ports.length
      : 0;
  const warning =
    unresolved > 0
      ? `${unresolved} requested opening(s) could not be placed. `
      : "";
  const accepted = confirm(
    warning +
      "Use a Schematicannon mode that skips air. Replace with air can erase machinery inside the footprint. Export now?",
  );
  if (!accepted || !displayed) return;

  try {
    const result = await generate(
      editor.plan,
      new AbortController().signal,
      true,
    );
    if (!result.nbt || changedLayers(displayed, result).length) {
      throw new Error(
        "The design changed. Review the preview before exporting.",
      );
    }
    const bytes = Uint8Array.from(atob(result.nbt), (character) =>
      character.charCodeAt(0),
    );
    saveFile(name + ".nbt", new Blob([bytes]));
  } catch (error) {
    notice.textContent = error instanceof Error ? error.message : String(error);
  }
}

cut.onchange = slice.onchange = () => refresh();
element("mode").onclick = () => {
  planView.hidden = !planView.hidden;
  element("mode").textContent = planView.hidden ? "Draw plan" : "View 3D";
  if (planView.hidden) viewport.fit();
  else drawing.fit();
};
element("fit").onclick = () => {
  if (planView.hidden) viewport.fit();
  else drawing.fit();
};
function navigate(direction: -1 | 1) {
  const target = editor.alternative(direction);
  if (target) void refresh(false, target.plan, target);
}
element("previous-alternative").onclick = () => navigate(-1);
element("next-alternative").onclick = () => navigate(1);
exportButton.onclick = exportStructure;
element("cancel").onclick = () => {
  active?.abort();
  notice.textContent = "Preview cancelled. Undo or change settings to resume.";
};
undo.onclick = () => {
  editor.undo();
  void refresh();
};
redo.onclick = () => {
  editor.redo();
  void refresh();
};
const projectMenu = element<HTMLDetailsElement>("project-menu");
document.addEventListener("pointerdown", (event) => {
  if (!projectMenu.contains(event.target as Node)) projectMenu.open = false;
});
projectMenu.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    projectMenu.open = false;
    projectMenu.querySelector("summary")?.focus();
  }
});

element("save").onclick = () => {
  projectMenu.open = false;
  const data = JSON.stringify(editor.project, null, 2);
  saveFile(
    filename.value + ".json",
    new Blob([data], { type: "application/json" }),
  );
};
async function openProject(project: Project, name?: string) {
  if (project.plan?.cells?.length) {
    await generate(project.plan, new AbortController().signal);
  }
  editor.open(project);
  selection.reset();
  if (name) filename.value = name;
  await refresh(true);
}

sessionControls(() => editor.project, openProject);
const codeDialog = element<HTMLDialogElement>("design-code-dialog");
const codeText = element<HTMLTextAreaElement>("design-code-text");
const codeMessage = element("design-code-message");
element("design-code").onclick = () => {
  projectMenu.open = false;
  const bytes = new TextEncoder().encode(JSON.stringify(editor.project));
  const chunks: string[] = [];
  for (let offset = 0; offset < bytes.length; offset += 8192) {
    chunks.push(String.fromCharCode(...bytes.subarray(offset, offset + 8192)));
  }
  codeText.value = btoa(chunks.join(""));
  codeMessage.textContent = "";
  codeDialog.showModal();
  codeText.select();
};
element("copy-code").onclick = async () => {
  codeText.select();
  try {
    await navigator.clipboard.writeText(codeText.value);
    codeMessage.textContent = "Copied.";
  } catch {
    codeMessage.textContent =
      "The code is selected. Use your keyboard to copy it.";
  }
};
element("open-code").onclick = async () => {
  try {
    const bytes = Uint8Array.from(atob(codeText.value), (character) =>
      character.charCodeAt(0),
    );
    let payload: ArrayBufferLike = bytes.buffer;
    if (bytes[0] === 0x1f && bytes[1] === 0x8b) {
      const compressed = new Blob([bytes]).stream();
      payload = await new Response(
        compressed.pipeThrough(new DecompressionStream("gzip")),
      ).arrayBuffer();
    }
    const json = new TextDecoder("utf-8", { fatal: true }).decode(payload);
    await openProject(JSON.parse(json));
    codeDialog.close();
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    codeMessage.textContent = `Could not open this design code. ${detail}`;
  }
};
element("open").onclick = () => {
  projectMenu.open = false;
  file.click();
};
file.onchange = async () => {
  const source = file.files?.[0];
  if (!source) return;
  try {
    await openProject(
      JSON.parse(await source.text()),
      source.name.replace(/\.json$/i, ""),
    );
  } catch (error) {
    notice.textContent = error instanceof Error ? error.message : String(error);
  } finally {
    file.value = "";
  }
};
void refresh(true);
