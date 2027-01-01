import { chromium } from "playwright";
import assert from "node:assert/strict";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  const page = await browser.newPage({
    viewport: { width: 1260, height: 800 },
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("http://127.0.0.1:8147");
  await page.locator("#settings select").first().waitFor();
  async function inspect(name) {
    await page
      .locator("#progress")
      .waitFor({ state: "hidden", timeout: 60000 });
    assert.equal(await page.locator("#notice").innerText(), "");
    await page.locator("#fit").click();
    await page.screenshot({ path: "/tmp/" + name + ".png" });
    console.log(name, await page.locator("#summary").innerText());
  }
  const idle = () => page.locator("#progress").waitFor({ state: "hidden" });
  await idle();
  await page.locator("#supports summary").click();
  await page
    .locator("#supports")
    .getByLabel("Enabled", { exact: true })
    .check();
  await idle();
  await page.getByLabel("Support material").selectOption("Timber");
  await idle();
  assert.match(
    await page.locator("#supports").innerText(),
    /[1-9]\d* floor columns/,
  );
  await page.getByLabel("Allow columns inside").uncheck();
  await idle();
  const initial = await page.locator("#summary").innerText();
  const span = page.getByLabel("Max span (0 auto)", { exact: true });
  await span.fill("6");
  await span.press("Tab");
  await idle();
  assert.match(await page.locator("#notice").innerText(), /Allow columns/);
  assert.equal(await span.inputValue(), "0");
  assert.equal(await page.locator("#summary").innerText(), initial);
  assert(await page.locator("#export").isEnabled());
  await page.getByLabel("Allow columns inside").check();
  await idle();
  await span.fill("6");
  await span.press("Tab");
  await idle();
  await page.locator("#cut").check();
  await inspect("frames");
  await page.locator("#cut").uncheck();
  await page.locator("#details summary").click();
  await page.getByLabel("Shaft size").selectOption("Wide");
  await idle();
  await page.getByLabel("Chimney placement").selectOption("Beside building");
  await idle();
  await inspect("outside");
  const depth = page.getByLabel("Exterior depth (0 uses wall allowance)");
  await depth.fill("1");
  await depth.press("Tab");
  await idle();
  assert.match(await page.locator("#notice").innerText(), /chimneys/);
  assert.equal(await depth.inputValue(), "7");
  await page.locator("#mode").click();
  await page.getByRole("button", { name: "Exterior", exact: true }).click();
  const canvas = await page.locator("#drawing").boundingBox();
  // The right edge lies beyond the default plan, with three cells
  // of padding from Fit. Paint enough land for the selected wide shaft.
  const x = canvas.x + canvas.width - 8;
  const z = canvas.y + canvas.height / 2;
  const response = page.waitForResponse((r) => r.url().endsWith("/api/design"));
  await page.mouse.move(x, z);
  await page.mouse.down();
  await page.mouse.move(x - 135, z + 125);
  await page.mouse.up();
  const result = await response;
  const painted = result.request().postDataJSON().plan.yard;
  assert(painted.length > 0);
  assert(result.ok());
  const design = await result.json();
  const positions = new Set(painted.map((site) => site.join()));
  assert(
    design.blocks
      .filter((b) => b.layer === "details")
      .every((b) => positions.has([b.pos[0], b.pos[2]].join())),
  );
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
}
