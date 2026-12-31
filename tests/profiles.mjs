import assert from "node:assert/strict";
import { chromium } from "playwright";

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--enable-unsafe-swiftshader"],
});
try {
  const page = await browser.newPage({
    viewport: { width: 1360, height: 850 },
  });
  const failures = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto("http://127.0.0.1:8147");
  const profile = page.locator("#settings select").first();
  await profile.waitFor();
  const options = await profile.locator("option").allTextContents();
  for (const name of options) {
    await profile.selectOption(name);
    await page.locator("#progress").waitFor({ state: "hidden" });
    assert.equal(await page.locator("#notice").innerText(), "");
    await page.locator("#fit").click();
    await page.screenshot({ path: `/tmp/${name}.png` });
  }
  assert.deepEqual(failures, []);
} finally {
  await browser.close();
}
