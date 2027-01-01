import { createHash } from "node:crypto";
import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { build } from "esbuild";

await mkdir("public", { recursive: true });
await build({
  entryPoints: ["web/studio.ts"],
  bundle: true,
  format: "esm",
  outfile: "public/studio.js",
});
await copyFile(
  "node_modules/block-model-renderer/wasm/block_model_renderer_bg.wasm",
  "public/block_model_renderer_bg.wasm",
);

const html = await readFile("web/index.html", "utf8");
const buildId = createHash("sha256")
  .update(html)
  .update(await readFile("public/studio.js"))
  .update(await readFile("public/studio.css"))
  .digest("hex")
  .slice(0, 10);
await writeFile("public/index.html", html.replaceAll("__BUILD__", buildId));
console.log("Editor build", buildId);
