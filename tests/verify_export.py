"""Read the browser download independently of the Rust NBT implementation."""

import json
from collections import Counter
from pathlib import Path

import nbtlib
from nbtlib import Int, List

preview = json.loads(Path("/tmp/preview.json").read_text())
structure = nbtlib.load("/tmp/Rail Works.nbt")
catalogue = json.loads(Path("public/catalogue.json").read_text())
references = Path("resources/minefactory/schematics").glob("*.nbt")
for reference in references:
    original = nbtlib.load(reference)
    assert structure["DataVersion"] == original["DataVersion"]
    assert set(structure.keys()) == set(original.keys())

assert isinstance(structure["size"], List[Int])
assert structure["DataVersion"] == 3955
assert len(structure["blocks"]) == len(preview)
minimum = [min(block["pos"][axis] for block in preview) for axis in range(3)]
placed = Counter()
for expected, entry in zip(preview, structure["blocks"], strict=True):
    assert isinstance(entry["pos"], List[Int])
    assert list(entry["pos"]) == [
        value - start for value, start in zip(expected["pos"], minimum, strict=True)
    ]
    state = structure["palette"][entry["state"]]
    assert state["Name"] == expected["id"]
    assert state.get("Properties", {}) == expected["properties"]
    item = catalogue["blocks"][expected["id"]]
    production = item["production"]
    assert production["tier"] in {"bulk", "detail"}
    assert item["recipes"] or production["chain"] == [expected["id"]]
    placed[str(state["Name"])] += 1

assert placed == Counter(block["id"] for block in preview)
assert "minecraft:air" not in placed
print(f"Verified {len(preview)} placements and {len(placed)} material counts.")
