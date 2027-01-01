# Foundry

Design Victorian industrial buildings for Minecraft Create in a local browser.
The sample plan is ready to inspect and export. Open **Draw plan** to replace
it or adjust its layout. Drag rectangles to add usable interior, overlap them
for irregular plans, and use **Zone** to assign cells to separate halls.
**Connection** adds framed openings with a specified position or automatic
placement. Use **Previous** and **Next** to compare designs. Next generates a new
alternative when you reach the end of the sequence.

## Run the packaged app

On Linux, run `./facbuilder` from the package directory. On Windows, run
`facbuilder.exe`. Open [Foundry](http://127.0.0.1:8147) in a WebGL2-capable
browser. Keep the executable and its `public` directory together. The package
uses textures and models extracted from your local JARs and is intended for
local use. Runtime operation requires no package managers or internet access.

## Build from the repository

The repo pins Rust, Node and Python. Use NVM on Linux to select the Node version.

```sh
export NVM_DIR="$HOME/.nvm"
. "$NVM_DIR/nvm.sh"
nvm install
nvm use
npm ci
uv venv
uv pip sync requirements.txt
uv run --no-project python catalogue.py
npm run build
cargo build --locked --release
npm run package
```

The same build commands work on Windows with the pinned versions installed.
Set `PROFILE` to the CurseForge instance root if the `resources/minefactory`
link is unavailable. Set `VANILLA` to the Minecraft 1.21.1 client JAR if it is
outside the standard CurseForge install directory. The catalogue builder only
reads the profile. Run the executable in `dist`, or use `cargo run --locked`
from the repository to serve the generated files in `public`.

## Inspect, edit and export

Click a visible block to edit it. Shift-click a second block to select the
bounding box. **Lift roof** and **Slice** only change what's visible. **Project → Save project**
downloads an editable JSON project with its alternatives. **Project → Open project** loads it.

Give the structure a name and select **Export .nbt**. Put the downloaded file
in the instance's `schematics` directory and use Create's Schematic Table.
Choose a Schematicannon placement mode that skips air. The export omits air
placements, and Create's replace-with-air mode can still erase interior
machinery. With optional flooring enabled, align its base one block below
the walking surface. The export enforces this profile's 256,000-byte limit.

## Verified profile and test coverage

Minefactory uses Minecraft 1.21.1 and NeoForge 21.1.269 with Create 6.0.10,
Create Deco 2.2.0, Design n' Decor 2.2b, Bells & Whistles 0.4.7, and
Architect's Palette 1.4.0-beta.5. The resource symlinks were readable.
Bountiful Blocks was absent and is excluded from the catalogue.

The tests compare downloaded NBT to the browser's generated design and check
the structure schema against the supplied schematics. Schematicannon placement
was reviewed in Create's 6.0.10 source. In-game construction has yet to be tested.
The Windows executable was cross-compiled on Linux and requires Windows 11
for its platform runtime imports. It has yet to be run on Windows.

Generate the catalogue before running Cargo tests. With the local server
running, use `npm run test:browser` to exercise the editor and renderer.
Set `CHROMIUM` if your Chromium executable is outside `/usr/bin/chromium`.
After the browser run, use `uv run --no-project python tests/verify_export.py`
to compare the downloaded structure with the browser's block list.

## Local MCP and design codes

Run Foundry, then connect a Streamable HTTP MCP client to
`http://127.0.0.1:8147/mcp`. In Codex, register it with
`codex mcp add foundry --url http://127.0.0.1:8147/mcp`.

- `create_design` generates an editable design from inclusive footprint
  rows in the form `[z, first_x, last_x]`. It returns a compact design code
  and a summary. Ask the model to give you the complete code.
- `inspect_design` returns block quantities, connection positions, and
  warnings for a design code.
- `export_schematic` returns the requested filename and Base64 NBT bytes.
  Decode the bytes to that filename, or use the editor's regular NBT download.

Choose **Project → Design code** in Foundry and paste the code to open it. **Copy code**
shares the current editable project, including alternatives and manual edits.
Both the editor and MCP accept standard Base64 containing UTF-8 project JSON
or gzip-compressed project JSON. For very large plans, use the editor's JSON
file workflow.

With Foundry running, run `node tests/mcp.mjs` to exercise the MCP endpoint
and reopen a tool-generated design in the browser.

## Catalogue and production estimates

Set `VANILLA` to a local Java 1.21.1 client JAR. A vanilla-only build works
with an empty mods directory. Regenerate the catalogue and rebuild the web
bundle together after changing versions. Keep the extracted assets local.

Inspect `public/samples.png` or a category sheet such as `public/roof.png`.
The catalogue records unsupported states and missing models under
`unsupported`, and unhandled recipes under `unresolved_recipes`. Only full
cubes, dry slabs and straight stairs with supported states, and iron bars
with neighbor resolution are eligible for automatic placement. A missing
required role stops the build. Surface colors approximate model faces by
area, orientation, variant weight and opacity. Custom renderers, biome tint
and occlusion can change the appearance in game.

The input counts assume enabled recipes, access to the harvested resources
in `production.py`, and suitable equipment. They omit fuel, machine time,
tools, and byproduct credits. Copper weathering assumes unwaxed copper
and time to oxidize. Quantities use complete batches for each requested
material. Different materials can leave reusable offcuts. Bulk and detail
tiers are selection heuristics. Conditional recipes, unsupported processes
and probabilistic drops cannot establish a supply route on their own.

## Profile snapshots and alternatives

Edit `web/profiles.json` to add a profile. Match the key to its name. Schema
version 1 uses four preferred roof forms, wall and window proportions, pier
and cornice roles, timber and gallery flags, a default stack count and an
editable entrance. Cornices require a family with stairs and slabs. Rebuild
both frontend and server so the legacy name lookup uses the same definitions.

New projects include the profile snapshot in each plan. Older profile names
resolve against the bundled definitions when opened. MCP `create_design`
accepts a name or snapshot in `profile`. Explicit plan settings override
defaults. Existing alternatives retain their seeds. At the end of the list,
Next advances each unlocked layer, including disabled layers, and commits
the alternative after successful rendering.

Run `python -m unittest discover tests` and `node tests/alternatives.mjs` for
the standalone catalogue and navigation checks. Generate local assets before
`cargo test --locked` and the browser tests.
