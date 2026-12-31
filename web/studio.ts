import { generate, initialPlan } from "./model";
import { Viewport } from "./viewport";

function element<T extends HTMLElement = HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) throw new Error(`Missing control ${id}`);
  return node as T;
}

const plan = initialPlan();
const viewport = new Viewport(element("view"));
const profile = element<HTMLSelectElement>("profile");
const profiles = [
  "Manufacturing",
  "Steam",
  "Refinery",
  "Sawmill",
  "Warehouse",
  "Railway",
  "Service",
];
for (const name of profiles) profile.add(new Option(name));

let active: AbortController | undefined;

function download(data: string) {
  const name = element<HTMLInputElement>("name").value.trim();
  if (!name || /[^a-zA-Z0-9 _-]/.test(name)) {
    throw new Error(
      "Use letters, digits, spaces, hyphens or underscores in the filename.",
    );
  }
  const bytes = Uint8Array.from(atob(data), (character) =>
    character.charCodeAt(0),
  );
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([bytes]));
  link.download = name + ".nbt";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

async function refresh(exportFile = false) {
  active?.abort();
  const task = new AbortController();
  active = task;

  const progress = element("progress");
  const notice = element("notice");
  const stage = element("stage");
  progress.hidden = false;
  notice.textContent = "";
  stage.textContent = "Designing…";
  plan.profile = profile.value;

  try {
    const result = await generate(plan, task.signal, exportFile);
    await viewport.show(
      result.blocks,
      task.signal,
      (text) => {
        stage.textContent = text;
      },
      true,
    );
    element("summary").textContent =
      `${result.blocks.length.toLocaleString()} blocks`;
    notice.textContent = result.warnings.join(" ");
    if (result.nbt) download(result.nbt);
  } catch (error) {
    if (!task.signal.aborted) notice.textContent = String(error);
  } finally {
    if (active === task) progress.hidden = true;
  }
}

element("fit").onclick = () => viewport.fit();
element("generate").onclick = () => refresh();
element("export").onclick = () => refresh(true);
element("cancel").onclick = () => active?.abort();
void refresh();
