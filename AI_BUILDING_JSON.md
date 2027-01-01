# Foundry building recipes: instructions for AI agents

Use this guide to generate an editable Minecraft industrial building directly as
JSON, without using the MCP tools. A **recipe** is a Foundry project, containing
an architectural plan rather than a list of every generated block.

**The final deliverable must be the complete project encoded as standard Base64.**
Construct and validate JSON first, then encode its UTF-8 bytes with a real encoder.
Return one complete, copyable code block containing the Base64 string. Do not
handwrite, truncate, or replace the code with an explanation of how to encode it.
The user pastes it into **Project → Design code / MCP** and selects **Open code**.
Saving the source `.json` alongside the code is useful but does not replace the
encoded deliverable.

## 1. Workflow

1. Translate the requested building into usable interior cells, heights, roof
   forms, openings, materials, and optional chimneys or framing.
2. Create a project with `plan` and `alternatives: []`. Use explicit positive
   zone IDs when particular halls need particular heights or roofs.
3. Include all eight layer settings, even for disabled layers. Start with the
   complete example below and modify it.
4. If the local app is available, send the plan to `POST /api/design` to check
   generation. Correct errors and review warnings. JSON parsing alone does not
   establish that the generator can build the recipe.
5. Serialize the **whole project**, encode it as standard Base64, and decode it
   once to verify exact round-trip equality. Deliver that code.

Do not confuse the three JSON shapes:

| Purpose | Shape |
| --- | --- |
| Editable project, file import, and Base64 design code payload | `{"plan": {…}, "alternatives": []}` |
| HTTP generation request | `{"plan": {…}, "download": false}` |
| HTTP generation response | Generated blocks, walls, apertures, warnings, etc.; not an editable recipe |

`rows`, MCP operation names such as `configure`, and MCP session IDs are not
fields in the project format. Expand rectangles or rows into individual `cells`.
JSON must have quoted keys, no comments, no trailing commas, and no placeholders.

## 2. Coordinates and geometry

- All dimensions are integer Minecraft blocks. X increases east; Z increases
  south. North is negative Z; west is negative X.
- `cells` entries are **`[x, z, zoneId]`**, not `[x, y, z]`. They describe usable
  interior at ground level. Do not include the outside wall in this footprint.
- A rectangle from X=0 through 19 and Z=0 through 11 contains 240 cells, each
  listed once. Walls are generated one block outside it, so its wall envelope is
  X=-1 through 20 and Z=-1 through 12 before projecting details.
- Zone ID `0` asks Foundry to split the interior into rectangular masses
  automatically. Positive IDs group cells into explicit masses. Use separate
  IDs for distinct halls; prefer connected rectangles per explicit ID because
  roof geometry derives from that zone's bounding rectangle.
- `zones` is an object whose keys are stringified zone IDs, e.g.
  `"1": {"height": 12, "roof": "Monitor"}`. Settings do not assign cells to a
  zone. Put the matching ID in each cell. A `"0"` entry does not provide a
  universal override for automatically assigned zones.
- Touching interiors have continuous walking space; a different zone ID does
  not create a full-height dividing wall. `partitions` creates hanging dividers.
- Omitted interior cells create gaps or courtyards. `excluded` reserves sites
  against construction; it is not the way to label a courtyard. Exclusions
  next to an interior can remove its wall and produce warnings.
- `yard` marks exterior land usable for detached chimneys. It adds no interior.
- Manual block `pos` values use the different order **`[x, y, z]`**. Walking
  space begins at Y=0; optional floor blocks are at Y=-1. Keep the required
  interior volume clear from Y=0 up to, but excluding, `clearance`.

## 3. Complete project example

This small service building has a 6 × 4 usable interior, a fixed gable roof,
an automatically positioned pedestrian entrance, a floor, and no chimneys.
It is intentionally compact enough to show every cell; generate larger arrays
programmatically for larger buildings.

```json
{
  "plan": {
    "seed": 0,
    "cells": [
      [0,0,1], [1,0,1], [2,0,1], [3,0,1], [4,0,1], [5,0,1],
      [0,1,1], [1,1,1], [2,1,1], [3,1,1], [4,1,1], [5,1,1],
      [0,2,1], [1,2,1], [2,2,1], [3,2,1], [4,2,1], [5,2,1],
      [0,3,1], [1,3,1], [2,3,1], [3,3,1], [4,3,1], [5,3,1]
    ],
    "excluded": [],
    "yard": [],
    "zones": {"1": {"height": 7, "roof": "Gable"}},
    "profile": {
      "name": "Service",
      "version": 1,
      "bay_width": 4,
      "extra_courses": 1,
      "roofs": ["Gable", "Shed", "Flat", "Gambrel"],
      "stacks": 0,
      "pier": "brick",
      "cornice": "trim",
      "timber": false,
      "gallery": false,
      "window_width": 3,
      "entrance": {"kind": "Pedestrian", "width": 2, "height": 3}
    },
    "clearance": 4,
    "allowance": 2,
    "expand": false,
    "layers": {
      "shell":      {"enabled": true,  "seed": 0, "amount": 0,   "locked": false},
      "roof":       {"enabled": true,  "seed": 0, "amount": 2,   "locked": false},
      "openings":   {"enabled": true,  "seed": 0, "amount": 100, "locked": false},
      "foundation": {"enabled": true,  "seed": 0, "amount": 1,   "locked": false},
      "supports":   {"enabled": false, "seed": 0, "amount": 4,   "locked": false},
      "floor":      {"enabled": true,  "seed": 0, "amount": 5,   "locked": false},
      "partitions": {"enabled": false, "seed": 0, "amount": 3,   "locked": false},
      "details":    {"enabled": false, "seed": 0, "amount": 10, "count": 0, "beside": false, "locked": false}
    },
    "windows": 3,
    "columns": false,
    "ports": [
      {"at": null, "kind": "Pedestrian", "width": 2, "height": 3, "sill": 0, "sealed": false}
    ],
    "complexity": 2,
    "framing": {"spread_footings": false, "style": "Auto", "material": "Auto", "spacing": 0, "span": 0, "depth": 0},
    "stacks": {"side": "Auto", "size": "Auto", "gap": 1, "yard_depth": 7},
    "palette_seed": null,
    "palette": {},
    "permitted": null,
    "edits": [],
    "locked_blocks": {}
  },
  "alternatives": []
}
```

## 4. Project and plan fields

Project `plan` is the currently displayed plan. `alternatives` contains other
complete plans, not patches. Keep it empty for one building. Optional
`alternativeIndex` is a camelCase integer from 0 through `alternatives.length`
inclusive; omit it for a new recipe. No outer version, name, or recipe key is
needed. Most plan keys use snake_case.

The following plan fields must be supplied for server deserialization:

| Field | Type | Meaning |
| --- | --- | --- |
| `cells` | array of `[x,z,zoneId]` | Nonempty usable interior; nonnegative zone IDs |
| `excluded` | array of `[x,z]` | Sites unavailable for construction |
| `zones` | object | Per-zone `{height, roof}` overrides; `{}` allows defaults |
| `profile` | object or built-in name string | Architectural profile; snapshot object recommended |
| `clearance` | integer | Minimum clear interior height, 2–384 |
| `allowance` | integer ≥1 | Exterior construction margin measured from interior cells; 2 is a useful start |
| `expand` | boolean | Adds one block to the ordinary construction margin |
| `layers` | object | All eight named layer configurations |
| `windows` | integer ≥1 | Requested window height, limited by available facade space |
| `columns` | boolean | Allow structural columns inside the usable footprint |
| `ports` | array | Explicit entrance requests; `[]` means no requested doors |
| `complexity` | unsigned byte | Use 0, 1, or 2 for progressively more architectural detail |
| `palette` | object of role → family ID | Manual material selections; `{}` selects automatically |
| `edits` | array of blocks | Manual placements/removals; normally `[]` |

Optional plan fields and defaults:

| Field | Default when omitted | Meaning |
| --- | --- | --- |
| `seed` | absent, legacy behavior | Global unsigned 32-bit seed; explicitly use 0–4294967295 for new recipes |
| `framing` | all automatic, spread footings false | Structural frame settings below |
| `stacks` | Auto side/size, gap 0, yard depth 0 | Chimney placement settings below |
| `yard` | `[]` | Explicit detached chimney land; empty selects automatic land |
| `palette_seed` | `null` | Unsigned 32-bit override for automatic materials only |
| `permitted` | `null` | Optional replacement whitelist of material families |
| `locked_blocks` | `{}` | Saved block snapshots keyed by generated layer |

Emit the complete template rather than relying on omitted-field behavior in
different clients. Unknown fields are not a supported extension mechanism.
`framing` and `stacks` explicitly reject unknown keys.

## 5. Profiles, zones, and roofs

Built-in names are case sensitive: `Manufacturing`, `Steam`, `Refinery`,
`Sawmill`, `Warehouse`, `Railway`, and `Service`. A name string resolves against
the installed profile library; an object embeds its settings for portability.
The example contains a complete snapshot. Copy other snapshots from
`web/profiles.json` when working in the repository.

| Profile field | Meaning / constraints |
| --- | --- |
| `name`, `version` | Nonempty label; version must be `1` |
| `bay_width` | Facade rhythm and default frame spacing, 2–384 |
| `extra_courses` | Main mass height added above clearance before variation, 0–384 |
| `roofs` | Exactly four preferred roof forms, none `Auto` |
| `stacks` | Default nonnegative chimney count, used when details count is null/omitted |
| `pier` | One of `iron`, `base`, `wood`, `brick`, `trim` |
| `cornice` | One of `trim`, `wood`, `roof`; needs suitable stair/slab families |
| `timber`, `gallery` | Boolean architectural flags |
| `window_width` | Preferred window width, 1–384, modified to fit facade bays |
| `entrance` | Default `{kind,width,height}` for editor controls; positive dimensions |

For a direct recipe, supply actual `ports` explicitly. A profile's entrance
setting does not automatically append a door to an empty `ports` array.

Roof values are case sensitive: `Auto`, `Gable`, `DoubleGable`, `Gambrel`,
`Shed`, `Monitor`, `Sawtooth`, `Flat`. `Auto` is allowed in zone overrides.
`height` is the eave height, not total ridge height or number of floors. A
positive explicit height must be at least `clearance`; 0 selects automatic
height. Allow headroom for the roof rise and chimneys below the build limit.
The longer bounding dimension determines ridge direction (X on a tie); there
is no public rotation field. Auto narrow wings can receive flat roofs.

## 6. Layers and variation

Every layer needs `enabled` (boolean), `seed` (unsigned 32-bit integer), and
`amount` (integer, absolute value at most 384). Optional `count` defaults to
null, `beside` to false, and `frozen_seed` can preserve a layer's root seed.
`locked` is editor state; set it false for new recipes. Actual saved geometry
is held separately in `locked_blocks`.

| Layer key | `amount` meaning | Useful starting value |
| --- | --- | --- |
| `shell` | Adjustment to profile facade bay width | 0 |
| `roof` | Pitch divisor; larger numbers generally give shallower slopes | 2 |
| `openings` | Automatic window coverage percentage, clamped to 0–100 | 100 |
| `foundation` | Foundation courses, effective minimum 1 | 1 |
| `supports` | Frame diagonal panel width | 4 |
| `floor` | Floor joint/pattern spacing, effective minimum 2 | 5 |
| `partitions` | Depth of hanging dividers at zone boundaries, constrained above clearance | 3 |
| `details` | Chimney height contribution, effective minimum 4 plus variation | 10 |

`details.count` selects an exact chimney count; null/omitted inherits the
profile. Use 0 to request none. `details.beside: true` requests detached
chimneys, false roof-mounted chimneys. These fields have no useful effect on
other layers. `openings.amount: 0` removes automatic windows while still
allowing requested ports; disabling the openings layer also disables ports
and is invalid when named I/O connections exist.

For reproducibility keep the same cells, settings, catalogue, and global seed.
Different seeds change materials and details without redrawing the interior.
Use `palette_seed` to vary only automatic colors. Use explicit zone heights,
roof forms, port positions, and palette selections when those must stay fixed.
Global seed 0 still permits deterministic local procedural variation.

## 7. Entrances and named inputs/outputs

Each port has `at` (`[x,z]` or null), `kind`, `width`, `height`, `sill`, and
`sealed`. Use kinds `Pedestrian`, `Freight`, or `Rail`. Typical dimensions are
2×3, 5×5, and 7×6 respectively; sizes are editable. `sill` is the opening's
bottom height. `sealed: true` makes a decorative sealed opening.

For automatic placement use `at: null`. For a fixed position, `at` must be a
**wall cell**, one block outside the usable footprint, at the center of the
entire requested opening. The center is wall-run index `start + floor(width/2)`;
even widths depend on wall-run ordering. Do not infer all aperture cells from
the center alone. Check returned `walls` and `apertures` when exact placement
matters. Leave one free wall block between openings and enough uninterrupted
wall for the complete width. The generator requires
`sill + height < eave` (strictly less).

Optional `io` makes an opening a named connection:

```json
{
  "at": null,
  "kind": "Freight",
  "width": 5,
  "height": 5,
  "sill": 0,
  "sealed": false,
  "io": {"name": "Receiving", "flow": "input", "side": "South"}
}
```

`flow` is lowercase `input` or `output`. `side` is `Auto`, `North`, `East`,
`South`, or `West`, and defaults to `Auto` if omitted. Side constraints live
inside `io`, not at the port's top level. Names must be nonempty and unique
after trimming whitespace. Named connections require enabled openings and
`sealed: false`; manual or locked blocks must not obstruct their passages.
Explicit pedestrian openings can use a shared wall; freight and rail openings
need a clear exterior approach. Adjacent interiors need no door between them.

## 8. Structural frames and detached chimneys

Enable the `supports` layer to generate frames. `framing` accepts:

- `style`: `Auto`, `Beam`, `Warren`, or `Pratt`.
- `material`: `Auto`, `Timber`, `Metal`, or `Masonry`.
- `spacing`: distance between frames, 0–384; 0 uses profile bay width.
- `span`: maximum bearing distance, 0 or 2–384; 0 chooses automatic columns.
  With columns allowed, automatic target span is normally two profile bays,
  reduced for tall halls. Insufficient room can prevent explicit frames.
- `depth`: vertical chord separation, 0–384; 0 fits available roof space.
  `Beam` requires depth 0 when supports are enabled.
- `spread_footings`: 3×3 bases for interior columns; needs `columns: true`
  when supports are enabled and enough space for each entire footing.

Keep structural members above clearance or allow valid columns. These settings
lay out Minecraft blocks and do not perform engineering load calculations.

`stacks` accepts `side` with the same compass values, `size` (`Auto`, `Compact`,
`Wide`), `gap` (0–64), and `yard_depth` (0–64). Compact shafts use 1×1, wide
shafts 3×3. Gap is empty space between bodies; the current generator enforces
at least one even when gap is 0. A projecting cap needs extra surrounding land.

For detached stacks enable details, set `beside: true`, set a modest `count`,
and use `yard_depth: 7` initially. Depth is measured from the usable interior;
0 inherits the ordinary exterior margin. Nonempty `yard` restricts placement
to those explicit exterior sites. Courtyard interiors, walls, exclusions,
occupied sites, and entrance approaches are unavailable. Yard land does not
enlarge the ordinary wall/detail allowance. If the requested count cannot fit,
generation fails: increase land, reduce size/count/gap, or change side.
Roof-mounted stacks require enabled roofing and suitable interior sites.

## 9. Materials, manual edits, and locks

Use `palette: {}` and `permitted: null` for catalogue-compatible automatic
materials. Material availability depends on the installed local catalogue;
never invent mod IDs or assume an arbitrary Minecraft block is supported.

`palette` maps architectural roles to **family keys**, not arbitrary stair or
slab IDs. The catalogue chooses each family's relevant block variant. Base
roles include `brick`, `base`, `trim`, `roof`, `wood`, `iron`, and `glass`.
Additional selectors include `shadow`, `highlight`, `frames`, `slabs`, `stairs`,
`caps`, `floor`, and `joints`. Inspect `public/catalogue.json` (or the running
app's `/catalogue.json`) for actual `roles`, `families`, `optional`, and `blocks`.
Floor/joint choices combine base, wood, and brick families; shadow/highlight
use brick choices, and frames/slabs/stairs/caps use trim choices.

`permitted` is a replacement family whitelist, not a blacklist. Null enables
all default families except the catalogue's `optional` families. An empty
array normally fails because required roles have no material. Explicit
palettes must be permitted and compatible with their role.

A manual block edit has this form (IDs must be verified in the catalogue):

```json
{"pos": [2, 8, 1], "id": "minecraft:iron_bars", "properties": {}, "layer": "manual"}
```

All block property values are strings. An edit with `id: ""` removes the block
at its position. Nonempty edits replace generated blocks and are assigned to
the manual layer. Exclusions hide edits, and edits still undergo clearance,
block-state, material, and named-passage validation. Empty `properties` is not
universally sufficient: use the catalogue's valid block states.

`locked_blocks` maps generated layer names to arrays of complete blocks with
matching `layer` ownership. Snapshots replace that layer's generated output,
then manual edits apply. Do not synthesize locks for a new building. Preserve
existing snapshots when asked to preserve those parts, and validate conflicts
after changing geometry. `locked: true` alone does not create a snapshot.

## 10. Validate using the local JSON endpoint

Foundry normally listens on `http://127.0.0.1:8147`. The editor uses:

```http
POST /api/design
Content-Type: application/json

{"plan": {"...": "the complete plan object"}, "download": false}
```

The body above illustrates the envelope only; replace the placeholder with a
real plan. This Python example validates a saved project without MCP:

```python
import json
import urllib.error
import urllib.request
from pathlib import Path

project = json.loads(Path("building.json").read_text(encoding="utf-8"))
body = json.dumps({"plan": project["plan"], "download": False}).encode("utf-8")
request = urllib.request.Request(
    "http://127.0.0.1:8147/api/design", data=body,
    headers={"Content-Type": "application/json"}, method="POST",
)
try:
    with urllib.request.urlopen(request, timeout=120) as response:
        design = json.load(response)
except urllib.error.HTTPError as error:
    raise SystemExit(error.read().decode("utf-8", errors="replace"))
print("Blocks:", len(design["blocks"]))
print("Warnings:", design["warnings"])
```

The response includes `blocks`, `palette` (resolved material IDs), `zones`
(`[x,z,zoneId]`), resolved `ports`, `apertures` (wall-site arrays), `walls`
(cells, outward normal, eave, access), `warnings`, and `nbt`. With
`download: false`, `nbt` is null. With true it contains Base64-encoded gzipped
Minecraft structure NBT, subject to export limits. **NBT Base64 is a schematic,
not an editable recipe code.** Use false for generation checks so export size
does not prevent checking an otherwise valid design.

Before delivery check that cells are unique, no site has conflicting zone IDs,
no interior overlaps `excluded`, all eight layers exist, settings use valid
case-sensitive enums, and every entrance and requested chimney fits. Interior
and yard X/Z coordinates must lie within ±30,000,000. Server height validation
uses a 384-block range; actual roof rise and resulting blocks must also fit.
If generation is unavailable, clearly state that only JSON and encoding were
checked; do not claim visual or generator validation.

## 11. Encode and deliver the final recipe

Recommended wire format:

```text
standard_Base64(UTF8(compact_JSON(whole_project)))
```

Use the standard alphabet (`+`, `/`, and `=` padding), not URL-safe Base64.
Do not prepend `data:`, a filename, quotes, or a custom header. Keep the code
on one line. Encode the project wrapper, not just `plan`, the HTTP request,
or the generated design response. UTF-8 supports non-ASCII connection names.

Run this after saving the final JSON:

```python
import base64
import json
from pathlib import Path

project = json.loads(Path("building.json").read_text(encoding="utf-8"))
assert isinstance(project["plan"], dict)
assert isinstance(project["alternatives"], list)
payload = json.dumps(project, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
code = base64.b64encode(payload).decode("ascii")
assert json.loads(base64.b64decode(code, validate=True).decode("utf-8")) == project
Path("building.base64.txt").write_text(code + "\n", encoding="ascii")
print(code)
```

Both editor and MCP decoders also accept `Base64(gzip(UTF8(JSON)))`, detected
by gzip magic bytes `1f 8b` after Base64 decoding. MCP emits that compressed
form; the editor normally emits plain JSON Base64. Plain JSON Base64 is the
recommended direct-generation output. If size warrants compression, encode
`gzip.compress(payload, mtime=0)` in the script and verify by decompressing
after decoding. Do not use zlib, zip, or double Base64. MCP imposes a 16 MiB
decoded JSON transfer budget; direct editor JSON imports are a separate path.

Deliver the actual full code, with a brief description and the validation
status. For long recipes provide the complete `building.base64.txt` artifact
as well. An ellipsis or abbreviated code is unusable.

## Implementation references

When maintaining this guide, check `src/plan.rs` for types and constraints,
`web/model.ts` for editor defaults and the HTTP envelope, `web/profiles.json`
for built-ins, `web/studio.ts` for project import and Base64 handling,
`src/layout.rs` for zones, `src/openings.rs` for entrance placement,
`src/construction.rs` for materials and edits, and `src/mcp.rs` for compressed
code compatibility. These sources define the current contract.
