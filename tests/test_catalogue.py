import json
import unittest
from io import BytesIO
from zipfile import ZipFile

import cv2
import numpy as np

from appearance import classify
from assets import Resources
from catalogue import families_for, geometry, select
from production import analyze


class CatalogueTests(unittest.TestCase):
    def test_inheritance_and_multipart(self):
        with ZipFile(BytesIO(), "w") as jar:

            def model(name, body):
                jar.writestr(f"assets/test/models/{name}.json", json.dumps(body))

            model(
                "parent",
                {
                    "textures": {"side": "#paint", "paint": "test:missing"},
                    "elements": [
                        {
                            "from": [0] * 3,
                            "to": [16] * 3,
                            "faces": {"north": {"texture": "#side"}},
                        }
                    ],
                },
            )
            for name, color in [("red", [0, 0, 255, 255]), ("blue", [255, 0, 0, 128])]:
                model(
                    name,
                    {"parent": "test:parent", "textures": {"paint": "test:" + name}},
                )
                jar.writestr(
                    f"assets/test/textures/{name}.png",
                    cv2.imencode(".png", np.array([[color]], dtype=np.uint8))[
                        1
                    ].tobytes(),
                )
            r = Resources()
            r.index(jar)
            state = {
                "multipart": [
                    {"apply": {"model": "test:" + n}} for n in ("red", "blue")
                ]
            }
            image, textures, cube = r.surfaces(state)
            self.assertFalse(cube)
            self.assertEqual(textures, ["test:blue", "test:red"])
            self.assertAlmostEqual(classify(image)["opacity"], 0.75, places=2)
            state["multipart"].reverse()
            np.testing.assert_array_equal(image, r.surfaces(state)[0])
            model("cycle", {"parent": "test:cycle"})
            r.index(jar)
            with self.assertRaises(ValueError):
                r.model("test:cycle")

    def test_production(self):
        recipes = {
            x: {
                "type": "minecraft:stonecutting",
                "ingredient": {"item": y},
                "result": {"id": x},
            }
            for x, y in [("a", "b"), ("b", "a"), ("c", "minecraft:netherite_ingot")]
        }
        recipes["d"] = {
            "type": "create:cutting",
            "ingredients": [{"tag": "t"}],
            "results": [{"id": "d", "count": 2}, {"id": "bonus", "chance": 0.4}],
        }
        recipes["e"] = {
            "type": "minecraft:crafting_shaped",
            "pattern": ["xx", " x"],
            "key": {"x": {"item": "d"}},
            "result": {"id": "e"},
        }
        supply, _, _ = analyze(recipes, {"t": ["#t", "a", "minecraft:stone"]})
        self.assertFalse(set(supply) & {"a", "b", "bonus"})
        self.assertEqual(supply["c"].tier, "expensive")
        self.assertEqual(supply["e"].units, 1.5)

    def test_create_legacy_processing_outputs(self):
        recipes = {
            name: {
                "type": "create:compacting",
                "ingredients": [{"item": "minecraft:stone"}],
                "results": [result],
            }
            for name, result in {
                "valid": {"item": {"id": "test:compact"}, "count": 2},
                "chance": {"item": {"id": "test:bonus"}, "chance": 0.5},
                "components": {"item": {"id": "test:custom", "components": {}}},
                "malformed": {"id": {"id": "test:invalid"}},
            }.items()
        }
        supply, routes, unknown = analyze(recipes, {})
        self.assertEqual(set(routes), {"test:compact"})
        self.assertEqual(supply["test:compact"].units, 0.5)
        self.assertEqual(unknown, ["chance", "components", "malformed"])

    def test_state_and_family(self):
        self.assertEqual(
            geometry(
                "x",
                {"variants": {"type=" + s: {} for s in ("top", "bottom", "double")}},
                False,
            ),
            "slab",
        )
        with self.assertRaises(ValueError):
            geometry("x", {"variants": {"axis=x": {}}}, True)
        blocks = {
            n: {
                "textures": ["stone"],
                "production": {"tier": "bulk", "chain": [n]},
                "shape": s,
                "categories": ["trim"],
                "opacity": 1,
                "oklab": [0.5, 0, 0],
            }
            for n, s in [("plain", "full"), ("ledge", "slab"), ("steps", "stairs")]
        }
        self.assertEqual(families_for(blocks)["plain"]["stairs"], "steps")
        blocks["steps"]["production"]["tier"] = "expensive"
        self.assertNotIn("trim", select(blocks, families_for(blocks)))

    def test_oxidation_requires_both_states_and_a_grounded_recipe(self):
        base = "minecraft:copper_block"
        weathered = "minecraft:oxidized_copper"
        recipes = {
            "storage": {
                "type": "minecraft:crafting_shaped",
                "pattern": ["xxx"] * 3,
                "key": {"x": {"item": "minecraft:raw_copper"}},
                "result": {"id": base},
            },
            "cut": {
                "type": "minecraft:stonecutting",
                "ingredient": {"item": weathered},
                "result": {"id": "cut", "count": 4},
            },
        }
        supply, _, _ = analyze(recipes, {}, {base})
        self.assertNotIn("cut", supply)
        supply, _, _ = analyze(recipes, {}, {base, weathered})
        self.assertEqual(supply["cut"].units, 2.25)
        self.assertEqual(supply[weathered].process, "minecraft:oxidation")
        self.assertEqual(supply["cut"].ingredients, (weathered,))
        recipes["storage"]["neoforge:conditions"] = [{"type": "neoforge:mod_loaded"}]
        supply, _, unknown = analyze(recipes, {}, {base, weathered})
        self.assertNotIn("cut", supply)
        self.assertIn("storage", unknown)

    def test_unverified_mod_masonry_requires_opt_in(self):
        from catalogue import categories, optional_walls

        names = [
            "create:small_calcite_bricks",
            "createdeco:blue_bricks",
            "decor:cut_slag_concrete",
            "decor:diamond_bricks",
            "minecraft:blue_concrete_powder",
            "test:transparent_bricks",
        ]
        blocks = {
            name: {
                "categories": categories(name, []),
                "opacity": 0.5 if "transparent" in name else 1,
                "production": {"tier": "unknown"},
            }
            for name in names
        }
        self.assertEqual(
            optional_walls(blocks, dict.fromkeys(names)), sorted(names[:3])
        )
        self.assertIn("brick", categories("test:umber", ["c:storage_blocks/bricks"]))
