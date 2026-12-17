"""The six looks (`crates/engine/src/block/looks.rs`): five more paintings of each natural ground, rock and ore layer and
of plain concrete, so a big floor, wall or hillside of one block never shows one tile repeating; the terrain shader picks
one of the six for every block face and turns it. A look is its base's recipe with another seed (`make(k)`, k = 1..5).
The ores, limestone and quartz already have looks 1-3 as their alternates (`registry.alts`, the same `make`), so they add
looks 4 and 5 only.

New layers follow the cables from `FIRST` in `BASES` order, five a base less its alternates: the engine's
`looks::others` numbers them the same way, and its test reads `pack_looks.json` to check. They ship lossy (`build.py`).
Add a base: append it here and to `WITH_LOOKS` in the engine, at the end of both."""
import hints as hint_tiles
import industry
import ores
import real
import registry
import rocks
import stains

FIRST = 631  # the engine's tex::LOOKS_FIRST
LOOKS = 6


def _seed(k):
    return k * 101  # far apart: the recipes use seed + 1..60 for their own fields


_HINTS = [(first + i, f"{make.__name__}_{kind}", lambda k, m=make, kind=kind: m(kind, _seed(k)))
          for first, make in ((64, hint_tiles.soil), (91, hint_tiles.grass_top), (95, hint_tiles.grass_side),
                              (99, hint_tiles.sand))
          for i, kind in enumerate(stains.KINDS)]

# (base layer, name, make(k)), in the engine's `WITH_LOOKS` order.
BASES = [
    (0, "stone", lambda k: real.stone(_seed(k))),
    (1, "dirt", lambda k: real.dirt(_seed(k))),
    (2, "grass_top", lambda k: real.grass_top(_seed(k))),
    (3, "grass_side", lambda k: real.grass_side(_seed(k))),
    (4, "sand", lambda k: real.sand(_seed(k))),
    *_HINTS,
    (11, "bedrock", lambda k: rocks.bedrock(5 + _seed(k))),
    (12, "spent_rock", lambda k: rocks.spent_rock(9 + _seed(k))),
    (58, "granite", lambda k: rocks.granite(_seed(k))),
    (59, "sandstone", lambda k: rocks.sandstone(_seed(k))),
    (60, "basalt", lambda k: rocks.basalt(_seed(k))),
    # Looks 1-3 are the alternates' seeds; 20 and 25 grew a dark knot of cracks, which repeats, so 65 and 100.
    (61, "limestone", lambda k: rocks.limestone((0, 5, 10, 15, 65, 100)[k])),
    (8, "coal_ore", ores.coal),
    (9, "iron_ore", ores.iron),
    (10, "copper_ore", ores.copper),
    (62, "quartz_ore", rocks.quartz_ore),
    (186, "bauxite_ore", ores.bauxite),
    (202, "oil_sand", ores.oil_sand),
    (203, "uranium_ore", ores.uranium),
    (125, "concrete", lambda k: industry.formed_concrete(_seed(k))),
]


def _layers():
    by_layer = {e.layer: e for e in registry.LAYERS}
    names = {e.name for e in registry.LAYERS}
    out, table, layer = [], [], FIRST
    for base, name, make in BASES:
        entry = by_layer[base]
        assert entry.name == name, f"layer {base} is {entry.name}, not {name}"
        own = 3 if f"{name}_alt1" in names else 0
        for k in range(1 + own, LOOKS):
            out.append(registry.Entry(layer, f"{name}_look{k}", lambda k=k, m=make: m(k), tiles=entry.tiles, real=True))
            table.append([layer, base, k])
            layer += 1
    return out, table


# The new layers as registry entries, and the pack's table of them: [layer, base layer, look].
LAYERS, TABLE = _layers()
