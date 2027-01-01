"""Discover local block assets and publish placement-compatible families."""

import json
import os
from collections import defaultdict
from contextlib import ExitStack
from pathlib import Path
from zipfile import ZIP_DEFLATED, BadZipFile, ZipFile, ZipInfo

from appearance import classify, contact_sheet
from assets import Resources, location
from production import SCARCE, analyze, members

MIN_OPAQUE = 0.97
TARGET_LIGHTNESS = {"roof": 0.32, "trim": 0.78, "base": 0.45, "wood": 0.4}
DEFAULT_LIGHTNESS = 0.55
MASONRY = {
    "brick",
    "bricks",
    "tiles",
    "concrete",
    "terracotta",
    "calcite",
    "scoria",
    "tuff",
    "limestone",
    "granite",
    "diorite",
    "andesite",
}


def geometry(name: str, state: dict, cube: bool) -> str:
    keys = set(state.get("variants", {}))
    if cube and keys == {""}:
        return "full"
    # Only iron bars have a neighbor resolver in Construction.
    if name == "minecraft:iron_bars" and "multipart" in state:
        return "full"
    if {"type=top", "type=bottom", "type=double"} <= keys:
        return "slab"
    if all(
        f"facing={d},half={h},shape=straight" in keys
        for d in ("north", "east", "south", "west")
        for h in ("top", "bottom")
    ):
        return "stairs"
    properties = sorted({p.split("=")[0] for k in keys for p in k.split(",") if p})
    reason = ",".join(properties) or (
        "multipart" if "multipart" in state else "non-cubic model"
    )
    raise ValueError(f"special placement required: {reason}")


def categories(name: str, tags: list[str]) -> list[str]:
    words = set(name.split(":")[1].split("_"))
    words.update(tag.split(":")[-1].split("/")[-1] for tag in tags)
    result = []
    if "powder" in words:
        return result
    if words & MASONRY or words & {
        "stone",
        "blackstone",
        "sandstone",
        "deepslate",
        "basalt",
    }:
        result.extend(["base", "floor", "trim", "pillar", "roof", "chimney"])
        if words & MASONRY:
            result.append("brick")
    if words & {"planks", "timber"}:
        result.extend(["wood", "partition", "floor", "pillar"])
    if words & {"glass", "window", "windows"}:
        result.extend(["glass", "frame"])
    if words & {"iron", "steel", "plating", "casing", "metal"} and not words & {
        "bars",
        "window",
        "ore",
        "raw",
    }:
        result.extend(["iron", "cladding"])
    if {"oxidized", "copper"} <= words:
        result.extend(["roof", "flashing", "gutter"])
    if name == "minecraft:iron_bars":
        result.append("grille")
    return result


def families_for(blocks: dict) -> dict[str, dict[str, str]]:
    families = {}
    for name, b in blocks.items():
        if b["shape"] != "full":
            continue
        family = {"full": name}
        for shape in ("slab", "stairs"):
            candidates = [
                x
                for x, v in blocks.items()
                if v["shape"] == shape
                and v["production"]["tier"] == "bulk"
                and (
                    v["textures"] == b["textures"]
                    or (
                        name in v["production"].get("chain", [])
                        and set(v["textures"]) & set(b["textures"])
                    )
                )
            ]
            if candidates:

                def score(x, name=name, b=b):
                    v = blocks[x]
                    return (
                        name not in v["production"]["chain"],
                        v["textures"] != b["textures"],
                        x.split(":")[0] != name.split(":")[0],
                        x,
                    )

                family[shape] = min(candidates, key=score)
        families[name] = family
    return families


def select(blocks: dict, families: dict) -> dict[str, list[str]]:
    roles = defaultdict(list)
    for name, family in families.items():
        b = blocks[name]
        for role in b["categories"]:
            if role in ("roof", "wood", "trim") and len(family) != 3:
                continue
            if b["production"]["tier"] != "bulk" and role != "grille":
                continue
            if b["opacity"] < MIN_OPAQUE and role not in ("glass", "frame", "grille"):
                continue
            roles[role].append(name)
    for role, names in roles.items():
        target = TARGET_LIGHTNESS.get(role, DEFAULT_LIGHTNESS)
        if role == "glass":
            names.sort(
                key=lambda n: (blocks[n]["opacity"], not blocks[n]["neutral"], n)
            )
            continue
        texture_weight = 1.0 if role == "trim" else 0.0
        names.sort(
            key=lambda n, target=target, weight=texture_weight: (
                abs(blocks[n]["oklab"][0] - target)
                + weight * blocks[n].get("variation", 0),
                n,
            )
        )
    if "brick" in roles:
        roles["brick"].sort(key=lambda name: "brick" not in name)
    # Dense neutral stone can substitute for metal on bulk structural members.
    if not roles["iron"]:
        roles["iron"] = [n for n in roles["base"] if blocks[n]["neutral"]]
    return roles


def optional_walls(blocks: dict, families: dict) -> list[str]:
    """Offer opaque masonry with unverified supply only by explicit opt-in."""
    return sorted(
        name
        for name in families
        if "brick" in blocks[name]["categories"]
        and blocks[name]["opacity"] >= MIN_OPAQUE
        and blocks[name]["production"]["tier"] == "unknown"
        and not any(term in name for term in SCARCE)
    )


def build_catalogue(jars: list[Path], output: Path):
    r = Resources()
    blocks = {}
    samples = {}
    with ExitStack() as stack:
        for jar in jars:
            try:
                r.index(stack.enter_context(ZipFile(jar)))
            except (OSError, BadZipFile) as error:
                raise RuntimeError(f"Cannot index JAR {jar}: {error}") from error
        supply, routes, unknown = analyze(r.recipes, r.tags, r.states)
        tags = defaultdict(list)
        for tag in sorted(r.block_tags):
            for item in members(r.block_tags, tag):
                tags[item].append(tag)
        for name in sorted(r.states):
            try:
                if location(name, "models/item") not in r.assets:
                    raise ValueError("no item model")
                state = json.loads(r.collect(location(name, "blockstates")))
                image, textures, cube = r.surfaces(state)
                shape = geometry(name, state, cube)
                recipes = [
                    {
                        "type": p.kind,
                        "result": {"id": name, "count": p.count},
                        "ingredients": [
                            {"item": g[0]} if len(g) == 1 else [{"item": x} for x in g]
                            for g in p.inputs
                        ],
                    }
                    for p in routes[name]
                ]
                production = (
                    supply[name].report() if name in supply else {"tier": "unknown"}
                )
                blocks[name] = dict(
                    shape=shape,
                    state=state,
                    recipes=recipes,
                    production=production,
                    placement="neighbors" if "multipart" in state else shape,
                    textures=textures,
                    categories=categories(name, tags[name]),
                    tags=tags[name],
                    **classify(image),
                )
                samples[name] = image
            except (
                KeyError,
                ValueError,
                TypeError,
                FileNotFoundError,
                ZeroDivisionError,
            ) as error:
                r.errors[name] = str(error)
    families = families_for(blocks)
    categories_map = select(blocks, families)
    roles = {
        key: categories_map[key]
        for key in ("brick", "base", "trim", "roof", "iron", "wood", "glass", "grille")
        if categories_map[key]
    }
    optional = optional_walls(blocks, families)
    if "brick" in roles:
        roles["brick"] = [*roles["brick"], *optional]
    families = {
        name: families[name]
        for name in sorted(families)
        if any(name in names for names in roles.values())
        or (
            blocks[name]["categories"]
            and blocks[name]["production"]["tier"] == "detail"
        )
    }
    required = {"brick", "base", "trim", "roof", "iron", "wood", "glass", "grille"}
    if missing := required - roles.keys():
        raise ValueError(
            f"Missing construction materials: {sorted(missing)}. Check JARs and recipes. Diagnostics: {list(r.errors.items())[:5]}"
        )
    output.mkdir(exist_ok=True)
    sources = source_references()
    for root, matches in sources.items():
        if not matches:
            r.errors[root] = "source references unavailable"
    catalogue = {
        "roles": roles,
        "optional": optional,
        "supply": {name: entry.report() for name, entry in supply.items()},
        "families": families,
        "blocks": blocks,
        "tags": r.tags,
        "jars": [jar.name for jar in jars],
        "sources": sources,
        "unsupported": r.errors,
        "unresolved_recipes": unknown,
    }
    (output / "catalogue.json").write_text(
        json.dumps(catalogue, sort_keys=True), encoding="utf8"
    )
    for role, names in categories_map.items():
        if names:
            contact_sheet(
                {n: samples[n] for n in names}, blocks, output / f"{role}.png"
            )
    if samples:
        contact_sheet(samples, blocks, output / "samples.png")
    with ZipFile(output / "pack.zip", "w") as bundle:
        for path, data in sorted(r.pack.items()):
            bundle.writestr(ZipInfo(path), data, compress_type=ZIP_DEFLATED)
    print(
        len(blocks),
        "supported",
        len(r.errors),
        "diagnostics",
        {k: len(v) for k, v in roles.items()},
    )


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


def main() -> None:
    profile = Path(os.getenv("PROFILE", "resources/minefactory")).resolve()
    default_jar = profile.parents[1] / "Install/versions/1.21.1/1.21.1.jar"
    vanilla = Path(os.getenv("VANILLA", default_jar))
    jars = [vanilla, *sorted((profile / "mods").glob("*.jar"))]
    build_catalogue(jars, Path("public"))


if __name__ == "__main__":
    main()
