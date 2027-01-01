import { action, choice, element, row, toggle } from "./controls";
import type { Block, Plan } from "./model";

interface Production {
  process: string;
  batch: number;
  ingredients: string[];
}

export interface Catalogue {
  optional?: string[];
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

type Configure = (change: (draft: Plan) => void) => void;

export function allowedFamilies(catalogue: Catalogue, plan: Plan) {
  const optional = new Set(catalogue.optional);
  return (
    plan.permitted ??
    Object.keys(catalogue.families).filter((name) => !optional.has(name))
  ).filter((name) => Object.hasOwn(catalogue.families, name));
}

export function familyControls(
  catalogue: Catalogue,
  plan: Plan,
  update: Configure,
  names: string[],
  bulk = false,
) {
  const container = document.createElement("div");
  const permitted = new Set(allowedFamilies(catalogue, plan));
  const optional = new Set(catalogue.optional);
  const groups = Object.values(catalogue.roles).map((ids) =>
    ids.filter((id) => permitted.has(id)),
  );
  function set(ids: string[], enabled: boolean) {
    update((draft) => {
      const next = new Set(permitted);
      for (const id of ids) {
        if (enabled) next.add(id);
        else next.delete(id);
      }
      draft.permitted = [...next];
      for (const [role, id] of Object.entries(draft.palette)) {
        if (!next.has(id)) delete draft.palette[role];
      }
    });
  }
  const matches = new Set(names);
  if (bulk && names.length) {
    const disable = action("Disable matches", () => set(names, false));
    disable.disabled = groups.some((group) =>
      group.every((id) => matches.has(id)),
    );
    container.append(
      row(
        disable,
        action("Enable matches", () => set(names, true)),
      ),
    );
  }
  for (const name of names) {
    const control = toggle(
      name + (optional.has(name) ? " †" : ""),
      permitted.has(name),
      (enabled) => set([name], enabled),
    );
    control.title = "Allow this family throughout the building";
    control.querySelector("input")!.disabled = groups.some(
      (group) => group.length === 1 && group[0] === name,
    );
    container.append(control);
  }
  return container;
}

export function materials(
  catalogue: Catalogue,
  plan: Plan,
  update: Configure,
  resolved?: Record<string, string>,
) {
  const palette = element("palette");
  const permitted = new Set(allowedFamilies(catalogue, plan));
  const hint = document.createElement("p");
  hint.textContent =
    "Manual choices stay fixed. Choose Auto to vary a material again.";
  palette.replaceChildren(
    action("Next color palette", () =>
      update((draft) => {
        draft.palette_seed = ((draft.palette_seed ?? 0) + 1) >>> 0;
      }),
    ),
    hint,
  );
  for (const [role, options] of Object.entries(catalogue.roles)) {
    const available = options.filter((name) => permitted.has(name));
    const control = choice(
      role === "brick" ? "Walls" : role,
      ["", ...available],
      plan.palette[role] ?? "",
      (value) => {
        update((draft) => {
          if (value) draft.palette[role] = value;
          else delete draft.palette[role];
        });
      },
    );
    const current = resolved?.[role] ?? available[0];
    control.querySelector("option")!.textContent = plan.palette[role]
      ? "Auto"
      : "Auto · " + current?.replaceAll("_", " ");
    palette.append(control);
  }
  const search = element<HTMLInputElement>("family-search");
  const render = () => {
    const term = search.value.trim().toLowerCase().replaceAll(" ", "_");
    const names = Object.keys(catalogue.families).filter((name) =>
      name.includes(term),
    );
    element("permitted").replaceChildren(
      names.length
        ? familyControls(catalogue, plan, update, names, !!term)
        : "No matching families",
    );
  };
  search.oninput = render;
  render();
}
