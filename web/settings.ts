import {
  action,
  choice,
  element,
  field,
  integer,
  row,
  toggle,
} from "./controls";
import { applySeed, type Editor } from "./editor";
import type { Block, Plan } from "./model";

import { profiles } from "./model";
const options: Record<string, [string, string, number]> = {
  shell: ["Masonry", "Bay width adjustment", -3],
  roof: ["Roof", "Run per rise", 1],
  openings: ["Openings", "Window coverage (%)", 0],
  foundation: ["Foundation", "Stone courses", 1],
  supports: ["Trusses", "Max panel width", 2],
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

  const controls = row(
    field("Global seed", input),
    action("Apply seed", commit),
    action("Random", () =>
      apply(crypto.getRandomValues(new Uint32Array(1))[0]),
    ),
  );
  controls.classList.add("seed-controls");
  return controls;
}

export function settings(editor: Editor, update: Update, preview?: Block[]) {
  const plan = editor.plan;
  const basic = element("settings");
  basic.replaceChildren(
    seedField(plan.seed ?? 0, (seed) =>
      update((draft) => applySeed(draft, seed)),
    ),
    choice("Profile", Object.keys(profiles), plan.profile.name, (value) => {
      update((draft) => {
        draft.profile = structuredClone(profiles[value]);
        for (const port of draft.ports) {
          if (!port.profileDefault || draft.layers.openings.locked) continue;
          Object.assign(port, draft.profile.entrance);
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
    );
    if (key === "details") {
      fields.append(
        choice(
          "Exterior side",
          ["Auto", "North", "East", "South", "West"],
          plan.stacks?.side ?? "Auto",
          (side) =>
            update((draft) => {
              (draft.stacks ??= {}).side = side;
            }),
        ),
        choice(
          "Shaft size",
          ["Auto", "Compact", "Wide"],
          plan.stacks?.size ?? "Auto",
          (size) =>
            update((draft) => {
              (draft.stacks ??= {}).size = size;
            }),
        ),
        integer("Min gap between shafts", plan.stacks?.gap || 1, 1, (gap) =>
          update((draft) => {
            (draft.stacks ??= {}).gap = gap;
          }),
        ),
        integer(
          "Exterior depth (0 uses wall allowance)",
          plan.stacks?.yard_depth ?? 0,
          0,
          (depth) =>
            update((draft) => {
              (draft.stacks ??= {}).yard_depth = depth;
            }),
        ),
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
      const status = document.createElement("p");
      const columns = preview?.filter(
        (block) => block.layer === "supports" && block.pos[1] === 1,
      ).length;
      status.textContent =
        layer.enabled && columns !== undefined
          ? columns
            ? `${columns} floor columns`
            : plan.columns
              ? "No columns needed at this span. Set 0 for automatic columns."
              : "Roof bracing only. Allow columns to reach the floor."
          : "Automatic spans tighten in tall halls.";
      fields.append(status);
      fields.append(
        choice(
          "Support material",
          ["Auto", "Timber", "Metal", "Masonry"],
          plan.framing?.material ?? "Auto",
          (material) =>
            update((draft) => {
              (draft.framing ??= {}).material = material;
            }),
        ),
        choice(
          "Frame type",
          ["Auto", "Beam", "Warren", "Pratt"],
          plan.framing?.style ?? "Auto",
          (style) =>
            update((draft) => {
              (draft.framing ??= {}).style = style;
            }),
        ),
        integer(
          "Max frame spacing (0 uses bays)",
          plan.framing?.spacing ?? 0,
          0,
          (spacing) =>
            update((draft) => {
              (draft.framing ??= {}).spacing = spacing;
            }),
        ),
        integer("Chord depth (0 auto)", plan.framing?.depth ?? 0, 0, (depth) =>
          update((draft) => {
            (draft.framing ??= {}).depth = depth;
          }),
        ),
        integer("Max span (0 auto)", plan.framing?.span ?? 0, 0, (span) =>
          update((draft) => {
            (draft.framing ??= {}).span = span;
          }),
        ),
        toggle(
          "Spread footings (3 × 3)",
          plan.framing?.spread_footings ?? false,
          (enabled) => {
            update((draft) => {
              const framing = (draft.framing ??= {});
              framing.spread_footings = enabled;
              if (enabled) {
                draft.columns = true;
              }
            });
          },
        ),
        toggle("Allow columns inside", plan.columns, (enabled) => {
          update((draft) => {
            draft.columns = enabled;
            if (!enabled && draft.framing)
              draft.framing.spread_footings = false;
          });
        }),
      );
    }
    const lock = toggle("Lock blocks and settings", layer.locked, (value) => {
      update((draft) => {
        draft.layers[key].locked = value;
        if (value) draft.layers[key].frozen_seed = draft.seed ?? 0;
        else delete draft.layers[key].frozen_seed;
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
