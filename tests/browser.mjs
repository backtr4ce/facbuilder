import { chromium } from "playwright";
import { readFile, writeFile } from "node:fs/promises";
import assert from "node:assert/strict";

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  const page = await browser.newPage({
    viewport: { width: 1360, height: 850 },
  });
  const errors = [];
  page.on("response", (response) => {
    if (response.status() >= 400) {
      const request = response.request();
      const expectedRejection =
        request.url().endsWith("/api/design") &&
        request.postDataJSON()?.plan?.clearance === 385;
      if (!expectedRejection) errors.push(response.url());
    }
  });
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() !== "info") console.log(message.text().slice(0, 250));
  });
  await page.goto("http://127.0.0.1:8147");
  await page.waitForSelector("#progress", { state: "hidden", timeout: 60000 });
  await page.screenshot({ path: "/tmp/foundry.png" });
  console.log(await page.locator("#notice").textContent());
  const settle = async () => {
    await page.locator("#progress").waitFor({ state: "hidden" });
    assert.equal(await page.locator("#notice").textContent(), "");
  };
  await page.locator("#mode").click();
  await page.getByText("Clear plan", { exact: true }).click();
  const canvas = await page.locator("#drawing").boundingBox();
  const drag = async (x, y, width, depth) => {
    await page.mouse.move(canvas.x + x, canvas.y + y);
    await page.mouse.down();
    await page.mouse.move(canvas.x + x + width, canvas.y + y + depth);
    await page.mouse.up();
    await settle();
  };
  await drag(200, 130, 500, 260);
  await drag(200, 350, 155, 150);
  await page.getByRole("button", { name: "Connection", exact: true }).click();
  await page.getByText("Auto place", { exact: true }).click();
  await settle();
  await page.screenshot({ path: "/tmp/plan.png" });
  await page.locator("#mode").click();
  const designAfter = async (selector) => {
    const pending = page.waitForResponse((response) =>
      response.url().endsWith("/api/design"),
    );
    await page.locator(selector).click();
    const design = await (await pending).json();
    await settle();
    return design;
  };
  const second = await designAfter("#next-alternative");
  const first = await designAfter("#previous-alternative");
  assert.notDeepEqual(second.blocks, first.blocks);
  assert.equal(
    await page.locator("#alternative-position").innerText(),
    "1 / 2",
  );
  const revisited = await designAfter("#next-alternative");
  assert.deepEqual(second.blocks, revisited.blocks);
  assert.equal(
    await page.locator("#alternative-position").innerText(),
    "2 / 2",
  );

  const clearHeight = page.getByLabel("Clear height", { exact: true });
  await clearHeight.fill("385");
  await clearHeight.press("Tab");
  await page.waitForFunction(() =>
    document.querySelector("#notice").textContent.includes("build range"),
  );
  assert.equal(await clearHeight.inputValue(), "8");
  assert.equal(
    await page.locator("#alternative-position").innerText(),
    "2 / 2",
  );
  assert(await page.locator("#export").isEnabled());
  await page.screenshot({ path: "/tmp/alternative.png" });
  await page.locator("#materials > summary").click();
  const palette = page.locator("#palette select").first();
  const [alternative] = await palette.selectOption({ index: 1 });
  await settle();
  assert(
    (await page.locator("#requirements").innerText()).includes(alternative),
  );
  assert.equal(
    await page.locator("#alternative-position").innerText(),
    "1 / 1",
  );
  assert(await page.locator("#previous-alternative").isDisabled());
  await page.locator("#materials > summary").click();
  await page.locator("#view canvas").click();
  const inspector = page.locator("#inspector");
  await inspector.waitFor({ state: "visible", timeout: 3000 });
  await inspector
    .locator("select")
    .first()
    .selectOption("minecraft:iron_block");
  const replacement = page.waitForResponse((response) =>
    response.url().endsWith("/api/design"),
  );
  await inspector.getByText("Apply replacement", { exact: true }).click();
  const edited = await (await replacement).json();
  assert(
    edited.blocks.some(
      (block) =>
        block.layer === "manual" && block.id === "minecraft:iron_block",
    ),
  );
  await settle();
  assert.match(await inspector.innerText(), /minecraft:iron_block · manual/);
  await inspector.getByText("Close", { exact: true }).click();
  await page.locator("#undo").click();
  await settle();
  await page.locator("#redo").click();
  await settle();
  await page.locator("#cut").check();
  await settle();
  await page.screenshot({ path: "/tmp/interior.png" });
  await page.locator("#cut").uncheck();
  await settle();

  const save = async (button, name) => {
    const pending = page.waitForEvent("download", { timeout: 8000 });
    await page.locator(button).click();
    const download = await pending;
    assert.equal(download.suggestedFilename(), name);
    await download.saveAs("/tmp/" + name);
  };

  await page.locator("#roof > summary").click();
  const roofSeed = page.locator("#roof").getByLabel("Seed", { exact: true });
  await roofSeed.fill("12332");
  const seededRequest = page.waitForRequest((request) =>
    request.url().endsWith("/api/design"),
  );
  await roofSeed.press("Enter");
  assert.equal(
    (await seededRequest).postDataJSON().plan.layers.roof.seed,
    12332,
  );
  await settle();

  await page.locator("#floor > summary").click();
  await page.locator("#floor").getByLabel("Enabled", { exact: true }).check();
  await settle();
  const locked = await designAfter("#floor .toggle:last-child input");
  const floor = (design) =>
    design.blocks.filter((block) => block.layer === "floor");
  assert(floor(locked).length > 0);
  assert(await page.locator("#floor fieldset input").first().isDisabled());

  const allowance = page.getByLabel("Wall allowance", { exact: true });
  await allowance.fill("5");
  await allowance.press("Tab");
  await settle();
  await page.locator("#details > summary").click();
  const count = page.getByLabel("Chimney count (0 uses profile)", {
    exact: true,
  });
  await count.fill("2");
  await count.press("Tab");
  await settle();
  const detachedResponse = page.waitForResponse((response) =>
    response.url().endsWith("/api/design"),
  );
  await page.getByLabel("Chimney placement").selectOption("Beside building");
  const detached = await (await detachedResponse).json();
  await settle();
  assert.equal(
    detached.blocks.filter(
      (block) => block.layer === "details" && block.pos[1] === 0,
    ).length,
    18,
  );
  await page.locator("#fit").click();
  await page.screenshot({ path: "/tmp/detached.png" });

  await page.locator("#name").fill("Rail Works");
  await page.locator("#project-menu summary").click();
  await save("#save", "Rail Works.json");
  await page.locator("#project-menu summary").click();
  await page.locator("#design-code").click();
  const code = await page.locator("#design-code-text").inputValue();
  assert.deepEqual(
    JSON.parse(Buffer.from(code, "base64").toString("utf8")),
    JSON.parse(await readFile("/tmp/Rail Works.json", "utf8")),
  );
  await page.locator("#design-code-text").fill("invalid%");
  await page.locator("#open-code").click();
  assert.match(
    await page.locator("#design-code-message").innerText(),
    /Could not open/,
  );
  await page.locator("#design-code-text").fill(code);
  await page.locator("#open-code").click();
  await page.locator("#design-code-dialog").waitFor({ state: "hidden" });
  await settle();
  const next = await designAfter("#next-alternative");
  assert.deepEqual(floor(locked), floor(next));
  const restored = page.waitForResponse((response) =>
    response.url().endsWith("/api/design"),
  );
  await page.locator("#file").setInputFiles("/tmp/Rail Works.json");
  const snapshot = await (await restored).json();
  await settle();
  assert(
    snapshot.blocks.some(
      (block) =>
        block.layer === "manual" && block.id === "minecraft:iron_block",
    ),
  );
  await writeFile("/tmp/preview.json", JSON.stringify(snapshot.blocks));

  page.once("dialog", (dialog) => dialog.accept());
  await save("#export", "Rail Works.nbt");
  const invalid = JSON.parse(await readFile("/tmp/Rail Works.json", "utf8"));
  const [left, edgeZ] = invalid.plan.cells.reduce((edge, cell) =>
    cell[0] < edge[0] ? cell : edge,
  );
  invalid.plan.excluded.push([left - 1, edgeZ]);
  invalid.plan.ports.push({
    at: [1000, 1000],
    kind: "Pedestrian",
    width: 2,
    height: 3,
    sill: 0,
    sealed: false,
  });
  const exclusionResult = page.waitForResponse((response) =>
    response.url().endsWith("/api/design"),
  );
  await page.locator("#file").setInputFiles({
    name: "Unplaceable connection.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(invalid)),
  });
  const withExclusion = await (await exclusionResult).json();
  assert(
    withExclusion.warnings.some((warning) => warning.includes("wall cell")),
  );
  assert(
    !withExclusion.blocks.some(
      ({ pos: [x, , z] }) => x === left - 1 && z === edgeZ,
    ),
  );
  await page.waitForFunction(() =>
    document
      .querySelector("#notice")
      .textContent.includes("No clear wall fits"),
  );
  assert.doesNotMatch(
    await page.locator("#notice").textContent(),
    /ServerError|500/,
  );
  assert(await page.locator("#export").isEnabled());
  assert.deepEqual(errors, []);
  assert.match(await page.locator("#summary").innerText(), /blocks/);
} finally {
  await browser.close();
}
