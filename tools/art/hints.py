"""Surface-hint variants of the realistic ground tiles (rusty, dark, green, pale = iron, coal, copper, limestone/quartz):
the plain recipe in `real` with a stain from `stains` laid over it, so a hint is the same ground, just marked. `seed`
paints another look of the same ground and stain (the six looks, `registry.py`)."""
import real
import stains
from lib import rgba


def _stained(tile, kind, grass=False, seed=0):
    return rgba(stains.apply(tile[..., :3], kind, grass, seed))


def soil(kind, seed=0):
    return _stained(real.dirt(seed), kind, seed=seed)


def grass_top(kind, seed=0):
    return _stained(real.grass_top(seed), kind, grass=True, seed=seed)


def grass_side(kind, seed=0):
    return _stained(real.grass_side(seed), kind, grass=True, seed=seed)


def sand(kind, seed=0):
    return _stained(real.sand(seed), kind, seed=seed)
