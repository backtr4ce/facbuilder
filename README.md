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
