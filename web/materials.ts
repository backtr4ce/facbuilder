import { choice, element, row, toggle } from "./controls";
import type { Block, Plan } from "./model";

interface Production {
  process: string;
  batch: number;
  ingredients: string[];
}

export interface Catalogue {
  supply: Record<string, Production>;
  roles: Record<string, string[]>;
  families: Record<string, Record<string, string>>;
  blocks: Record<
    string,
    {
      shape: "full" | "slab" | "stairs";

      state: { variants?: Record<string, unknown> };
    }
  >;
}

type Quantities = Map<string, number>;

function add(items: Quantities, name: string, quantity: number) {
  items.set(name, (items.get(name) ?? 0) + quantity);
}

function estimate(items: Quantities, catalogue: Catalogue) {
  const inputs: Quantities = new Map();
  const unresolved: Quantities = new Map();

  function expand(name: string, count: number, path: string[]) {
    if (path.includes(name) || name.startsWith("#")) {
      add(unresolved, name, count);
      return;
    }
    const route = catalogue.supply[name];
    if (!route) {
      add(unresolved, name, count);
      return;
    }
    if (route.process === "harvest") {
      add(inputs, name, count);
      return;
    }
    // Count repeated ingredients before rounding to whole production batches.
    const batches = Math.ceil(count / route.batch);
    const required: Quantities = new Map();
    for (const item of route.ingredients) add(required, item, batches);
    for (const [source, quantity] of required)
      expand(source, quantity, [...path, name]);
  }

  for (const [name, count] of items) expand(name, count, []);
  return { inputs, unresolved };
}

function list(name: string, quantities: Quantities) {
  const group = document.createElement("details");
  const heading = document.createElement("summary");
  heading.textContent = name;
  group.append(heading);
  if (!quantities.size) group.append("None");
  for (const [id, count] of [...quantities].sort((a, b) => b[1] - a[1])) {
    const label = document.createElement("span");
    label.textContent = id;
    const amount = document.createElement("strong");
    amount.textContent = count.toLocaleString();
    group.append(row(label, amount));
  }
  return group;
}

export function quantities(blocks: Block[], catalogue: Catalogue) {
  const items: Quantities = new Map();
  for (const block of blocks) add(items, block.id, 1);
  const { inputs, unresolved } = estimate(items, catalogue);
  const parts = list("Placed blocks", items);
  parts.open = true;
  element("requirements").replaceChildren(
    parts,
    list("Estimated inputs if recipes are enabled", inputs),
    list("Unresolved tags or conversions", unresolved),
  );
}

export function materials(
  catalogue: Catalogue,
  plan: Plan,
  update: (change: (draft: Plan) => void) => void,
) {
  const palette = element("palette");
  const permission = element("permitted");
  palette.replaceChildren();
  permission.replaceChildren();
  const permitted = plan.permitted ?? Object.keys(catalogue.families);

  for (const [role, options] of Object.entries(catalogue.roles)) {
    const available = options.filter((option) => permitted.includes(option));
    const selected = plan.palette[role] ?? options[0];
    palette.append(
      choice(role, available, selected, (value) => {
        update((draft) => {
          draft.palette[role] = value;
        });
      }),
    );
  }

  for (const name of Object.keys(catalogue.families)) {
    const allowed = permitted.includes(name);
    const control = toggle(name, allowed, (enabled) => {
      update((draft) => {
        const next = enabled
          ? [...permitted, name]
          : permitted.filter((item) => item !== name);
        draft.permitted = next;
        for (const [role, options] of Object.entries(catalogue.roles)) {
          const current = draft.palette[role] ?? options[0];
          if (!next.includes(current)) {
            draft.palette[role] = options.find((option) =>
              next.includes(option),
            )!;
          }
        }
      });
    });
    const required = Object.values(catalogue.roles).some((choices) => {
      const available = choices.filter((choice) => permitted.includes(choice));
      return available.length === 1 && available[0] === name;
    });
    control.querySelector("input")!.disabled = required;
    permission.append(control);
  }
}
