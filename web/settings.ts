import { action, choice, element, integer, row, toggle } from "./controls";
import type { Editor } from "./editor";
import type { Plan } from "./model";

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

export function settings(editor: Editor, update: Update, refresh: () => void) {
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
      row(
        integer("Seed", layer.seed, 0, (value) => {
          update((draft) => {
            draft.layers[key].seed = value >>> 0;
          });
        }),
        action("Regenerate", () => {
          update((draft) => {
            draft.layers[key].seed = (layer.seed + 1) >>> 0;
          });
        }),
      ),
    );
    if (key === "supports") {
      fields.append(
        toggle("Allow columns inside", plan.columns, (enabled) => {
          update((draft) => {
            draft.columns = enabled;
          });
        }),
      );
    }
    group.append(
      summary,
      fields,
      toggle("Lock settings", layer.locked, (value) => {
        update((draft) => {
          draft.layers[key].locked = value;
        });
      }),
    );
    layers.append(group);
  }

  const alternatives = element("alternatives");
  alternatives.replaceChildren();
  editor.project.alternatives.forEach((candidate, index) => {
    const title = `${candidate.profile} · ${candidate.layers.shell.seed} / ${candidate.layers.roof.seed}`;
    alternatives.append(
      row(
        action(title, () => {
          editor.compare(index);
          refresh();
        }),
        action("Remove", () => {
          editor.project.alternatives.splice(index, 1);
          refresh();
        }),
      ),
    );
  });
}
