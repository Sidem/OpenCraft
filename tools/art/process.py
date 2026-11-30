"""Wave 2b of the industry faces: the process plants (electrolytic cell, pumpjack, refinery, cracker, chemical plant, diesel
generator, electrolyser, washer, hoist and winch, centrifuge, reactor, recycler, chip fab). Same kit and colour roles as
`industry.py`; the logistics and power blocks are in `heavy.py`.
"""
import numpy as np

from kit import (AETHER, BLUE, BRONZE, CONCRETE, COPPER, DARK, EMBER, FIREBRICK, GOLD, GREEN, MOSS, RED, STEEL, VERDIGRIS,
                 VIOLET, XS, YS, Face)
from lib import N, coords, fbm, paint, ramp, rgba
from machines import AMBER, arch_mask


def _recess(f, box=(14, 14, 114, 114)):
    return f.rect(box, DARK, 0.28, -1.0, 5)


def cell_side():
    """A reduction pot's steel shell: a high-current hazard flange along the top, heavy riveted plate, and along the foot
    the copper ends of the cathode collector bars, each with its flexible lead. Drawn on a long low box, so it is a row
    of even repeats."""
    f = Face(191, STEEL, 7)
    f.rect((-8, 0, 136, 128), STEEL, 0.36, 1.0, 3, grain=0.25)
    f.hazard((-8, 6, 136, 24), AMBER, DARK, 18, 0.6)
    f.rect((-8, 24, 136, 32), STEEL, 0.55, 1.0, 2)
    f.bolts(tuple((x, 46) for x in range(8, 128, 16)), 2, STEEL)
    for k in range(4):
        x = 8 + k * 32
        f.rect((x, 64, x + 16, 88), COPPER, 0.55, 1.0, 3)
        f.bar((x + 8, 88), (x + 8, 120), 6, COPPER, 0.42)
    return f.rgba()


def cell_top():
    """The pot's hood covers (the sloped hoods, and the icon's top): eight lift-off panels with a grab handle each.
    A hood squeezes it about four to one along its length, so each panel ends near square."""
    f = Face(192, STEEL, 7)
    for k in range(8):
        x = k * 16
        f.rect((x, 2, x + 16, 126), STEEL, 0.46 + 0.06 * (k % 2), 1.0, 2)
        f.rect((x + 6, 40, x + 10, 88), DARK, 0.3, -1.0, 1)
        f.rect((x + 4, 56, x + 12, 72), BRONZE, 0.55, 1.0, 1)
    return f.rgba()


JACK_GREEN = ramp(["#0e1c10", "#1e3a22", "#335c36", "#4e7c4a", "#74a06c", "#a8c8a0"])
JACK_YELLOW = ramp(["#2a1e04", "#6a4c0a", "#b08414", "#dcb42e", "#f0d468", "#fff0b8"])


def pumpjack_side():
    """The pumpjack's oilfield green: flat paint, since the placed jack wears it on beams and legs of every size."""
    f = Face(206, STEEL, 7)
    f.fill(np.ones((N, N), bool), JACK_GREEN, 0.55)
    return f.rgba()


def pumpjack_top():
    """The pumpjack's safety yellow (its belt guard), flat paint like its green."""
    f = Face(207, STEEL, 7)
    f.fill(np.ones((N, N), bool), JACK_YELLOW, 0.55)
    return f.rgba()


def refinery_side():
    f = Face(212, STEEL, 7)
    # Flat paint: the round body the game draws it on shades itself (the box shader, `factory::push_round`).
    f.fill(np.ones((N, N), bool), STEEL, 0.5)
    for y in (24, 64, 104):
        f.rect((0, y, N, y + 8), BRONZE, 0.5, 1.0, 3, outline=False)
    f.rect((44, 36, 84, 56), DARK, 0.25, -1.0, 4)
    f.slots((48, 40, 80, 52), 2, False, EMBER, 0.6)
    f.gauge((64, 82), 12, 0.4)
    return f.rgba()


def refinery_top():
    f = Face(213, STEEL, 7)
    _recess(f)
    f.disc((64, 64), 42, STEEL, 0.45, 1.0, 6)
    f.port((64, 64), 26, EMBER, 0.7, BRONZE)
    f.bolts()
    return f.rgba()


def cracker_side():
    f = Face(214, COPPER, 7)
    # Flat paint: the round body the game draws it on shades itself (the box shader, `factory::push_round`).
    f.fill(np.ones((N, N), bool), COPPER, 0.5)
    for y in (22, 62, 102):
        f.rect((0, y, N, y + 8), STEEL, 0.45, 1.0, 3, outline=False)
    f.window((44, 34, 84, 54), EMBER, 0.85)
    f.gauge((64, 82), 12, 0.7)
    return f.rgba()


def cracker_top():
    f = Face(215, STEEL, 7)
    _recess(f)
    f.disc((64, 64), 42, COPPER, 0.5, 1.0, 6)
    f.fan((64, 64), 30, 8, STEEL, DARK, 0.2)
    return f.rgba()


def chem_side():
    f = Face(219, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.4, 1.0, 4)
    f.window((20, 20, 70, 60), GREEN, 0.8)
    f.disc((94, 40), 16, BRONZE, 0.5, 1.0, 4)
    f.disc((94, 40), 9, GREEN, 0.6, -1.0, 4, 0.7)
    f.slots((20, 74, 108, 108), 4, False, DARK)
    return f.rgba()


def chem_top():
    f = Face(220, STEEL, 7)
    _recess(f)
    for cx, cy in ((44, 44), (84, 44), (44, 84), (84, 84)):
        f.port((cx, cy), 18, GREEN, 0.6, STEEL)
    return f.rgba()


def diesel_side():
    """Industrial heavy-duty diesel genset canopy side: dark steel perimeter frame, upper angled radiator intake
    louvers, weathered ochre-bronze acoustic engine access doors with latches, oil-pressure gauge, and hazard skirt."""
    f = Face(223, STEEL, 7)
    f.rect((8, 8, 120, 120), STEEL, 0.34, 1.0, 4)
    # Upper radiator air-intake louver bank.
    f.rect((14, 14, 114, 48), DARK, 0.20, -1.0, 3)
    f.slots((18, 18, 110, 44), 5, False, STEEL, base=0.42)
    # Double acoustic engine-bay access doors in industrial burnt-orange/ochre-bronze with recessed handles.
    f.rect((14, 54, 72, 100), BRONZE, 0.46, 1.0, 4, grain=0.22)
    f.rect((20, 60, 66, 94), BRONZE, 0.40, -1.0, 3, grain=0.18)
    f.rect((62, 70, 67, 84), DARK, 0.25, 1.0, 1)  # door latch
    # Right-side telemetry & oil-pressure instrument bay.
    f.rect((76, 54, 114, 100), STEEL, 0.32, -1.0, 3)
    f.gauge((95, 70), 13, needle=0.66, glow=0.45)
    f.rect((82, 88, 108, 95), DARK, 0.22, -1.0, 2)
    f.rect((84, 90, 96, 93), GREEN, 0.70, 1.0, 1, glow=0.65)
    # Bottom fuel-spill safety hazard band & rivets.
    f.hazard((10, 104, 118, 118), GOLD, DARK, 18, 0.60)
    f.bolts(((14, 14), (114, 14), (14, 52), (114, 52)), 2, BRONZE)
    return f.rgba()


def diesel_top():
    """Diesel genset canopy roof deck: twin recessed radiator exhaust fans flanking a heavy clamped cast-iron exhaust
    silencer muffler pipe, with bolted maintenance hatches and lifting rings."""
    f = Face(224, STEEL, 7)
    f.rect((8, 8, 120, 120), STEEL, 0.36, 1.0, 4)
    f.rect((14, 14, 114, 114), STEEL, 0.30, -1.0, 4)
    # Central insulated cast-iron exhaust silencer muffler pipe with bronze clamping bands.
    f.pipe((16, 52, 112, 76), False, STEEL, 0.46, rings=3)
    f.fan((38, 32), 16, 6, STEEL, DARK)
    f.fan((90, 32), 16, 6, STEEL, DARK)
    f.fan((38, 96), 16, 6, STEEL, DARK)
    f.fan((90, 96), 16, 6, STEEL, DARK)
    f.bolts(((18, 18), (110, 18), (18, 110), (110, 110)), 3, BRONZE)
    return f.rgba()


def electrolyser_side():
    f = Face(225, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.4, 1.0, 4)
    f.window((20, 22, 108, 70), BLUE, 0.7)
    for x in (34, 54, 74, 94):
        f.bar((x, 70), (x, 30), 5, AETHER, 0.65, 0.8)
    f.rect((20, 82, 108, 108), DARK, 0.25, -1.0, 4)
    f.lines((26, 88, 102, 104), 2, AETHER, 0.8)
    return f.rgba()


def electrolyser_top():
    f = Face(226, STEEL, 7)
    _recess(f)
    f.port((46, 64), 24, BLUE, 0.7, STEEL)
    f.port((90, 64), 24, RED, 0.5, STEEL)
    return f.rgba()


def washer_side():
    """Compact hydro-scrubber tank side: riveted marine-teal steel hull, circular brass-bezelled porthole sight glass
    showing churning blue wash-water, side pressure gauge, and bolted lower sump flange."""
    f = Face(231, STEEL, 7)
    f.rect((8, 8, 120, 120), AETHER, 0.30, 1.0, 4, grain=0.22)
    f.rect((8, 8, 120, 22), STEEL, 0.44, 1.0, 3)
    f.rect((8, 104, 120, 120), STEEL, 0.40, 1.0, 3)
    # Recessed circular brass porthole sight-glass with sparkling agitated wash water inside.
    f.disc((48, 62), 30, BRONZE, 0.50, 1.0, 5)
    f.disc((48, 62), 23, DARK, 0.24, -1.0, 4)
    d = np.hypot(XS - 47.5, YS - 61.5)
    water_m = (d < 22) & (YS >= 56 + 3 * np.sin(XS * 0.22))
    f.fill(water_m, BLUE, 0.58, glow=0.35, grain=0.28)
    foam = (d < 21) & (np.abs(YS - (56 + 3 * np.sin(XS * 0.22))) < 2.2)
    f.fill(foam, AETHER, 0.85, glow=0.45, grain=0.1)
    # Right-side brass pressure gauge and discharge manifold bolts.
    f.gauge((98, 48), 16, needle=0.64, glow=0.45)
    f.slots((84, 72, 112, 96), 4, False, DARK)
    f.bolts(((18, 15), (64, 15), (110, 15), (18, 112), (64, 112), (110, 112)), 2, BRONZE)
    return f.rgba()


def washer_top():
    """Perforated stainless-steel rotary trommel scrubber drum & screen deck: brushed steel drum skin with staggered
    dewatering screen perforations over churning blue water, bound by riveted bronze stiffening hoops."""
    X, Y = coords()
    f = Face(232, STEEL, 1)
    grain = (fbm(X * 0.8, Y * 4.0, 10, 2, 232) - 0.5) * 0.14
    f.img = paint(STEEL, np.clip(0.58 + grain, 0.14, 0.92), 0.22)
    # Staggered perforated trommel screen holes (wrapping cleanly around a round_x drum).
    row = (YS // 16) % 2
    gx = (XS + row * 8) % 16 - 8
    gy = (YS % 16) - 8
    hole = (np.hypot(gx, gy) < 4.2) & (YS >= 16) & (YS < N - 16)
    rim = (np.hypot(gx, gy) >= 4.2) & (np.hypot(gx, gy) < 5.5) & (YS >= 16) & (YS < N - 16)
    f.fill(hole, BLUE, 0.42, glow=0.25, grain=0.25)
    f.img[rim] = DARK[1]
    # Heavy bronze structural end hoops & central stiffening ring with bolts.
    for y0, y1 in ((0, 14), (58, 70), (N - 14, N)):
        f.rect((0, y0, N, y1), BRONZE, 0.50, 1.0, 3, outline=False)
        cy = (y0 + y1) // 2
        f.bolts(tuple((x, cy) for x in range(16, N, 32)), 2, STEEL)
    return f.rgba()


def hoist_frame():
    """A lattice shaft: steel posts and cross braces, open between them (a cutout)."""
    from draw import Pen, curve
    pen = Pen()
    for x in (0.08, 0.92):
        pen.stroke(curve((x, 0.0), (x, 1.0), 0.0), 0.06, STEEL, 0.5)
    for y in (0.06, 0.5, 0.94):
        pen.stroke(curve((0.08, y), (0.92, y), 0.0), 0.04, BRONZE, 0.55)
    pen.stroke(curve((0.1, 0.08), (0.9, 0.5), 0.0), 0.03, STEEL, 0.55)
    pen.stroke(curve((0.9, 0.5), (0.1, 0.92), 0.0), 0.03, STEEL, 0.55)
    return pen.rgba()


def hoist_top():
    from draw import Pen, curve
    pen = Pen()
    for x in (0.1, 0.9):
        pen.stroke(curve((x, 0.0), (x, 1.0), 0.0), 0.07, STEEL, 0.5)
    for y in (0.1, 0.9):
        pen.stroke(curve((0.0, y), (1.0, y), 0.0), 0.07, STEEL, 0.5)
    pen.ellipse((0.5, 0.5), 0.2, 0.2, 0.0, BRONZE, 0.55)
    return pen.rgba()


def winch_side():
    """Hoist winch cheek plate: riveted dark-steel A-frame housing, top safety hazard band, bolted bronze pillow-block
    axle bearing centered on the drum axis, and lower mounting flange bolts."""
    f = Face(235, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.36, 1.0, 4)
    f.hazard((10, 12, 118, 28), GOLD, DARK, 18, 0.62)
    # Recessed structural stiffening pocket and diagonal gussets.
    f.rect((18, 34, 110, 104), STEEL, 0.28, -1.0, 4)
    f.bar((22, 102), (64, 66), 6, STEEL, 0.44)
    f.bar((106, 102), (64, 66), 6, STEEL, 0.44)
    # Bolted bronze pillow-block axle bearing right at center.
    f.disc((64, 66), 28, BRONZE, 0.48, 1.0, 5)
    f.disc((64, 66), 19, STEEL, 0.34, -1.0, 4)
    f.disc((64, 66), 11, BRONZE, 0.62, 1.0, 3)
    f.disc((64, 66), 4, DARK, 0.25, -1.0, 2)
    for k in range(6):
        a = k * np.pi / 3.0
        f.bolts(((int(64 + np.cos(a) * 23), int(66 + np.sin(a) * 23)),), 2, STEEL)
    # Lower mounting flange bar and corner rivets.
    f.rect((10, 106, 118, 118), STEEL, 0.48, 1.0, 3)
    f.bolts(((22, 112), (48, 112), (80, 112), (106, 112)), 2, BRONZE)
    return f.rgba()


def centrifuge_side():
    f = Face(237, STEEL, 7)
    # Flat paint: the round body the game draws it on shades itself (the box shader, `factory::push_round`).
    f.fill(np.ones((N, N), bool), STEEL, 0.5)
    f.rect((0, 56, N, 72), VIOLET, 0.55, 1.0, 3, 0.4, outline=False)
    f.window((44, 24, 84, 48), AETHER, 0.7)
    f.hazard((0, 96, N, 112), GOLD, DARK, 18, 0.6)
    return f.rgba()


def centrifuge_top():
    f = Face(238, STEEL, 7)
    _recess(f)
    f.disc((64, 64), 42, STEEL, 0.45, 1.0, 6)
    f.fan((64, 64), 32, 4, VIOLET, DARK, 0.4)
    return f.rgba()


def reactor_side():
    """Post-tensioned reinforced-concrete nuclear containment shell (wraps cleanly around cylindrical vessel):
    horizontal concrete pour lift seams, vertical tendon anchor ribs, steel seismic ring band, lower radiation hazard
    stripe, and a narrow recessed lead-glass telemetry viewport glowing with Cherenkov cyan-blue core light."""
    X, Y = coords()
    f = Face(239, CONCRETE, 1)
    wear = (fbm(X, Y, 8, 3, 239) - 0.5) * 0.14
    streak = (fbm(X * 4.0, Y * 0.4, 12, 2, 240) - 0.5) * 0.08
    f.img = paint(CONCRETE, np.clip(0.56 + wear + streak, 0.14, 0.90), 0.24)
    # Horizontal concrete formwork lift seams & tie-rod dimples.
    for y in (24, 52, 80):
        f.rect((-8, y, 136, y + 2), DARK, 0.30, -1.0, 1, outline=False)
        f.bolts(tuple((x, y + 10) for x in range(16, 128, 32)), 2, STEEL)
    # Heavy riveted steel seismic tension ring band across upper third.
    f.rect((-8, 10, 136, 22), STEEL, 0.42, 1.0, 3, outline=False)
    f.bolts(tuple((x, 16) for x in range(8, 128, 16)), 2, BRONZE)
    # Armored lead-glass Cherenkov core-monitoring viewport in center.
    f.rect((38, 36, 90, 68), STEEL, 0.36, 1.0, 4)
    f.window((44, 42, 84, 62), AETHER, glow=0.88, frame=BRONZE, wall=2)
    # Lower radiation caution hazard skirt & steel base flange.
    f.hazard((-8, 92, 136, 108), GOLD, DARK, 18, 0.62)
    f.rect((-8, 108, 136, 128), STEEL, 0.36, 1.0, 3, outline=False)
    f.slots((12, 112, 116, 124), 6, True, DARK)
    return f.rgba()


def reactor_top():
    """Forged-steel nuclear reactor pressure-vessel head & control-rod drive array: bolted circular flange lid with
    12 perimeter head-studs and 7 Cherenkov-lit control-rod drive ports in a hexagonal pattern."""
    f = Face(240, STEEL, 7)
    f.rect((8, 8, 120, 120), CONCRETE, 0.48, 1.0, 4)
    f.disc((64, 64), 48, STEEL, 0.44, 1.0, 6)
    f.disc((64, 64), 38, DARK, 0.24, -1.0, 4)
    f.disc((64, 64), 35, STEEL, 0.36, 1.0, 4)
    for dx, dy in ((0, 0), (-18, -10), (18, -10), (-18, 10), (18, 10), (0, 21), (0, -21)):
        f.disc((64 + dx, 64 + dy), 7, BRONZE, 0.52, 1.0, 2)
        f.disc((64 + dx, 64 + dy), 4, AETHER, 0.78, -1.0, 2, glow=0.92)
    for k in range(12):
        a = k * np.pi / 6.0
        f.bolts(((int(64 + np.cos(a) * 43), int(64 + np.sin(a) * 43)),), 2, BRONZE)
    f.bolts()
    return f.rgba()


def recycler_side():
    f = Face(244, MOSS, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.4, 1.0, 4)
    f.disc((64, 56), 34, GREEN, 0.4, 1.0, 6, 0.3)
    f.disc((64, 56), 18, DARK, 0.3, -1.0, 4)
    f.slots((22, 98, 106, 112), 2, False, DARK)
    return f.rgba()


def recycler_top():
    f = Face(245, STEEL, 7)
    _recess(f)
    f.chevrons((30, 30, 98, 98), GREEN, 2, True, 0.7, 12)
    return f.rgba()


def fab_side():
    f = Face(249, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.4, 1.0, 4)
    f.window((18, 20, 110, 60), VIOLET, 0.8)
    f.screen((18, 70, 66, 108), AETHER, 0.9, "grid")
    f.slots((74, 70, 110, 108), 4, False, DARK)
    return f.rgba()


def fab_top():
    f = Face(250, STEEL, 7)
    _recess(f)
    f.rect((26, 26, 102, 102), DARK, 0.3, -1.0, 4)
    for i in range(3):
        for j in range(3):
            f.rect((34 + i * 22, 34 + j * 22, 50 + i * 22, 50 + j * 22), VIOLET, 0.6, 1.0, 3, 0.5)
    return f.rgba()
