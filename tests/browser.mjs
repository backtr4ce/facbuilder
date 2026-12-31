import { chromium } from "playwright";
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
    if (response.status() >= 400) console.log(response.url());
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
  await page.locator("#generate").click();
  await settle();
  assert.equal(await page.locator("#alternatives .row").count(), 1);
  await page.screenshot({ path: "/tmp/alternative.png" });
  await page.locator("#materials > summary").click();
  await page
    .locator("#palette select")
    .first()
    .selectOption("createdeco:umber_bricks");
  await settle();
  assert.match(
    await page.locator("#requirements").innerText(),
    /createdeco:umber_bricks/,
  );
  assert.deepEqual(errors, []);
  assert.match(await page.locator("#summary").innerText(), /blocks/);
} finally {
  await browser.close();
}
