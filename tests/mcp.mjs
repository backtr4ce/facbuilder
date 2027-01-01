import assert from "node:assert/strict";
import { gunzipSync } from "node:zlib";
import { chromium } from "playwright";

const base = "http://127.0.0.1:8147";
let requestId = 0;

async function request(method, params, origin) {
  const response = await fetch(base + "/mcp", {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Accept: "application/json, text/event-stream",
      "Mcp-Protocol-Version": "2025-06-18",
      ...(origin ? { Origin: origin } : {}),
    },
    body: JSON.stringify({ jsonrpc: "2.0", id: ++requestId, method, params }),
  });
  if (origin) {
    assert.equal(response.status, 403);
    return;
  }
  const data = await response.json();
  assert.equal(response.status, 200, JSON.stringify(data));
  assert.equal(data.error, undefined, JSON.stringify(data));
  return data.result;
}

const call = (name, args) => request("tools/call", { name, arguments: args });
const initialized = await request("initialize", {
  protocolVersion: "2025-06-18",
  capabilities: {},
  clientInfo: { name: "foundry-integration-test", version: "1" },
});
assert.equal(initialized.protocolVersion, "2025-06-18");
const { tools } = await request("tools/list", {});
assert.deepEqual(tools.map(({ name }) => name).sort(), [
  "close_session",
  "create_design",
  "edit_session",
  "export_schematic",
  "history_session",
  "inspect_design",
  "open_session",
  "read_session",
  "save_session",
]);
await request("tools/list", {}, "https://unrelated.example");

const created = await call("create_design", {
  profile: "Railway",
  seed: 12332,
  rows: Array.from({ length: 18 }, (_, z) => [z, 0, z < 12 ? 24 : 10]),
});
assert.equal(created.isError, false);
const { design_code: code, summary } = created.structuredContent;
assert(summary.blocks > 100);
assert.equal(summary.connections.length, 1);
const catalogue = await (
  await fetch("http://127.0.0.1:8147/catalogue.json")
).json();
for (const role of ["roof", "trim", "brick", "glass"]) {
  const options = catalogue.roles[role].flatMap((name) =>
    Object.values(catalogue.families[name]),
  );
  assert(
    Object.keys(summary.materials).some((material) =>
      options.includes(material),
    ),
    `Missing ${role}`,
  );
}

const project = JSON.parse(gunzipSync(Buffer.from(code, "base64")));
assert.equal(project.plan.seed, 12332);

const inspected = await call("inspect_design", { code });
assert.deepEqual(inspected.structuredContent, summary);
const badCode = await call("inspect_design", { code: "invalid%" });
assert.equal(badCode.isError, true);

const exported = await call("export_schematic", { name: "MCP Works", code });
assert.equal(exported.structuredContent.filename, "MCP Works.nbt");
const nbt = gunzipSync(
  Buffer.from(exported.structuredContent.nbt_base64, "base64"),
);
assert.equal(nbt[0], 10);

async function success(tool, args) {
  const result = await call(tool, args);
  assert.equal(
    result.isError,
    false,
    JSON.stringify(result.content).slice(0, 400),
  );
  return result.structuredContent;
}
const opened = await success("open_session", { code });
const session_id = opened.session_id;
assert.equal(opened.revision, 0);
assert.deepEqual(opened.summary, summary);
const read = (view, more = {}) =>
  success("read_session", { session_id, view, ...more });
const settings = await read("settings");
assert.equal(settings.data.profile.name, "Railway");
const options = await read("materials");
assert(options.data.roles.brick.includes("minecraft:bricks"));
const page1 = await read("blocks");
assert.equal(page1.data.next_offset, 200);
const { pos, id } = page1.data.items[0];
assert.equal(
  (await read("blocks", { min: pos, max: pos })).data.items.length,
  1,
);
assert((await read("slice", { y: pos[1] })).data.rows.length > 0);
const reroll = await success("edit_session", {
  session_id,
  revision: 0,
  preview: true,
  operations: [{ op: "configure", seed: 12333 }],
});
assert.notEqual(reroll.summary.palette.brick, summary.palette.brick);
const operations = [
  { op: "layer", name: "roof", seed: 914 },
  { op: "fill", min: pos, max: pos, id: "", replace: id },
];
const baseEdit = { session_id, revision: 0, operations };
const preview = await success("edit_session", { ...baseEdit, preview: true });
assert.equal(preview.revision, 0);
assert.equal((await read("settings")).data.seed, 12332);
const rejected = await call("edit_session", {
  ...baseEdit,
  operations: [...operations, { op: "configure", clearance: 385 }],
});
assert(rejected.isError);
assert.equal((await read("settings")).data.seed, 12332);
const concurrent = await Promise.all([
  call("edit_session", baseEdit),
  call("edit_session", baseEdit),
]);
assert.equal(concurrent.filter((r) => r.isError).length, 1);
const committed = concurrent.find((r) => !r.isError).structuredContent;
assert.equal(committed.revision, 1);
assert.deepEqual(committed.summary, preview.summary);
assert.equal(
  (await read("blocks", { min: pos, max: pos })).data.items.length,
  0,
);
const undo = await success("history_session", {
  session_id,
  revision: 1,
  direction: "undo",
});
assert.deepEqual(undo.summary, summary);
const redo = await success("history_session", {
  session_id,
  revision: 2,
  direction: "redo",
});
assert.deepEqual(redo.summary, committed.summary);
const saved = await success("save_session", { session_id, revision: 3 });
const editedCode = saved.design_code;
assert.deepEqual(
  await success("inspect_design", { code: editedCode }),
  committed.summary,
);
const schematic = await success("save_session", {
  session_id,
  revision: 3,
  schematic_name: "Edited",
});
assert.equal(gunzipSync(Buffer.from(schematic.nbt_base64, "base64"))[0], 10);
const works = await success("open_session", {
  footprint: { rows: Array.from({ length: 18 }, (_, z) => [z, 0, 28]) },
});
const ioSession = works.session_id;
const directions = [
  {
    op: "set_io",
    name: "Ore",
    flow: "input",
    kind: "Conveyor",
    side: "North",
    at: [8, -1],
    sill: 1,
  },
  {
    op: "set_io",
    name: "Steam",
    flow: "output",
    kind: "Pipe",
    side: "East",
    sill: 3,
  },
];
const changeIO = (revision, operations, preview = false) =>
  call("edit_session", {
    session_id: ioSession,
    revision,
    operations,
    preview,
  });
const connections = () =>
  success("read_session", { view: "connections", session_id: ioSession });
const trial = await changeIO(0, directions, true);
assert.equal(trial.isError, false, JSON.stringify(trial.content));
assert.equal((await connections()).data.connections.length, 1);
assert.equal((await changeIO(0, directions)).isError, false);
const view = await connections();
assert.equal(view.data.connections.length, 3);
assert(view.data.walls.items.some((w) => w.side === "North"));
const ore = view.data.connections.find((c) => c.io?.name === "Ore");
assert.deepEqual(ore.at, [8, -1]);
assert.equal(ore.width, 3);
assert.equal(ore.height, 2);
assert.equal(ore.io.flow, "input");
const steam = view.data.connections.find((c) => c.io?.name === "Steam");
assert.equal(steam.at[0], 29);
assert.equal(steam.io.flow, "output");
const passage = await success("read_session", {
  session_id: ioSession,
  view: "blocks",
  min: [7, 1, -2],
  max: [9, 2, 0],
});
assert.deepEqual(passage.data.items, []);
assert((await changeIO(1, [{ ...directions[0], at: [8, 8] }])).isError);
assert(
  (
    await changeIO(1, [
      { op: "fill", min: [8, 1, -1], max: [8, 1, -1], id: "minecraft:bricks" },
    ])
  ).isError,
);
assert.equal((await connections()).revision, 1);
const ioSaved = await success("save_session", {
  session_id: ioSession,
  revision: 1,
});
assert.deepEqual(
  (await success("inspect_design", { code: ioSaved.design_code })).connections,
  view.data.connections,
);
const changed = await changeIO(1, [
  { ...directions[0], at: [12, -1] },
  { op: "remove_io", name: "Steam" },
]);
assert.equal(changed.structuredContent.summary.connections.length, 2);
assert.deepEqual(
  changed.structuredContent.summary.connections.find((p) => p.io).at,
  [12, -1],
);
await success("close_session", { session_id: ioSession, revision: 2 });

const second = await success("open_session", {
  footprint: { rows: Array.from({ length: 10 }, (_, z) => [z, 0, 12]) },
});
const resized = await success("edit_session", {
  session_id: second.session_id,
  revision: 0,
  operations: [
    { op: "rectangle", min: [13, 0], max: [18, 9], zone: 2 },
    {
      op: "configure",
      zones: { 2: { height: 12, roof: "Gable" } },
      palette: { brick: "minecraft:bricks" },
    },
  ],
});
assert(resized.summary.zones >= 2);
const yard = Array.from({ length: 9 }, (_, i) => [
  25 + (i % 3),
  3 + Math.floor(i / 3),
]);
const detached = await success("edit_session", {
  session_id: second.session_id,
  revision: 1,
  operations: [
    {
      op: "configure",
      yard,
      stacks: { size: "Wide", side: "East" },
      framing: { style: "Beam", span: 6, spacing: 5 },
      columns: true,
    },
    { op: "layer", name: "supports", enabled: true },
    { op: "layer", name: "details", beside: true, count: 1 },
  ],
});
const shafts = await success("read_session", {
  session_id: second.session_id,
  view: "blocks",
  layer: "details",
});
assert(shafts.data.items.length > 0);
assert(
  shafts.data.items.every(
    ({ pos: [x, , z] }) => x >= 25 && x <= 27 && z >= 3 && z <= 5,
  ),
);
const impossible = await call("edit_session", {
  session_id: second.session_id,
  revision: detached.revision,
  operations: [{ op: "configure", stacks: { side: "West", size: "Wide" } }],
});
assert(impossible.isError);
assert.equal((await read("settings")).revision, 3);
await success("close_session", { session_id, revision: 3 });
assert((await call("read_session", { session_id, view: "settings" })).isError);
await success("close_session", {
  session_id: second.session_id,
  revision: detached.revision,
});
const imported = await success("open_session", {
  project: { ...project, alternatives: [project.plan], custom: "keep" },
});
const roundTrip = await success("read_session", {
  session_id: imported.session_id,
  view: "project",
});
assert.equal(roundTrip.data.custom, "keep");
assert.deepEqual(roundTrip.data.alternatives, [project.plan]);
await success("close_session", {
  session_id: imported.session_id,
  revision: 0,
});

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  const page = await browser.newPage();
  await page.goto(base);
  await page
    .locator("#summary")
    .getByText(/blocks/)
    .waitFor();
  await page.locator("#project-menu summary").click();
  await page.locator("#design-code").click();
  await page.locator("#design-code-text").fill(editedCode);
  await page.locator("#open-code").click();
  await page.locator("#design-code-dialog").waitFor({ state: "hidden" });
  assert.equal(
    await page.locator("#summary").innerText(),
    committed.summary.blocks.toLocaleString() + " blocks",
  );
  assert(await page.locator("#export").isEnabled());
  await page.locator("#project-menu summary").click();
  await page.locator("#design-code").click();
  await page.locator("#session-start").click();
  await page
    .locator("#session-message")
    .getByText(/Share the selected/)
    .waitFor();
  const shared = await page.locator("#session-id").inputValue();
  const update = await success("edit_session", {
    session_id: shared,
    revision: 0,
    operations: [{ op: "configure", clearance: 12 }],
  });
  page.once("dialog", (dialog) => dialog.accept());
  await page.locator("#session-load").click();
  await page.locator("#design-code-dialog").waitFor({ state: "hidden" });
  assert.equal(
    await page.getByLabel("Clear height", { exact: true }).inputValue(),
    "12",
  );
  assert.equal(
    await page.locator("#summary").innerText(),
    update.summary.blocks.toLocaleString() + " blocks",
  );
  await success("close_session", { session_id: shared, revision: 1 });
  await page.locator("#project-menu summary").click();
  await page.locator("#design-code").click();
  await page.locator("#design-code-text").fill(ioSaved.design_code);
  await page.locator("#open-code").click();
  await page.locator("#design-code-dialog").waitFor({ state: "hidden" });
  await page.screenshot({ path: "/tmp/io-building.png" });
  await page.locator("#mode").click();
  await page.getByRole("button", { name: "Connection", exact: true }).click();
  await page.getByText(/Ore .*input/).waitFor();
  await page.getByText(/Steam .*output/).waitFor();
  await page.screenshot({ path: "/tmp/io-plan.png" });
} finally {
  await browser.close();
}
