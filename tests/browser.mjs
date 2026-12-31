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
  assert.deepEqual(errors, []);
  assert.match(await page.locator("#summary").innerText(), /blocks/);
} finally {
  await browser.close();
}
