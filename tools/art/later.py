"""Wave 3 of the industry faces: the power grid's colours, the compute campus (fibre node, datacenter, cooling tower, AI lab,
optimizer), lasers and data links, the swarm hub, the orbital launch set, and the locomotive's paint. Same kit as
`industry.py`; violet and aether are the far-tech accents, red marks the laser, gold the launch pad.
"""
import numpy as np

from kit import AETHER, BLUE, BRONZE, CONCRETE, DARK, EMBER, GOLD, GREEN, RED, STEEL, VIOLET, XS, YS, Face
from lib import N, hash2, paint, ramp, rgba, smooth
from machines import AMBER

PINK = ramp(["#2a0a1e", "#6b1650", "#b02a84", "#e860b4", "#ffa8d8", "#ffe4f2"])
GRID_RAMPS = (BLUE, EMBER, PINK, GREEN, GOLD, RED)
CABLE_SILVER = ramp(["#2b3036", "#5a626a", "#8d969e", "#bac2c8", "#e2e7ea", "#fafcfd"])


def _recess(f, box=(14, 14, 114, 114)):
    return f.rect(box, DARK, 0.28, -1.0, 5)


def grid_colour(i):
    """A plate in a grid's colour, lit from within so a line of them reads at night."""
    f = Face(251 + i, STEEL, 7)
    f.rect((12, 12, 116, 116), GRID_RAMPS[i], 0.6, 1.0, 8, 0.5, 0.6)
    f.disc((64, 64), 22, GRID_RAMPS[i], 0.85, -1.0, 8, 0.8)
    return f.rgba()


def cable(i, groove=4.0, lean=0.75):
    """A power line's skin, worn at world scale round a thin wire (`factory/lines.rs`): across is round the wire (the
    2.5 cm cable is ten texels round), down is along it. Two aluminium strands twist round each other with a groove
    every `groove` texels, and a thin thread in the grid's colour lies in every other groove. The lay leans `lean` texels
    down per texel across, which tiles (128 * lean is a whole number of groove pairs); 4x4 samples a texel keep the
    edges soft."""
    ys, xs = np.mgrid[0:N, 0:N].astype(float)
    thread = np.asarray(GRID_RAMPS[i][len(GRID_RAMPS[i]) * 3 // 4], float)
    acc = np.zeros((N, N, 3))
    for sy in range(4):
        for sx in range(4):
            q = ((ys + (sy + 0.5) / 4 + lean * (xs + (sx + 0.5) / 4)) / (2 * groove)) % 1.0
            p = (2 * q) % 1.0
            # Dark in the groove, round over the strand's crown, a sharp sheen just off its middle.
            v = 0.1 + 0.5 * np.sin(np.pi * p) ** 0.7 + 0.22 * np.exp(-(((p - 0.4) / 0.1) ** 2))
            laid = (np.minimum(p, 1 - p) < 0.15) & (q < 0.5)
            acc += np.where(laid[..., None], thread, smooth(CABLE_SILVER, v))
    grain = 1 + (hash2(xs, ys, 31 + i) - 0.5) * 0.06
    return rgba(np.clip(acc / 16 * grain[..., None], 0, 255).astype(np.uint8))


def node_side():
    f = Face(257, STEEL, 7)
    _recess(f)
    for i in range(4):
        f.bar((26, 30 + i * 22), (102, 30 + i * 22), 8, AETHER, 0.7, 0.9)
    f.bolts()
    return f.rgba()


def node_top():
    f = Face(258, STEEL, 7)
    _recess(f)
    f.port((64, 64), 40, AETHER, 0.95, STEEL)
    return f.rgba()


def fibre():
    """The light of a fibre line: pale cyan, banded, fully self-lit."""
    f = Face(259, STEEL, 1)
    f.rect((0, 0, N, N), AETHER, 0.6, 0.0, 2, 1.0, 0.3, outline=False)
    for y in range(8, N, 16):
        f.rect((0, y, N, y + 4), AETHER, 0.85, 0.0, 2, 1.0, 0.0, outline=False)
    return f.rgba()


def dc_side():
    f = Face(260, STEEL, 7)
    _recess(f)
    rng = np.random.default_rng(260)
    for r in range(5):
        for c in range(5):
            on = rng.random() > 0.35
            f.rect((24 + c * 17, 24 + r * 17, 34 + c * 17, 30 + r * 17), GREEN if on else STEEL, 0.7 if on else 0.2, 1.0, 2, 0.9 if on else None)
    f.bolts()
    return f.rgba()


def dc_top():
    f = Face(261, STEEL, 7)
    _recess(f)
    f.rect((22, 22, 106, 106), STEEL, 0.35, -1.0, 4)
    for i in range(6):
        f.bar((26, 28 + i * 13), (102, 28 + i * 13), 5, DARK, 0.3)
        f.bar((26 + i * 15, 26), (26 + i * 15, 102), 3, STEEL, 0.6)
    return f.rgba()


def tower_side():
    """Slip-formed reinforced-concrete hyperbolic cooling-tower shell (wraps seamlessly around round frustums):
    pale weathered concrete pour courses, vertical rain/condensation staining streaks, faint formwork joints,
    and an industrial red-and-white aviation warning band near the top lip."""
    from lib import coords, fbm
    X, Y = coords()
    f = Face(262, CONCRETE, 1)
    mottle = (fbm(X, Y, 7, 3, 262) - 0.5) * 0.14
    damp = (fbm(X * 5.0, Y * 0.4, 12, 2, 263) - 0.5) * 0.14
    # Slightly darker humid condensation patina toward bottom of each lift.
    v = np.clip(0.64 + mottle + damp - 0.06 * (YS / N), 0.18, 0.92)
    f.img = paint(CONCRETE, v, 0.24)
    # Subtle horizontal slip-form concrete pour lift seams every 32 px.
    for y in (32, 64, 96):
        f.rect((-8, y, 136, y + 2), DARK, 0.34, -1.0, 1, outline=False)
        f.rect((-8, y + 2, 136, y + 4), CONCRETE, 0.78, 1.0, 1, outline=False)
    # Crisp industrial red-and-white warning stripe near the upper crown lip (y = 8..20).
    band = (YS >= 8) & (YS < 20)
    red_seg = band & (((XS // 32) % 2) == 0)
    wht_seg = band & ~red_seg
    f.img[red_seg] = paint(RED, np.clip(0.52 + mottle, 0.15, 0.86), 0.22)[red_seg]
    f.img[wht_seg] = paint(CONCRETE, np.clip(0.84 + mottle * 0.5, 0.40, 0.96), 0.20)[wht_seg]
    return f.rgba()


def tower_top():
    """Cooling tower open throat & mist-eliminator fan deck: weathered concrete rim framing a deep humid throat
    with mist-eliminator slats, heavy 6-blade steel draft fan, and cool condensed water sheen."""
    f = Face(263, CONCRETE, 7)
    f.rect((8, 8, 120, 120), CONCRETE, 0.54, 1.0, 5)
    f.disc((64, 64), 52, CONCRETE, 0.48, -1.0, 6)
    f.disc((64, 64), 46, DARK, 0.18, -1.0, 5)
    f.fan((64, 64), 44, 6, STEEL, BLUE, 0.18)
    f.disc((64, 64), 10, BRONZE, 0.54, 1.0, 3)
    return f.rgba()


def ai_side():
    f = Face(264, STEEL, 7)
    _recess(f)
    pts = [(34, 38), (34, 64), (34, 90), (64, 30), (64, 56), (64, 82), (64, 106 - 6), (94, 44), (94, 74)]
    for a in pts[:3]:
        for b in pts[3:7]:
            f.bar(a, b, 2, AETHER, 0.6, 0.6)
    for a in pts[3:7]:
        for b in pts[7:]:
            f.bar(a, b, 2, AETHER, 0.6, 0.6)
    for p in pts:
        f.disc(p, 6, AETHER, 0.8, 1.0, 3, 1.0)
    return f.rgba()


def ai_top():
    f = Face(265, STEEL, 7)
    _recess(f)
    f.disc((64, 64), 42, AETHER, 0.4, 1.0, 5, 0.6)
    f.disc((64, 64), 32, DARK, 0.2, -1.0, 4)
    f.disc((64, 64), 14, AETHER, 0.85, 1.0, 6, 1.0)
    return f.rgba()


def opt_side():
    f = Face(266, STEEL, 7)
    _recess(f)
    for i in range(3):
        f.stripe((20, 24 + i * 30, 108, 40 + i * 30), AMBER, 0.6)
    f.bolts()
    return f.rgba()


def opt_top():
    f = Face(267, STEEL, 7)
    _recess(f)
    f.disc((64, 64), 40, GOLD, 0.5, 1.0, 5, 0.3)
    f.disc((64, 64), 24, DARK, 0.2, -1.0, 4)
    f.disc((64, 64), 12, AMBER, 0.85, 1.0, 5, 1.0)
    return f.rgba()


def laser_side(receiver):
    f = Face(268 + 2 * int(receiver), STEEL, 7)
    _recess(f)
    if receiver:
        f.rect((26, 26, 102, 102), BLUE, 0.35, -1.0, 4, 0.3)
        for i in range(4):
            f.bar((26 + i * 25, 26), (26 + i * 25, 102), 3, AETHER, 0.7, 0.6)
            f.bar((26, 26 + i * 25), (102, 26 + i * 25), 3, AETHER, 0.7, 0.6)
    else:
        f.bar((14, 64), (114, 64), 22, RED, 0.5, 0.9)
        f.bar((14, 64), (114, 64), 6, RED, 0.95, 1.0)
    f.bolts()
    return f.rgba()


def laser_top(receiver):
    f = Face(269 + 2 * int(receiver), STEEL, 7)
    _recess(f)
    f.port((64, 64), 42, BLUE if receiver else RED, 0.95, STEEL)
    f.disc((64, 64), 12, STEEL, 0.9, 1.0, 4, 1.0)
    return f.rgba()


def beam():
    f = Face(272, STEEL, 1)
    f.rect((0, 0, N, N), RED, 0.6, 0.0, 2, 1.0, 0.3, outline=False)
    f.rect((40, 0, 88, N), RED, 0.8, 0.0, 2, 1.0, 0.1, outline=False)
    return f.rgba()


def mirror():
    f = Face(276, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.75, -1.0, 4, None, 0.5)
    for k in (-30, 20, 70):
        f.bar((10, 40 + k), (118, k - 20), 14, STEEL, 0.95)
    return f.rgba()


def data_side():
    f = Face(277, STEEL, 7)
    _recess(f)
    f.rect((24, 24, 104, 104), STEEL, 0.4, -1.0, 4)
    for i in range(4):
        f.rect((32, 32 + i * 18, 96, 42 + i * 18), AETHER if i % 2 == 0 else GREEN, 0.7, 1.0, 2, 0.85)
    return f.rgba()


def data_top():
    f = Face(278, STEEL, 7)
    _recess(f)
    f.disc((64, 64), 40, STEEL, 0.5, 1.0, 5)
    f.disc((64, 64), 28, BLUE, 0.5, -1.0, 6, 0.7)
    f.disc((64, 64), 10, AETHER, 0.9, 1.0, 4, 1.0)
    return f.rgba()


def hub_side():
    f = Face(279, STEEL, 7)
    _recess(f)
    for i in range(3):
        f.bar((18, 34 + i * 30), (110, 34 + i * 30), 6, AETHER, 0.6, 0.9)
        for x in (30, 64, 98):
            f.disc((x, 34 + i * 30), 7, DARK, 0.2, -1.0, 3)
    return f.rgba()


def hub_top():
    f = Face(280, STEEL, 7)
    _recess(f)
    f.port((64, 64), 42, AETHER, 1.0, STEEL)
    f.disc((64, 64), 12, STEEL, 0.9, 1.0, 4, 1.0)
    return f.rgba()


def launch_side():
    f = Face(286, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.45, 1.0, 4)
    f.hazard((10, 96, 118, 114), GOLD, DARK, 18, 0.6)
    f.bar((20, 20), (108, 90), 4, STEEL, 0.6)
    f.bar((108, 20), (20, 90), 4, STEEL, 0.6)
    return f.rgba()


def launch_top():
    f = Face(287, STEEL, 7)
    _recess(f)
    f.port((64, 64), 44, EMBER, 0.9, GOLD)
    f.disc((64, 64), 16, DARK, 0.2, -1.0, 4)
    return f.rgba()


def light_frame():
    f = Face(288, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.65, 1.0, 5)
    f.bar((16, 16), (112, 112), 6, STEEL, 0.5)
    f.bar((112, 16), (16, 112), 6, STEEL, 0.5)
    return f.rgba()


def rocket_hull():
    f = Face(293, STEEL, 1)
    # Flat paint: the round body the game draws it on shades itself (the box shader, `factory::push_round`).
    f.fill(np.ones((N, N), bool), STEEL, 0.75)
    f.rect((0, 20, N, 40), RED, 0.55, 1.0, 3, outline=False)
    f.rect((0, 88, N, 108), RED, 0.55, 1.0, 3, outline=False)
    return f.rgba()


def rectenna_top():
    f = Face(297, STEEL, 7)
    _recess(f)
    for i in range(7):
        f.bar((20 + i * 15, 18), (20 + i * 15, 110), 3, AMBER, 0.6, 0.5)
        f.bar((18, 20 + i * 15), (110, 20 + i * 15), 3, AMBER, 0.6, 0.5)
    return f.rgba()


def rectenna_side():
    f = Face(298, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.4, 1.0, 4)
    f.hazard((10, 94, 118, 112), AMBER, DARK, 18, 0.6)
    f.slots((22, 24, 106, 80), 4, False, DARK)
    return f.rgba()


def ground_top():
    f = Face(300, STEEL, 7)
    _recess(f)
    for r in (46, 34, 22, 10):
        f.disc((64, 64), r, STEEL, 0.45 + (r % 20) * 0.01, 1.0 if r % 24 else -1.0, 4)
    return f.rgba()


def ground_side():
    f = Face(301, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.4, 1.0, 4)
    f.hazard((10, 94, 118, 112), BLUE, DARK, 18, 0.6)
    f.slots((22, 24, 106, 80), 3, False, DARK)
    return f.rgba()


def pod_side():
    f = Face(303, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.45, 1.0, 4)
    f.hazard((10, 94, 118, 112), AETHER, DARK, 18, 0.6)
    f.slots((22, 24, 106, 80), 3, False, DARK)
    return f.rgba()


def pod_launch_top():
    f = Face(304, STEEL, 7)
    _recess(f)
    f.port((64, 64), 42, AETHER, 0.9, STEEL)
    f.disc((64, 64), 14, DARK, 0.2, -1.0, 4)
    return f.rgba()


def pod_pad_top():
    f = Face(305, STEEL, 7)
    _recess(f)
    for r in (46, 32, 18):
        f.disc((64, 64), r, AETHER if r == 32 else STEEL, 0.5, 1.0 if r != 32 else -1.0, 4, 0.6 if r == 32 else None)
    f.disc((64, 64), 8, STEEL, 0.9, 1.0, 3, 1.0)
    return f.rgba()


def loco_body():
    f = Face(283, STEEL, 1)
    # Flat paint: the round body the game draws it on shades itself (the box shader, `factory::push_round`).
    # Deep blue over an amber band and a pale pinstripe, dark seams top and bottom (`textures/transport.rs` in small).
    f.fill(np.ones((N, N), bool), BLUE, 0.38, grain=0.05)
    f.rect((0, 80, N, 96), GOLD, 0.6, 1.0, 3, outline=False)
    f.rect((0, 96, N, 104), STEEL, 0.9, 0.5, 2, outline=False)
    f.fill((YS < 6) | (YS >= N - 6), DARK, 0.4)
    return f.rgba()


def soot():
    f = Face(284, STEEL, 1)
    f.rect((0, 0, N, N), DARK, 0.75, 0.0, 2, None, 0.8, outline=False)
    return f.rgba()
