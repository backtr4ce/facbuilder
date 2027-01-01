import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { chromium } from "playwright";
import { initialPlan } from "../web/model.ts";

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  const page = await browser.newPage({
    viewport: { width: 1480, height: 950 },
  });
  const url = "http://127.0.0.1:8147";
  await page.goto(url);
  const catalogue = await (
    await page.request.get(url + "/catalogue.json")
  ).json();
  const idle = async () => {
    await page
      .locator("#progress")
      .waitFor({ state: "hidden", timeout: 60000 });
    assert.equal(await page.locator("#notice").innerText(), "");
  };
  await page.locator("#settings select").first().waitFor();
  await idle();
  const edit = async (action) => {
    const pending = page.waitForResponse((res) =>
      res.url().endsWith("/api/design"),
    );
    await action();
    const data = await (await pending).json();
    await idle();
    return data;
  };
  await page.locator("#materials > summary").click();
  const trim = page
    .locator("#palette label")
    .filter({ hasText: /^trim/ })
    .locator("select");
  await edit(() => trim.selectOption("minecraft:smooth_sandstone"));
  await page.getByText("Permitted families", { exact: true }).click();
  await page.locator("#family-search").fill("sandstone");
  const filtered = await edit(() => page.getByText("Disable matches").click());
  assert(filtered.blocks.every((b) => !b.id.includes("sandstone")));
  const changed = await edit(() =>
    page.getByText("Next color palette").click(),
  );
  assert.notEqual(changed.palette.brick, filtered.palette.brick);
  assert(changed.blocks.every((b) => !b.id.includes("sandstone")));
  await page.locator("#materials > summary").click();
  await page.locator("#view canvas").click();
  const picked = page.locator("#inspector > div .toggle").first();
  const family = await picked.innerText();
  const removed = await edit(() => picked.locator("input").uncheck());
  const excluded = Object.values(catalogue.families[family.trim()]);
  assert(removed.blocks.every((b) => !excluded.includes(b.id)));

  const plan = initialPlan();
  plan.cells = [];
  function wing(id, x, z, width, depth, height, roof) {
    plan.zones[id] = { height, roof };
    for (let i = x; i < x + width; i++)
      for (let j = z; j < z + depth; j++) plan.cells.push([i, j, id]);
  }
  wing(1, 0, 0, 28, 14, 16, "Monitor");
  wing(2, 0, 14, 11, 14, 12, "DoubleGable");
  wing(3, 20, 14, 8, 8, 10, "Flat");
  wing(4, 28, 3, 11, 10, 12, "Gable");
  plan.layers.partitions.enabled = true;
  plan.layers.floor.enabled = true;
  plan.layers.supports.enabled = true;
  plan.framing = { span: 8, spacing: 6, spread_footings: true };
  plan.columns = true;
  Object.assign(plan.layers.details, { beside: true, count: 2, amount: 16 });
  plan.stacks = { size: "Wide", gap: 3, side: "East", yard_depth: 8 };
  // Leave sight lines between the stacks when viewed from the courtyard.
  for (const start of [0, 16]) {
    for (let x = 42; x < 47; x++)
      for (let z = start; z < start + 5; z++) plan.yard.push([x, z]);
  }
  plan.permitted = Object.keys(catalogue.families).filter(
    (name) =>
      !name.includes("sandstone") && !catalogue.optional?.includes(name),
  );
  for (const [name, wall, trim, roof] of [
    [
      "Canal Works",
      "deepslate_bricks",
      "polished_diorite",
      "oxidized_cut_copper",
    ],
    [
      "Kiln Yard",
      "orange_terracotta",
      "polished_blackstone_bricks",
      "deepslate_tiles",
    ],
  ]) {
    plan.palette = {
      brick: "minecraft:" + wall,
      trim: "minecraft:" + trim,
      roof: "minecraft:" + roof,
    };
    const payload = JSON.stringify({ plan, alternatives: [] });
    await writeFile("/tmp/" + name + ".json", payload);
    const result = await edit(() =>
      page.locator("#file").setInputFiles({
        name: name + ".json",
        mimeType: "application/json",
        buffer: Buffer.from(payload),
      }),
    );
    assert(result.blocks, JSON.stringify(result).slice(0, 240));
    await page.waitForFunction(
      (title) => document.querySelector("#name").value === title,
      name,
    );
    await idle();
    assert(result.blocks.every((b) => !b.id.includes("sandstone")));
    assert.equal(
      result.blocks.filter(
        (b) => b.layer === "details" && b.properties.type === "top",
      ).length,
      24,
    );
    await page.locator("#fit").click();
    await page.screenshot({ path: "/tmp/" + name + ".png" });
  }
  await edit(() => page.locator("#cut").check());
  await edit(() => page.locator("#slice").fill("3"));
  await page.locator("#fit").click();
  await page.screenshot({ path: "/tmp/Spread.png" });
} finally {
  await browser.close();
}
