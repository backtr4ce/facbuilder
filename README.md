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

To have an AI generate a building directly as JSON, give it
[the building recipe guide](AI_BUILDING_JSON.md). It documents the complete
project format, generation checks, and the required Base64 design-code output.

Run Foundry, then connect a Streamable HTTP MCP client to
`http://127.0.0.1:8147/mcp`. In Codex, register it with
`codex mcp add foundry --url http://127.0.0.1:8147/mcp`.

### Edit a building with an agent

In **Project → Design code / MCP**, click **Start session** to create a copy
of the current project. Copy the short session ID and give it to an agent
connected to this same Foundry server. For example, ask it to inspect the
roof, try two chimneys, and report the changed blocks before committing.
Use **Load session** with that ID to bring the latest revision back into
the editor. Loading replaces your local project after confirmation. Local
changes and session edits stay separate until you load. Save the result as
a project or design code to keep it.

Anyone with server access and the ID can edit or close that session.
Sessions are held in memory for an hour after last use and disappear on
restart. There are up to 32 sessions with 128 MiB of shared compressed
storage. Close finished sessions to free space.

### Agent workflow

1. With a shared ID, call `read_session` with `view: "settings"` to get the
   current revision. To start independently, call `open_session` with one of
   `code`, `project`, or `footprint`. A footprint takes the same arguments
   as `create_design`.
2. Use `read_session` with `materials` to find valid families, `cells` for
   resolved [x,z,zone] rows, `slice` and a height `y` for a map, or `blocks`
   for exact IDs and states. Blocks and cells return up to 200 entries. Pass
   `next_offset` as `offset` for the next page. Use `project` for full JSON.
3. Pass the revision to `edit_session`. For example, preview a grouped pair
   of roof stacks and a new window layout with these arguments.

```json
{
  "session_id": "<shared ID>",
  "revision": 0,
  "preview": true,
  "operations": [
    {"op": "layer", "name": "details", "enabled": true, "count": 2, "beside": false},
    {"op": "layer", "name": "openings", "seed": 321}
  ]
}
```

Review the warnings and added, changed and removed counts. Repeat with
`preview: false` to commit. Read again after a stale revision error.
A rejected edit changes nothing. `configure` sets plan fields, merges
palette roles and replaces supplied zones, ports or exclusions. `rectangle`
adds, rezones or removes interior cells using inclusive [x,z] corners.
`fill` places manual blocks between inclusive [x,y,z] corners. Use the same
corners for a single block, an empty ID for air, or `replace` to match a
specific material. Copy valid state properties from a similar placed block.
`reset` clears manual overrides in the box. Each batch allows 256 operations
and up to 32,768 total fill and rectangle positions.

Use `history_session` with direction `undo` or `redo` for the last 20
batches. `save_session` returns a design code by default or NBT when given
`schematic_name`. Pass the latest revision to history, save and
`close_session`. Keep the session open until the user has loaded the result.

### Factory inputs and outputs

Call `read_session` with `view: "connections"` to find existing openings and
wall runs with endpoints, outward normals and eave heights. For example,
use this `operations` array in `edit_session` for a hall with a north wall
at z = −1 and a free east wall.

```json
[
  {"op":"set_io","name":"Ore","flow":"input","kind":"Conveyor","side":"North","at":[8,-1],"sill":1},
  {"op":"set_io","name":"Steam","flow":"output","kind":"Pipe","side":"East","sill":3}
]
```

Omit `at` to choose a center automatically. Set `width` and `height` to
override the opening size. Each `set_io` replaces the complete request
with that name and keeps unrelated requests. Use
`{"op":"remove_io","name":"Steam"}` to delete one. Inspect the resolved
coordinates with `connections` after committing.

The plan shows teal arrows pointing in and rust arrows pointing out.
These openings reserve a clear passage through the wall and one block on
each side. A blocked passage rejects the edit. Install machinery or
conveyors separately.

### Standalone tools

- `create_design` generates an editable design from inclusive footprint
  rows in the form `[z, first_x, last_x]`. It returns a compact design code
  and a summary. Ask the model to give you the complete code.
- `inspect_design` returns block quantities, connection positions, and
  warnings for a design code.
- `export_schematic` returns the requested filename and Base64 NBT bytes.
  Decode the bytes to that filename, or use the editor's regular NBT download.

Choose **Project → Design code / MCP** in Foundry and paste the code to open it. **Copy code**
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

## Placing entrances

In **Draw plan → Connection**, choose the opening type. Each green cell
is a possible center. Hover to preview the entire width. One click places
one complete opening, including all seven blocks of a standard rail entrance.
Leave a wall block between openings. Right-click any part of a colored
opening to remove it, or select **Remove on map** and click. Erasing its wall
also removes the opening. Undo restores both together.

Use Pedestrian on courtyard walls or on one wall shared by two interiors.
Touching zones have continuous floor space at walking height and need no
door between them. Openings that conflict with reserved space or locked
blocks reject the edit. The previous design remains available.

## Wall colors and material availability

Click a placed block in 3D and clear its family checkbox to regenerate
without that family throughout the building. Open **Building materials**
in the inspector to re-enable related families. The last available option
for a required role stays enabled. Locked blocks and manual edits stay
intact. Resolve any conflicts they cause before retrying the change.

To remove all sandstone variants, open **Materials & placed blocks → Permitted
families**, search for `sandstone` and choose **Disable matches**. The
restriction also covers window frames, slabs, stairs and masonry shading.
Search by mod namespace to review materials from one mod. A dagger marks
opaque wall materials with unverified supply. They start disabled. Enable
them explicitly if the installed pack makes them available.

Set **Global seed** and press Enter or **Apply seed**. **Random** chooses
a new value and **Next** advances by one at the end of the alternatives.
The same footprint, settings, catalogue and seed reproduce the building.
The seed drives automatic materials, floor pattern, roof, masonry, openings,
trusses and chimney placement. It preserves the drawn floor plan. Older
projects retain their local variations until you apply a global seed.

Use **Next color palette** to change materials independently. Applying a
global seed clears that override. Manually selected families and locked
blocks stay fixed. Choose Auto to unpin a family. Dark and light courses,
opening trim, stairs, slabs, caps, floor surface and joints have their own
selectors. **Placed blocks** counts actual blocks in the generated design.

In MCP use `configure` with `seed` to reproduce the global control.
`read_session` with `view: "materials"` lists role choices.
`palette_seed` overrides only colors. `permitted` replaces the enabled
families. To start with the default set, subtract `optional` from family keys.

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
Next advances the global seed and commits
the alternative after successful rendering.

Run `python -m unittest discover tests` and `node tests/alternatives.mjs` for
the standalone catalogue and navigation checks. Generate local assets before
`cargo test --locked` and the browser tests.

## Frames and detached chimneys

Under **Trusses**, enable supports and choose Auto, Beam, Warren or Pratt.
Choose a timber, metal or masonry palette role, or follow the profile.
Frame spacing controls the distance along the hall. Panel width controls
the diagonal subdivisions across it. Chord depth is the vertical separation
between the two horizontal members. Zero uses automatic sizing. A single
beam needs zero depth.

Max span measures the distance between bearings, including the wall cells
on either side of each continuous cross section. Zero automatically places at least one bearing per
frame when columns are allowed. The target span is two profile bays,
tightening to one bay for eaves at least four bays high. Disable interior
columns to leave the floor clear. For a span limit of five and a bearing distance of
twelve, enable **Allow columns inside** to get two intermediate columns
and three four-block spans. A disallowed column or insufficient space
above the clearance can prevent generation. The editor keeps the last
accepted settings and shows the conflict.

**Spread footings** enables interior columns. Each intermediate column gets a 3 × 3 base
with sloped edges and slab corners at floor level. The planner checks
that the entire base fits within its zone. Short spans with no columns
need no footings. Set `framing.spread_footings` in MCP with columns
enabled.

The planner covers continuous rows with frame lines using the earliest
ending interval first. It splits cross sections at gaps and distributes
the minimum number of intermediate bearings evenly. Auto can omit low
sections without room above clearance. Explicit frame types require room
for the requested members. These rules lay out Minecraft blocks. They do
not model loads, material strengths or structural safety.

Use **Draw plan → Exterior** to mark detached chimney land in blue. This
does not add usable floor or expand the wall allowance. Enclosed courtyards,
interior cells, walls, exclusions and occupied ground are unavailable.
Erase the blue cells or choose **Use automatic exterior** to restore the
automatic band. New plans use seven blocks measured from the interior.
Older projects inherit wall allowance until an exterior depth is set.

Under **Chimneys**, choose **Beside building**. Compact shafts occupy 1 × 1,
wide shafts require a clear 3 × 3, and Auto can use either. The gap counts
empty blocks between shaft bodies. A projecting cap needs an extra
course of land around the shaft on all four sides. Tight sites use a
flush cap. A selected compass side restricts the
yard beyond that outer wall. North is negative Z and east is positive X.
Placement retries from different directions when the first layout fails.
A placement error describes what the generator could fit, without proving
every other arrangement impossible.

For MCP sessions, use a configuration operation like this one and enable
the corresponding layers in the same batch. The optional `yard` field is
an array of [x,z] cells. An empty array restores automatic placement.

```json
[
  {"op":"configure","columns":true,
   "framing":{"style":"Warren","spacing":6,"depth":2,"span":8},
   "stacks":{"size":"Wide","side":"East","gap":2,"yard_depth":6}},
  {"op":"layer","name":"supports","enabled":true,"amount":4},
  {"op":"layer","name":"details","enabled":true,"count":2,"beside":true}
]
```
