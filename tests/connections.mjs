import assert from "node:assert/strict";
import { chromium } from "playwright";
import { initialPlan } from "../web/model.ts";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 900 },
  });
  await page.goto("http://127.0.0.1:8147");
  const idle = async () => {
    await page
      .locator("#progress")
      .waitFor({ state: "hidden", timeout: 60000 });
    assert.equal(await page.locator("#notice").innerText(), "");
  };
  await page.getByLabel("Global seed").waitFor();
  await idle();
  const plan = initialPlan();
  plan.cells = [];
  plan.ports = [];
  plan.layers.details.enabled = false;
  for (let x = 0; x < 39; x++)
    for (let z = 0; z < 23; z++)
      if (x < 10 || x >= 29 || z < 9)
        plan.cells.push([x, z, z < 9 ? 1 : x < 10 ? 2 : 3]);
  await page
    .locator("#file")
    .setInputFiles({
      name: "Courtyard.json",
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify({ plan, alternatives: [] })),
    });
  await page.waitForFunction(
    () => document.querySelector("#name").value === "Courtyard",
  );
  await idle();
  await page.locator("#mode").click();
  const tool = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  await tool("Connection");
  const change = async (action) => {
    const response = page.waitForResponse((r) =>
      r.url().endsWith("/api/design"),
    );
    await action();
    const result = await response;
    assert(result.ok(), (await result.text()).slice(0, 180));
    await idle();
    return result.json();
  };
  async function click(x, z, button = "left") {
    await page.locator("#fit").click();
    const canvas = page.locator("#drawing"),
      box = await canvas.boundingBox();
    const scale = Math.min(box.width / 45, box.height / 29);
    await page.mouse.click(
      box.x + box.width / 2 + (x - 19) * scale,
      box.y + box.height / 2 + (z - 11) * scale,
      { button },
    );
  }
  const kind = page.locator("#tool-options select");
  await kind.selectOption("Rail");
  let design;
  for (const x of [5, 14, 23, 32]) design = await change(() => click(x, -1));
  assert.deepEqual(
    design.apertures.map((a) => a.length),
    [7, 7, 7, 7],
  );
  await kind.selectOption("Pedestrian");
  design = await change(() => click(10, 16));
  assert.equal(design.ports.length, 5);
  await page.screenshot({ path: "/tmp/courtyard-doors.png" });
  design = await change(() => click(12, -1, "right"));
  assert.equal(design.ports.length, 4);
  await tool("Erase");
  design = await change(() => click(5, 0));
  assert.equal(design.ports.length, 3);
  await tool("Interior");
  design = await change(() => click(5, 0));
  assert.equal(design.ports.length, 3);
} finally {
  await browser.close();
}
