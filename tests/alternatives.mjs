import assert from "node:assert/strict";
import { build } from "esbuild";
import { gzipSync, gunzipSync } from "node:zlib";
const bundle = await build({
  entryPoints: ["web/editor.ts"],
  bundle: true,
  write: false,
  format: "esm",
});
const { Editor, applySeed } = await import(
  "data:text/javascript;base64," +
    Buffer.from(bundle.outputFiles[0].contents).toString("base64")
);
const editor = new Editor();
editor.plan.layers.shell.locked = true;
editor.plan.locked_blocks = { shell: [{ id: "locked" }] };
const initial = structuredClone(editor.plan);
const next = editor.alternative(1);
assert.deepEqual(editor.plan, initial);
editor.project = next;
assert.deepEqual(editor.plan.locked_blocks, initial.locked_blocks);
assert.equal(editor.plan.layers.shell.seed, 0);
assert.equal(editor.plan.seed, 1);
assert.equal(editor.plan.layers.shell.frozen_seed, 0);
const expected = structuredClone(editor.plan);
editor.project = editor.alternative(-1);
assert.deepEqual(editor.plan, initial);
const copy = new Editor();
const code = gzipSync(JSON.stringify(editor.project)).toString("base64");
copy.open(JSON.parse(gunzipSync(Buffer.from(code, "base64"))));
for (const instance of [copy, editor]) {
  instance.project = instance.alternative(1);
  assert.deepEqual(instance.plan, expected);
  instance.project = instance.alternative(1);
}
assert.deepEqual(copy.project, editor.project);
editor.plan.palette_seed = 4;
editor.plan.layers.openings.seed = 8;
applySeed(editor.plan, 0xffffffff);
assert.equal(editor.plan.palette_seed, undefined);
assert.equal(editor.plan.layers.openings.seed, 0);
assert.equal(editor.plan.layers.shell.frozen_seed, 0);
assert.equal(editor.alternative(1).plan.seed, 0);
