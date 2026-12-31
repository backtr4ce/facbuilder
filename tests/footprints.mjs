import assert from "node:assert/strict";
import { chromium } from "playwright";
import { initialPlan } from "../web/model.ts";

const shapes = {
  steps: (x, z) => x < 34 - Math.floor(z / 2),
  courtyard: (x, z) => x < 9 || x > 22 || z < 8,
  bridge: (x, z) => x < 12 || x > 19 || (z >= 8 && z <= 10),
  notch: (x, z) => z < 13 || (x > 3 && x < 15 && z < 19) || (x > 17 && x < 31),
};

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--enable-unsafe-swiftshader"],
});

try {
  const page = await browser.newPage({
    viewport: { width: 1360, height: 850 },
  });
  await page.goto("http://127.0.0.1:8147");
  await page.locator("#settings select").first().waitFor();
  for (const [name, inside] of Object.entries(shapes)) {
    const plan = initialPlan();
    plan.cells = [];
    plan.layers.roof.seed = 2;
    plan.layers.details.enabled = false;
    for (let x = 0; x < 34; x++) {
      for (let z = 0; z < 25; z++) {
        if (inside(x, z)) plan.cells.push([x, z, 0]);
      }
    }

    const payload = JSON.stringify({ plan, alternatives: [] });
    const ready = page.waitForFunction(
      (title) => document.querySelector("#name").value === title,
      name,
    );
    await page.locator("#file").setInputFiles({
      name: name + ".json",
      mimeType: "application/json",
      buffer: Buffer.from(payload),
    });
    await ready;
    await page.locator("#progress").waitFor({ state: "hidden" });
    assert.equal(await page.locator("#notice").innerText(), "");
    await page.screenshot({ path: `/tmp/${name}.png` });
  }
} finally {
  await browser.close();
}
