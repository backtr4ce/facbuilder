"""Build a small local resource pack and inspect the installed recipe graph."""

import io
import json
import os
from collections import defaultdict
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

import numpy as np
from PIL import Image, ImageDraw

profile = Path(os.getenv("PROFILE", "resources/minefactory")).resolve()
vanilla = Path(
    os.getenv("VANILLA", profile.parents[1] / "Install/versions/1.21.1/1.21.1.jar")
)
output = Path("public")
output.mkdir(exist_ok=True)
assets = {}
recipes = defaultdict(list)
tags = {}
jars = [vanilla, *sorted((profile / "mods").glob("*.jar"))]
for jar in jars:
    archive = ZipFile(jar)
    for path in archive.namelist():
        if path.startswith("assets/"):
            assets[path] = archive
        elif "/tags/item/" in path and path.endswith(".json"):
            namespace, name = path[5:-5].split("/tags/item/")
            tags[namespace + ":" + name] = json.loads(archive.read(path))["values"]
        elif "/recipe/" in path and path.endswith(".json"):
            recipe = json.loads(archive.read(path))
            result = recipe.get("result", {})
            if recipe.get("type") in (
                "minecraft:stonecutting",
                "minecraft:crafting_shaped",
                "minecraft:crafting_shapeless",
            ) and isinstance(result, dict):
                recipes[result.get("id")].append(recipe)

roles = {
    "brick": [
        "createdeco:long_red_bricks",
        "minecraft:bricks",
        "createdeco:scarlet_bricks",
        "createdeco:umber_bricks",
        "createdeco:short_red_bricks",
    ],
    "base": [
        "architects_palette:heavy_stone_bricks",
        "minecraft:stone_bricks",
        "dndecor:cut_stone_bricks",
        "create:cut_andesite_bricks",
    ],
    "roof": [
        "minecraft:deepslate_tiles",
        "minecraft:deepslate_bricks",
        "minecraft:polished_blackstone_bricks",
    ],
    "trim": ["minecraft:sandstone", "minecraft:stone_bricks", "minecraft:bricks"],
    "glass": [
        "createdeco:iron_window",
        "create:ornate_iron_window",
        "minecraft:gray_stained_glass",
    ],
    "iron": [
        "create:industrial_iron_block",
        "minecraft:polished_blackstone",
        "minecraft:iron_block",
    ],
    "wood": ["minecraft:dark_oak_planks", "minecraft:spruce_planks"],
    "grille": ["minecraft:iron_bars"],
}
families = {}
for role, names in roles.items():
    for name in names:
        family = families.setdefault(name, {"full": name})
        if role in ("roof", "trim", "wood") or name in (
            "minecraft:bricks",
            "minecraft:stone_bricks",
        ):
            stem = name.removesuffix("_planks")
            if stem.endswith(("bricks", "tiles")):
                stem = stem[:-1]
            for shape in ("stairs", "slab"):
                family[shape] = stem + "_" + shape


def location(name, folder, extension=".json"):
    namespace, resource = name.split(":") if ":" in name else ("minecraft", name)
    return f"assets/{namespace}/{folder}/{resource}{extension}"


pack = {}


def read(path):
    pack[path] = assets[path].read(path)
    return json.loads(pack[path])


def model(name):
    data = read(location(name, "models"))
    textures = model(data["parent"]) if "parent" in data else {}
    textures.update(data.get("textures", {}))
    return textures


def classify(image):
    pixels = np.asarray(image.convert("RGBA"), float) / 255
    rgb = pixels[pixels[:, :, 3] > 0.2, :3]
    linear = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    lms = np.cbrt(
        linear.mean(axis=0)
        @ np.array(
            [
                [0.412222, 0.536333, 0.051446],
                [0.211903, 0.6807, 0.107397],
                [0.088302, 0.281719, 0.629979],
            ]
        ).T
    )
    lab = (
        np.array(
            [
                [0.210454, 0.793618, -0.004072],
                [1.977998, -2.428592, 0.450594],
                [0.025904, 0.782772, -0.808676],
            ]
        )
        @ lms
    )
    return {
        "oklab": lab.round(4).tolist(),
        "tone": "dark" if lab[0] < 0.5 else "light" if lab[0] > 0.72 else "mid",
        "neutral": bool(np.linalg.norm(lab[1:]) < 0.04),
    }


blocks = {}
samples = {}
for family in families.values():
    for shape, name in family.items():
        state = read(location(name, "blockstates"))
        assert location(name, "models/item") in assets and recipes[name], name
        variants = list(state.get("variants", {}).values()) + [
            part["apply"] for part in state.get("multipart", [])
        ]
        for variant in variants:
            for part in variant if isinstance(variant, list) else [variant]:
                for texture in model(part["model"]).values():
                    if texture.startswith("#"):
                        continue
                    path = location(texture, "textures", ".png")
                    pack[path] = assets[path].read(path)
                    samples[name] = Image.open(io.BytesIO(pack[path])).convert("RGBA")
        blocks[name] = dict(
            shape=shape,
            state=state,
            recipes=recipes[name],
            placement="single-item",
            **classify(samples[name]),
        )

sheet = Image.new("RGB", (960, 88 * ((len(samples) + 3) // 4)), "#252932")
draw = ImageDraw.Draw(sheet)
for i, (name, image) in enumerate(
    sorted(samples.items(), key=lambda entry: blocks[entry[0]]["oklab"])
):
    x, y = i % 4 * 240, i // 4 * 88
    tile = image.resize((56, 56), Image.Resampling.NEAREST)
    sheet.paste(tile, (x, y), tile)
    draw.text((x, y + 58), name)
sheet.save(output / "samples.png")
with ZipFile(output / "pack.zip", "w", ZIP_DEFLATED) as bundle:
    for path, data in pack.items():
        bundle.writestr(path, data)
used_tags = {key: values for key, values in tags.items() if key in json.dumps(blocks)}
sources = {}
for root in ("Create", "CreateDeco", "CreateDesignNDecor"):
    paths = list(Path("resources", root, "src").rglob("*.java"))
    sources[root] = [
        p.name
        for p in paths
        if any(
            word in p.read_text(errors="ignore")
            for word in ("WindowBlock", "Schematicannon", "BrickBlock")
        )
    ]
catalogue = {
    "roles": roles,
    "families": families,
    "blocks": blocks,
    "tags": used_tags,
    "jars": [jar.name for jar in jars],
    "sources": sources,
}
(output / "catalogue.json").write_text(json.dumps(catalogue, indent=2))
print(len(blocks), "verified block items")
