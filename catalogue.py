"""Build a small local resource pack and inspect the installed recipe graph."""

import json
import os
from collections import defaultdict
from contextlib import ExitStack
from dataclasses import dataclass, field
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

import cv2
import numpy as np

ROLES = {
    "brick": [
        "createdeco:long_red_bricks",
        "minecraft:bricks",
        "createdeco:scarlet_bricks",
        "createdeco:umber_bricks",
        "createdeco:short_red_bricks",
    ],
    "base": [
        "dndecor:cut_stone_bricks",
        "minecraft:stone_bricks",
        "architects_palette:basalt_tiles",
        "create:cut_andesite_bricks",
    ],
    "roof": [
        "create:cut_deepslate_bricks",
        "dndecor:cut_blackstone_bricks",
        "minecraft:deepslate_tiles",
        "minecraft:deepslate_bricks",
        "minecraft:polished_blackstone_bricks",
    ],
    "trim": [
        "create:cut_limestone_bricks",
        "createdeco:pearl_bricks",
        "minecraft:sandstone",
        "minecraft:stone_bricks",
        "minecraft:bricks",
    ],
    "glass": [
        "createdeco:iron_window",
        "create:ornate_iron_window",
        "minecraft:gray_stained_glass",
    ],
    "iron": [
        "create:industrial_iron_block",
        "dndecor:industrial_plating_block",
        "minecraft:polished_blackstone",
        "minecraft:iron_block",
        "bellsandwhistles:metro_casing",
    ],
    "wood": ["minecraft:dark_oak_planks", "minecraft:spruce_planks"],
    "grille": ["minecraft:iron_bars"],
}


def block_families() -> dict[str, dict[str, str]]:
    families = {}
    for role, names in ROLES.items():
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
    return families


def location(name: str, folder: str, extension: str = ".json") -> str:
    namespace, resource = name.split(":") if ":" in name else ("minecraft", name)
    return f"assets/{namespace}/{folder}/{resource}{extension}"


CRAFTING_TYPES = {
    "minecraft:stonecutting",
    "minecraft:crafting_shaped",
    "minecraft:crafting_shapeless",
}


@dataclass
class Resources:
    assets: dict[str, ZipFile] = field(default_factory=dict)
    recipes: dict[str, list[dict]] = field(default_factory=lambda: defaultdict(list))
    tags: dict[str, list] = field(default_factory=dict)
    pack: dict[str, bytes] = field(default_factory=dict)

    def index(self, archive: ZipFile) -> None:
        for path in archive.namelist():
            if path.startswith("assets/"):
                self.assets[path] = archive
            elif path.endswith(".json") and "/tags/item/" in path:
                namespace, name = path[5:-5].split("/tags/item/")
                values = json.loads(archive.read(path))["values"]
                self.tags.setdefault(f"{namespace}:{name}", []).extend(values)
            elif path.endswith(".json") and "/recipe/" in path:
                recipe = json.loads(archive.read(path))
                result = recipe.get("result")
                if not isinstance(result, dict) or "id" not in result:
                    continue
                if recipe.get("type") in CRAFTING_TYPES:
                    self.recipes[result["id"]].append(recipe)

    def collect(self, path: str) -> bytes:
        if path not in self.assets:
            raise FileNotFoundError(f"Missing required JAR asset {path}")
        if path not in self.pack:
            self.pack[path] = self.assets[path].read(path)
        return self.pack[path]

    def model_textures(self, name: str) -> dict[str, str]:
        model = json.loads(self.collect(location(name, "models")))
        textures = {}
        if "parent" in model:
            textures.update(self.model_textures(model["parent"]))
        textures.update(model.get("textures", {}))
        return textures

    def collect_textures(self, state: dict) -> np.ndarray:
        variants = list(state.get("variants", {}).values())
        variants.extend(part["apply"] for part in state.get("multipart", []))
        sample = None
        for variant in variants:
            parts = variant if isinstance(variant, list) else [variant]
            for part in parts:
                for texture in self.model_textures(part["model"]).values():
                    if texture.startswith("#"):
                        continue
                    data = self.collect(location(texture, "textures", ".png"))
                    sample = decode_texture(data)

        if sample is None:
            raise ValueError(f"No texture found for {state}")
        return sample

    def inspect(self, name: str, shape: str) -> tuple[dict, np.ndarray]:
        if location(name, "models/item") not in self.assets:
            raise ValueError(f"Missing item model for {name}")
        if not self.recipes.get(name):
            raise ValueError(f"No supported production recipe for {name}")

        state = json.loads(self.collect(location(name, "blockstates")))
        plain_cube = shape == "full" and name != "minecraft:iron_bars"
        if plain_cube and set(state.get("variants", {})) != {""}:
            raise ValueError(f"Stateful cube {name} requires explicit placement rules")
        sample = self.collect_textures(state)
        block = {
            "shape": shape,
            "state": state,
            "recipes": self.recipes[name],
            "placement": "single-item",
            **classify(sample),
        }
        return block, sample


def classify(image: np.ndarray) -> dict:
    pixels = image.astype(float) / 255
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


def decode_texture(data: bytes) -> np.ndarray:
    image = cv2.imdecode(np.frombuffer(data, np.uint8), cv2.IMREAD_UNCHANGED)
    if image is None:
        raise ValueError("Cannot decode block texture")
    if image.ndim == 2:
        return cv2.cvtColor(image, cv2.COLOR_GRAY2RGBA)
    if image.shape[2] == 3:
        return cv2.cvtColor(image, cv2.COLOR_BGR2RGBA)
    return cv2.cvtColor(image, cv2.COLOR_BGRA2RGBA)


def contact_sheet(
    samples: dict[str, np.ndarray], blocks: dict, destination: Path
) -> None:
    rows = (len(samples) + 3) // 4
    background = np.array([37, 41, 50], dtype=np.uint8)
    sheet = np.full((rows * 100, 1280, 3), background, dtype=np.uint8)
    ordered = sorted(samples.items(), key=lambda entry: blocks[entry[0]]["oklab"])

    for index, (name, image) in enumerate(ordered):
        left = index % 4 * 320
        top = index // 4 * 100
        tile = cv2.resize(image, (64, 64), interpolation=cv2.INTER_NEAREST)
        alpha = tile[:, :, 3:] / 255
        visible = tile[:, :, :3] * alpha + background * (1 - alpha)
        sheet[top : top + 64, left : left + 64] = visible
        cv2.putText(
            sheet,
            name,
            (left, top + 82),
            cv2.FONT_HERSHEY_SIMPLEX,
            0.38,
            (250, 250, 250),
            1,
            cv2.LINE_AA,
        )

    if not cv2.imwrite(str(destination), cv2.cvtColor(sheet, cv2.COLOR_RGB2BGR)):
        raise OSError(f"Could not write {destination}")


def source_references() -> dict[str, list[str]]:
    sources = {}
    terms = ("WindowBlock", "Schematicannon", "BrickBlock")
    for root in ("Create", "CreateDeco", "CreateDesignNDecor"):
        matches = []
        for path in sorted(Path("resources", root, "src").rglob("*.java")):
            source = path.read_text(encoding="utf-8", errors="replace")
            if any(term in source for term in terms):
                matches.append(path.name)
        sources[root] = matches
    return sources


def ingredient_tags(value):
    if isinstance(value, dict):
        if "tag" in value and isinstance(value["tag"], str):
            yield value["tag"]
        for child in value.values():
            yield from ingredient_tags(child)
    elif isinstance(value, list):
        for child in value:
            yield from ingredient_tags(child)


def build_catalogue(jars: list[Path], output: Path) -> None:
    resources = Resources()
    families = block_families()
    blocks = {}
    samples = {}

    with ExitStack() as archives:
        for jar in jars:
            resources.index(archives.enter_context(ZipFile(jar)))
        for family in families.values():
            for shape, name in family.items():
                blocks[name], samples[name] = resources.inspect(name, shape)

    used_tags = set(ingredient_tags(blocks))
    catalogue = {
        "roles": ROLES,
        "families": families,
        "blocks": blocks,
        "tags": {
            key: values for key, values in resources.tags.items() if key in used_tags
        },
        "jars": [jar.name for jar in jars],
        "sources": source_references(),
    }

    output.mkdir(exist_ok=True)
    contact_sheet(samples, blocks, output / "samples.png")
    with ZipFile(output / "pack.zip", "w", ZIP_DEFLATED) as bundle:
        for path, data in resources.pack.items():
            bundle.writestr(path, data)
    (output / "catalogue.json").write_text(
        json.dumps(catalogue, indent=2), encoding="utf-8"
    )
    print(len(blocks), "verified block items")


def main() -> None:
    profile = Path(os.getenv("PROFILE", "resources/minefactory")).resolve()
    default_jar = profile.parents[1] / "Install/versions/1.21.1/1.21.1.jar"
    vanilla = Path(os.getenv("VANILLA", default_jar))
    jars = [vanilla, *sorted((profile / "mods").glob("*.jar"))]
    build_catalogue(jars, Path("public"))


if __name__ == "__main__":
    main()
