"""Conditional supply estimates, assuming common harvested feedstocks are available."""

from collections import defaultdict
from dataclasses import dataclass
from fractions import Fraction

# Availability assumptions, never palette entries. No conversion to game currency.
COMMON = {
    "stone",
    "cobblestone",
    "cobbled_deepslate",
    "blackstone",
    "basalt",
    "clay_ball",
    "clay",
    "sand",
    "red_sand",
    "gravel",
    "andesite",
    "diorite",
    "granite",
    "dirt",
    "netherrack",
    "raw_copper",
    "ink_sac",
    "bone",
    "dandelion",
    "poppy",
}
SCARCE = {"netherite", "diamond", "emerald", "elytra", "ancient_debris", "nether_star"}
PROCESSES = {
    "minecraft:" + s
    for s in [
        "stonecutting",
        "crafting_shaped",
        "crafting_shapeless",
        "smelting",
        "blasting",
        "smoking",
    ]
} | {
    "create:" + s
    for s in [
        "cutting",
        "crushing",
        "milling",
        "pressing",
        "compacting",
        "mixing",
        "splashing",
        "haunting",
    ]
}


@dataclass(frozen=True)
class Supply:
    tier: str
    units: Fraction
    path: tuple[str, ...]
    process: str = "harvest"
    batch: int = 1
    ingredients: tuple[str, ...] = ()

    def report(self):
        return {
            "tier": self.tier,
            "inputs": str(self.units),
            "chain": self.path,
            "process": self.process,
            "batch": self.batch,
            "ingredients": self.ingredients,
            "certainty": "conditional on harvest and enabled recipes",
        }


def members(tags, key, seen=frozenset()):
    if key in seen:
        return
    for value in tags.get(key, []):
        if isinstance(value, dict):
            value = value.get("id", "")
        if value.startswith("#"):
            yield from members(tags, value[1:], seen | {key})
        elif value:
            yield value


def choices(value, tags):
    if isinstance(value, list):
        for item in value:
            yield from choices(item, tags)
    elif isinstance(value, str):
        if value.startswith("#"):
            yield from members(tags, value[1:])
        else:
            yield value
    elif isinstance(value, dict):
        if set(value) == {"item"}:
            yield value["item"]
        if set(value) == {"tag"}:
            yield from members(tags, value["tag"])


@dataclass(frozen=True)
class Process:
    result: str
    count: int
    inputs: tuple[tuple[str, ...], ...]
    kind: str


def parse(recipe, tags):
    kind = recipe.get("type")
    if kind not in PROCESSES or any(k.endswith("conditions") for k in recipe):
        return
    raw = recipe.get("ingredients", [recipe.get("ingredient")])
    if "pattern" in recipe:
        raw = [recipe["key"][c] for row in recipe["pattern"] for c in row if c != " "]
    inputs = tuple(tuple(sorted(set(choices(item, tags)))) for item in raw)
    if not inputs or not all(inputs):
        return
    for output in recipe.get("results", [recipe.get("result")]):
        if isinstance(output, str):
            output = {"id": output}
        if (
            not isinstance(output, dict)
            or output.get("chance", 1) != 1
            or "components" in output
        ):
            continue
        name = output.get("id", output.get("item"))
        if "id" not in output and isinstance(name, dict):
            # Create's legacy format wraps a single-item stack; count stays outside.
            if "components" in name:
                continue
            name = name.get("id")
        count = output.get("count", recipe.get("count", 1))
        if isinstance(name, str) and name and isinstance(count, int) and count > 0:
            yield Process(name, count, inputs, kind)


def rank(supply):
    return (
        ["bulk", "detail", "expensive"].index(supply.tier),
        supply.units,
        len(supply.path),
        supply.path,
    )


def analyze(recipes: dict, tags: dict, states: set[str] | None = None):
    """Quantities per output without assigning prices to time, energy or tools."""
    routes = defaultdict(list)
    unknown = set()
    for key, recipe in sorted(recipes.items()):
        try:
            processes = list(parse(recipe, tags))
        except (KeyError, TypeError, ValueError):
            processes = []
        if not processes:
            unknown.add(key)
        for process in processes:
            routes[process.result].append(process)
    # Vanilla weathering is an in-world process, conditional on unwaxed
    # copper and time. Only link verified resources at both ends.
    if states and {"minecraft:copper_block", "minecraft:oxidized_copper"} <= states:
        routes["minecraft:oxidized_copper"].append(
            Process(
                "minecraft:oxidized_copper",
                1,
                (("minecraft:copper_block",),),
                "minecraft:oxidation",
            )
        )
    names = {
        name
        for options in routes.values()
        for p in options
        for group in p.inputs
        for name in group
    } | set(routes)
    supply = {}
    for name in names:
        short = name.split(":")[-1]
        if any(term in short for term in SCARCE):
            tier = "expensive"
        elif name in (
            "minecraft:iron_ingot",
            "minecraft:gold_ingot",
        ):
            tier = "detail"
        elif name.startswith("minecraft:") and (
            short in COMMON or short.endswith(("_log",))
        ):
            tier = "bulk"
        else:
            continue
        supply[name] = Supply(tier, Fraction(1), (name,))
    # Relax only grounded paths. A reversible conversion cannot fund itself.
    changed = True
    while changed:
        changed = False
        for name, options in routes.items():
            if any(term in name for term in SCARCE):
                continue
            for p in options:
                parents = [
                    min(
                        (
                            supply[x]
                            for x in group
                            if x in supply and name not in supply[x].path
                        ),
                        key=rank,
                        default=None,
                    )
                    for group in p.inputs
                ]
                if None in parents:
                    continue
                units = sum(parent.units for parent in parents) / p.count
                # Re-evaluate bulk quantities after stonecutting. A dense
                # storage block may yield many economical facing pieces.
                tier = max(parents, key=rank).tier
                if (
                    tier == "detail"
                    and units <= 3
                    and all(
                        not set(parent.path)
                        & {"minecraft:iron_ingot", "minecraft:gold_ingot"}
                        for parent in parents
                    )
                ):
                    tier = "bulk"
                if units > 8 and tier == "bulk":
                    tier = "detail"
                if units > 32:
                    tier = "expensive"
                path = tuple(
                    dict.fromkeys(
                        [name, *[x for parent in parents for x in parent.path]]
                    )
                )
                candidate = Supply(
                    tier,
                    units,
                    path,
                    p.kind,
                    p.count,
                    tuple(parent.path[0] for parent in parents),
                )
                if name not in supply or rank(candidate) < rank(supply[name]):
                    supply[name] = candidate
                    changed = True
    return supply, routes, sorted(unknown)
