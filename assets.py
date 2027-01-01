"""Build a small local resource pack and inspect the installed recipe graph."""

import json
from collections import defaultdict
from dataclasses import dataclass, field
from zipfile import ZipFile

import cv2
import numpy as np

from appearance import decode_texture


def location(name: str, folder: str, extension: str = ".json") -> str:
    namespace, resource = name.split(":") if ":" in name else ("minecraft", name)
    return f"assets/{namespace}/{folder}/{resource}{extension}"


FACE_AXIS = {"east": 0, "west": 0, "up": 1, "down": 1, "north": 2, "south": 2}


def resolve_texture(token: str, textures: dict[str, str]) -> str:
    seen = set()
    while token.startswith("#"):
        if token in seen:
            raise ValueError("texture cycle")
        seen.add(token)
        token = textures[token[1:]]
    return token


@dataclass
class Resources:
    assets: dict[str, ZipFile] = field(default_factory=dict)
    states: set[str] = field(default_factory=set)
    tags: dict = field(default_factory=dict)
    block_tags: dict = field(default_factory=dict)
    recipes: dict = field(default_factory=dict)
    pack: dict = field(default_factory=dict)
    errors: dict = field(default_factory=dict)

    def index(self, archive):
        for path in sorted(archive.namelist()):
            parts = path.split("/", 3)
            if len(parts) != 4:
                continue
            root, namespace, kind, tail = parts
            if root == "assets":
                self.assets[path] = archive
            if not tail.endswith(".json"):
                continue
            name = f"{namespace}:{tail[:-5]}"
            if root == "assets" and kind == "blockstates":
                self.states.add(name)
            if root != "data" or kind not in ("recipe", "tags"):
                continue
            try:
                data = json.loads(archive.read(path))
                if kind == "recipe":
                    self.recipes[name] = data
                elif tail.startswith(("item/", "block/")):
                    tags = self.tags if tail.startswith("item/") else self.block_tags
                    key = namespace + ":" + tail[:-5].split("/", 1)[1]
                    if data.get("replace"):
                        tags[key] = []
                    tags.setdefault(key, []).extend(data["values"])
            except (ValueError, KeyError, TypeError) as error:
                self.errors[path] = str(error)

    def collect(self, path):
        if path not in self.assets:
            raise FileNotFoundError(path)
        if path not in self.pack:
            self.pack[path] = self.assets[path].read(path)
        return self.pack[path]

    def model(
        self, name: str, seen: frozenset[str] = frozenset()
    ) -> tuple[dict[str, str], list[dict]]:
        if name in seen:
            raise ValueError("model inheritance cycle")
        data = json.loads(self.collect(location(name, "models")))
        textures, elements = (
            self.model(data["parent"], seen | {name}) if "parent" in data else ({}, [])
        )
        return textures | data.get("textures", {}), data.get("elements", elements)

    def surfaces(self, state: dict) -> tuple[np.ndarray, list[str], bool]:
        variants = list(state.get("variants", {}).values()) + [
            part["apply"] for part in state.get("multipart", [])
        ]
        areas = defaultdict(float)
        cube = True
        for variant in variants:
            parts = variant if isinstance(variant, list) else [variant]
            total = sum(part.get("weight", 1) for part in parts)
            for part in parts:
                textures, elements = self.model(part["model"])
                cube &= len(elements) == 1
                for element in elements:
                    size = np.subtract(element["to"], element["from"])
                    cube &= (
                        element["from"] == [0] * 3
                        and element["to"] == [16] * 3
                        and len(element["faces"]) == 6
                        and "rotation" not in element
                    )
                    for face, info in element["faces"].items():
                        token = resolve_texture(info["texture"], textures)
                        axis = FACE_AXIS[face]
                        area = float(np.prod(np.delete(size, axis)))
                        vertical_axis = 2 if part.get("x", 0) % 180 else 1
                        exposure = 0.25 if axis == vertical_axis else 1.0
                        areas[token] += area * exposure * part.get("weight", 1) / total
        if not areas or sum(areas.values()) <= 0:
            raise ValueError("no visible surfaces")
        tiles = []
        for name, area in sorted(areas.items()):
            image = decode_texture(self.collect(location(name, "textures", ".png")))
            width = max(1, round(64 * area / sum(areas.values())))
            tiles.append(
                cv2.resize(image, (width, 32), interpolation=cv2.INTER_NEAREST)
            )
        return np.hstack(tiles), sorted(areas), cube
