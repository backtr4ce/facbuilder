import { copyFile, cp, mkdir, readFile } from "node:fs/promises";
import { join } from "node:path";

const targets = {
  native: {
    binary: process.platform === "win32" ? "facbuilder.exe" : "facbuilder",
    directory: join("target", "release"),
    suffix: process.platform === "win32" ? "windows" : "linux",
  },
  "x86_64-pc-windows-gnu": {
    binary: "facbuilder.exe",
    directory: join("target", "x86_64-pc-windows-gnu", "release"),
    suffix: "windows-x64",
  },
};

const target = targets[process.argv[2] ?? "native"];
if (!target) throw new Error("Choose native or x86_64-pc-windows-gnu.");

const destination = join("dist", "Foundry-" + target.suffix);
const assets = [
  "index.html",
  "studio.js",
  "studio.css",
  "catalogue.json",
  "block_model_renderer_bg.wasm",
  "pack.zip",
  "samples.png",
];

await mkdir(join(destination, "public"), { recursive: true });
await copyFile(
  join(target.directory, target.binary),
  join(destination, target.binary),
);
for (const name of assets) {
  await copyFile(join("public", name), join(destination, "public", name));
}
await copyFile("README.md", join(destination, "README.md"));
await cp(
  "node_modules/block-model-renderer/LICENSE",
  join(destination, "LICENSE-block-model-renderer.txt"),
);
await cp("node_modules/three/LICENSE", join(destination, "LICENSE-three.txt"));
const catalogue = JSON.parse(await readFile("public/catalogue.json", "utf8"));
console.log(`Packaged ${destination} using ${catalogue.jars.join(", ")}.`);
