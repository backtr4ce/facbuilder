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
  "create_design",
  "export_schematic",
  "inspect_design",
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
assert.equal(project.plan.layers.shell.seed, 12332);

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
  await page.locator("#design-code-text").fill(code);
  await page.locator("#open-code").click();
  await page.locator("#design-code-dialog").waitFor({ state: "hidden" });
  assert.equal(
    await page.locator("#summary").innerText(),
    summary.blocks.toLocaleString() + " blocks",
  );
  assert(await page.locator("#export").isEnabled());
} finally {
  await browser.close();
}
