import { action, choice, element, row, toggle } from "./controls";
import { allowedFamilies, familyControls, type Catalogue } from "./materials";
import { generate, type Block, type Plan, type Position } from "./model";
import type { Viewport } from "./viewport";

type Edit = (draft: Plan) => void;

export class Selection {
  private first?: Position;
  private last?: Position;
  private adjacent?: Position;
  private blocks: Block[] = [];
  private material = "minecraft:bricks";
  private facing = "north";
  private upper = false;
  private matchingOnly = false;
  private selected?: Block;
  private layer = "openings";

  constructor(
    private viewport: Viewport,
    private catalogue: Catalogue,
    private plan: () => Plan,
    private update: (edit: Edit) => void,
    private configure: (edit: Edit) => void,
  ) {
    viewport.onPick = (block, adjacent, extend) => {
      if (!extend || !this.first) this.first = block.pos;
      this.last = block.pos;
      this.adjacent = adjacent;
      this.selected = block;
      if (block.layer !== "manual") this.layer = block.layer;
      this.material = block.id;
      this.facing = block.properties.facing ?? "north";
      this.upper = (block.properties.half ?? block.properties.type) === "top";
      this.panel();
    };
  }

  sync(blocks: Block[]) {
    this.blocks = blocks;
    if (!this.first || !this.last) return;
    const current = blocks.find((block) =>
      block.pos.every((coordinate, axis) => coordinate === this.last![axis]),
    );
    if (current) this.selected = current;
    this.panel();
  }

  reset() {
    this.first = this.last = this.adjacent = undefined;
    this.selected = undefined;
    element("inspector").hidden = true;
    this.viewport.clearHighlight();
  }

  private contains(position: Position) {
    const first = this.first;
    const last = this.last;
    if (!first || !last) return false;
    return position.every(
      (coordinate, axis) =>
        coordinate >= Math.min(first[axis], last[axis]) &&
        coordinate <= Math.max(first[axis], last[axis]),
    );
  }

  private editable(block: Block) {
    return (
      this.contains(block.pos) &&
      (!this.matchingOnly || block.id === this.selected?.id)
    );
  }

  private replacement(pos: Position, id: string): Block {
    const properties: Record<string, string> = {};
    const shape = this.catalogue.blocks[id]?.shape;
    const half = this.upper ? "top" : "bottom";
    if (shape === "stairs") {
      Object.assign(properties, {
        facing: this.facing,
        half,
        shape: "straight",
        waterlogged: "false",
      });
    } else if (shape === "slab") {
      Object.assign(properties, { type: half, waterlogged: "false" });
    }
    return { id, pos, layer: "manual", properties };
  }

  private patch(changes: Block[]) {
    this.update((draft) => {
      const bySite = new Map(
        draft.edits.map((edit) => [edit.pos.join(), edit]),
      );
      for (const change of changes) bySite.set(change.pos.join(), change);
      draft.edits = [...bySite.values()];
    });
  }

  private replace(id: string) {
    const targets = this.blocks.filter((block) => this.editable(block));
    this.patch(targets.map((block) => this.replacement(block.pos, id)));
  }

  private async regenerate() {
    const original = this.plan();
    const draft = structuredClone(original);
    const source = this.layer;
    if (draft.layers[source].locked) {
      element("notice").textContent = "Unlock this layer before regenerating.";
      return;
    }
    draft.layers[source].seed = (draft.layers[source].seed + 1) >>> 0;
    try {
      const result = await generate(draft, new AbortController().signal);
      if (original !== this.plan()) return;

      const occupied = new Map(
        this.blocks.map((block) => [block.pos.join(), block]),
      );
      const regenerated = new Map(
        result.blocks.map((block) => [block.pos.join(), block]),
      );
      const edits: Block[] = [];
      const coordinates = new Set([...occupied.keys(), ...regenerated.keys()]);
      for (const key of coordinates) {
        const before = occupied.get(key);
        const after = regenerated.get(key);
        if (before?.layer !== source && after?.layer !== source) continue;
        const position = before?.pos ?? after!.pos;
        if (!this.contains(position) || before?.layer === "manual") continue;
        edits.push(after ?? this.replacement(position, ""));
      }
      this.patch(edits);
    } catch (error) {
      element("notice").textContent = String(error);
    }
  }

  private panel() {
    if (!this.first || !this.last || !this.selected || !this.adjacent) return;
    this.viewport.highlight(this.first, this.last);
    const panel = element("inspector");
    panel.hidden = false;
    const families = allowedFamilies(this.catalogue, this.plan());
    const options = families.flatMap((name) =>
      Object.values(this.catalogue.families[name]),
    );
    if (!options.includes(this.material)) this.material = options[0];

    const selected = this.blocks.filter((block) => this.editable(block));
    const title = document.createElement("strong");
    title.textContent = `${selected.length} blocks · ${this.last.join(", ")}`;
    panel.replaceChildren(
      row(
        title,
        action("Close", () => this.reset()),
      ),
      this.selected.id + " · " + this.selected.layer,
      choice("Replacement material", options, this.material, (material) => {
        this.material = material;
        this.panel();
      }),
    );

    const familyNames = Object.keys(this.catalogue.families).filter((name) =>
      Object.values(this.catalogue.families[name]).includes(this.selected!.id),
    );
    const group = document.createElement("details");
    const summary = document.createElement("summary");
    summary.textContent = "Building materials";
    const related = new Set(
      Object.values(this.catalogue.roles)
        .filter((names) => names.some((name) => familyNames.includes(name)))
        .flat(),
    );
    group.append(
      summary,
      familyControls(
        this.catalogue,
        this.plan(),
        this.configure,
        [...related].filter((name) => !familyNames.includes(name)),
      ),
    );
    panel.append(
      familyControls(this.catalogue, this.plan(), this.configure, familyNames),
      group,
    );

    const apply = action("Apply replacement", () =>
      this.replace(this.material),
    );
    apply.className = "primary";
    apply.disabled = selected.length === 0;
    const hint = document.createElement("p");
    hint.textContent =
      "Apply the replacement to the selected blocks, or add the material to the adjacent cell.";

    const shape = this.catalogue.blocks[this.material].shape;
    if (shape === "stairs") {
      panel.append(
        choice(
          "Facing",
          ["north", "east", "south", "west"],
          this.facing,
          (value) => {
            this.facing = value;
          },
        ),
      );
    }
    if (shape !== "full") {
      panel.append(
        toggle("Top half", this.upper, (value) => {
          this.upper = value;
        }),
      );
    }
    panel.append(
      toggle("Only matching blocks", this.matchingOnly, (value) => {
        this.matchingOnly = value;
        this.panel();
      }),
      hint,
      row(
        apply,
        action("Remove", () => this.replace("")),
      ),
      row(
        action("Add adjacent", () =>
          this.patch([this.replacement(this.adjacent!, this.material)]),
        ),
        action("Lock", () => this.patch(selected)),
      ),
      action("Restore generated region", () => {
        this.update((draft) => {
          draft.edits = draft.edits.filter(
            (block) => !this.contains(block.pos),
          );
        });
      }),
      choice(
        "Local variation",
        Object.keys(this.plan().layers),
        this.layer,
        (layer) => {
          this.layer = layer;
        },
      ),
      action("Regenerate selection", () => this.regenerate()),
    );
  }
}
