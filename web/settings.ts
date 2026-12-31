import {
  action,
  choice,
  element,
  field,
  integer,
  row,
  toggle,
} from "./controls";
import type { Editor } from "./editor";
import type { Block, Plan } from "./model";

const profiles = [
  "Manufacturing",
  "Steam",
  "Refinery",
  "Sawmill",
  "Warehouse",
  "Railway",
  "Service",
];

const options: Record<string, [string, string, number]> = {
  shell: ["Masonry", "Bay width adjustment", -3],
  roof: ["Roof", "Run per rise", 1],
  openings: ["Openings", "Window coverage (%)", 0],
  foundation: ["Foundation", "Stone courses", 1],
  supports: ["Trusses", "Brace spacing", 2],
  floor: ["Floor", "Joint spacing", 2],
  partitions: ["High partitions", "Drop", 1],
  details: ["Chimneys", "Stack height", 4],
};

type Update = (change: (plan: Plan) => void) => void;

const maxSeed = 0xffffffff;

function seedField(seed: number, apply: (seed: number) => void) {
  const input = document.createElement("input");
  input.type = "number";
  input.min = "0";
  input.max = String(maxSeed);
  input.step = "1";
  input.required = true;
  input.valueAsNumber = seed;

  const commit = () => {
    if (input.reportValidity()) apply(input.valueAsNumber);
  };
  input.onkeydown = (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      commit();
    }
  };

  return row(field("Seed", input), action("Apply seed", commit));
}

export function settings(editor: Editor, update: Update, preview?: Block[]) {
  const plan = editor.plan;
  const basic = element("settings");
  basic.replaceChildren(
    choice("Profile", profiles, plan.profile, (value) => {
      update((draft) => {
        draft.profile = value;
        for (const port of draft.ports) {
          if (!port.profileDefault || draft.layers.openings.locked) continue;
          if (value === "Railway") {
            Object.assign(port, { kind: "Rail", width: 7, height: 6 });
          } else if (value === "Service") {
            Object.assign(port, { kind: "Pedestrian", width: 2, height: 3 });
          } else {
            Object.assign(port, { kind: "Freight", width: 5, height: 5 });
          }
        }
      });
    }),
    row(
      integer("Clear height", plan.clearance, 2, (value) => {
        update((draft) => {
          draft.clearance = value;
        });
      }),
      integer("Wall allowance", plan.allowance, 1, (value) => {
        update((draft) => {
          draft.allowance = value;
        });
      }),
    ),
    toggle("Expand by one exterior course", plan.expand, (value) => {
      update((draft) => {
        draft.expand = value;
      });
    }),
    row(
      integer("Window height", plan.windows, 1, (value) => {
        update((draft) => {
          draft.windows = value;
        });
      }),
      choice(
        "Detail",
        ["Simple", "Standard", "Ornate"],
        ["Simple", "Standard", "Ornate"][plan.complexity],
        (value) => {
          update((draft) => {
            draft.complexity = ["Simple", "Standard", "Ornate"].indexOf(value);
          });
        },
      ),
    ),
  );

  const layers = element("layers");
  const expanded = layers.querySelector("details[open]")?.id;
  layers.replaceChildren();
  for (const [key, [title, parameter, minimum]] of Object.entries(options)) {
    const layer = plan.layers[key];
    const group = document.createElement("details");
    group.id = key;
    group.open = expanded === key;
    group.name = "layers";
    const summary = document.createElement("summary");
    summary.textContent =
      title + (layer.locked ? " · locked" : layer.enabled ? "" : " · off");

    const fields = document.createElement("fieldset");
    fields.disabled = layer.locked;
    fields.append(
      toggle("Enabled", layer.enabled, (value) => {
        update((draft) => {
          draft.layers[key].enabled = value;
        });
      }),
      integer(parameter, layer.amount, minimum, (value) => {
        update((draft) => {
          draft.layers[key].amount = value;
        });
      }),
      seedField(layer.seed, (seed) => {
        if (seed === layer.seed) return;
        update((draft) => {
          draft.layers[key].seed = seed;
        });
      }),
      action("Regenerate", () => {
        update((draft) => {
          draft.layers[key].seed = layer.seed === maxSeed ? 0 : layer.seed + 1;
        });
      }),
    );
    if (key === "details") {
      fields.append(
        integer(
          "Chimney count (0 uses profile)",
          layer.count ?? 0,
          0,
          (count) => {
            update((draft) => {
              draft.layers.details.count = count || null;
            });
          },
        ),
        choice(
          "Chimney placement",
          ["On roof", "Beside building"],
          layer.beside ? "Beside building" : "On roof",
          (value) => {
            update((draft) => {
              draft.layers.details.beside = value === "Beside building";
            });
          },
        ),
      );
    }
    if (key === "supports") {
      fields.append(
        toggle("Allow columns inside", plan.columns, (enabled) => {
          update((draft) => {
            draft.columns = enabled;
          });
        }),
      );
    }
    const lock = toggle("Lock blocks and settings", layer.locked, (value) => {
      update((draft) => {
        draft.layers[key].locked = value;
        draft.locked_blocks ??= {};
        if (value && preview) {
          draft.locked_blocks[key] = preview.filter(
            (block) => block.layer === key,
          );
        } else {
          delete draft.locked_blocks[key];
        }
      });
    });
    lock.querySelector("input")!.disabled = !layer.locked && !preview;
    group.append(summary, fields, lock);
    layers.append(group);
  }
}
