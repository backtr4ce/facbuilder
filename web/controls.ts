export function element<T extends HTMLElement = HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) throw new Error(`Missing control ${id}`);
  return node as T;
}

export function action(label: string, run: () => void) {
  const button = document.createElement("button");
  button.textContent = label;
  button.onclick = run;
  return button;
}

export function field(label: string, input: HTMLElement) {
  const wrapper = document.createElement("label");
  wrapper.append(label, input);
  return wrapper;
}

export function integer(
  title: string,
  value: number,
  minimum: number,
  change: (value: number) => void,
) {
  const input = document.createElement("input");
  input.type = "number";
  input.min = String(minimum);
  input.valueAsNumber = value;
  input.onchange = () => {
    if (
      !Number.isSafeInteger(input.valueAsNumber) ||
      input.valueAsNumber < minimum
    ) {
      input.valueAsNumber = value;
      return;
    }
    value = input.valueAsNumber;
    change(value);
  };
  return field(title, input);
}

export function toggle(
  title: string,
  value: boolean,
  change: (value: boolean) => void,
) {
  const input = document.createElement("input");
  input.type = "checkbox";
  input.checked = value;
  input.onchange = () => change(input.checked);
  const wrapper = field(title, input);
  wrapper.className = "toggle";
  return wrapper;
}

export function choice(
  title: string,
  values: string[],
  current: string,
  change: (value: string) => void,
) {
  const select = document.createElement("select");
  for (const value of values) {
    select.add(new Option(value.replaceAll("_", " "), value));
  }
  select.value = current;
  select.onchange = () => change(select.value);
  return field(title, select);
}

export function row(...controls: HTMLElement[]) {
  const container = document.createElement("div");
  container.className = "row";
  container.append(...controls);
  return container;
}

export function saveFile(name: string, data: Blob) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(data);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
