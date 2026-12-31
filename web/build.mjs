import { copyFile, mkdir } from "node:fs/promises";
import { build } from "esbuild";

await mkdir("public", { recursive: true });
await copyFile("web/index.html", "public/index.html");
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
