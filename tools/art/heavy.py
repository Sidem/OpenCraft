"""Wave 2 of the industry faces: logistics blocks (ramps, lift, underpass, pipes, docks), power (boiler, turbine, arc furnace,
solar, accumulator), crusher and silo. The process plants are in `process.py`. Same kit and colour roles as `industry.py`.
Every function returns a tile; `registry.py` maps them to layers.
"""
import numpy as np

from kit import (AETHER, BLUE, BRONZE, CONCRETE, COPPER, DARK, EMBER, FIREBRICK, GOLD, GREEN, MOSS, RED, STEEL, VERDIGRIS,
                 VIOLET, XS, YS, Face)
from lib import N, coords, fbm, paint, ramp, rgba
from machines import AMBER, arch_mask


def _recess(f, box=(14, 14, 114, 114)):
    return f.rect(box, DARK, 0.28, -1.0, 5)


def ramp_side(up):
    f = Face(33, STEEL, 7)
    _recess(f)
    wedge = (YS > (N - XS if up else XS)) & (XS > 14) & (XS < 114) & (YS > 14) & (YS < 114)
    f.fill(wedge, STEEL, 0.5, None, 0.3)
    f.bar((18, 110) if up else (110, 110), (110, 18) if up else (18, 18), 8, BRONZE, 0.55)
    f.chevrons((44, 56, 92, 100), AETHER, 2, True, 0.5, 9)
    f.bolts()
    return f.rgba()


def lift_side():
    f = Face(35, STEEL, 7)
    _recess(f)
    f.pipe((30, 14, 42, 114), True, BRONZE, 0.5)
    f.pipe((86, 14, 98, 114), True, BRONZE, 0.5)
    f.chevrons((46, 26, 82, 102), AETHER, 3, True, 0.7, 8)
    return f.rgba()


def underpass(entry):
    f = Face(36, STEEL, 7)
    _recess(f)
    arch = arch_mask(30, 98, 24, 106)
    f.fill(arch, DARK, 0.2, None, 0.1)
    rim = arch & ~(arch & np.roll(np.roll(arch, 4, 0), 0, 1) & np.roll(arch, -4, 0) & np.roll(arch, 4, 1) & np.roll(arch, -4, 1))
    f.fill(rim, BRONZE, 0.55, None, 0.2)
    f.chevrons((46, 44, 82, 96), GOLD, 2, not entry, 0.6, 9)
    return f.rgba()


def pipe_water():
    """Industrial steel water pipe wrapped cleanly around a 3D cylinder (X around, Y along): brushed galvanized steel
    with bolted bronze end-flange collars, fine circumferential turning grain, and a crisp cobalt-blue painted band."""
    X, Y = coords()
    f = Face(178, STEEL, 1)
    grain = (fbm(X * 0.6, Y * 4.0, 10, 2, 178) - 0.5) * 0.14
    wear = (fbm(X, Y, 6, 3, 179) - 0.5) * 0.10
    v = np.clip(0.52 + grain + wear, 0.08, 0.92)
    f.img = paint(STEEL, v, 0.22)
    # Bolted bronze coupling collars near both ends (wrap seamlessly around circumference).
    for y0, y1 in ((0, 14), (N - 14, N)):
        f.rect((0, y0, N, y1), BRONZE, 0.48, 1.0, 3, outline=False)
        cy = (y0 + y1) // 2
        f.bolts(tuple((x, cy) for x in range(16, N, 32)), 2, STEEL)
    # Center painted industrial cobalt-blue fluid identification band with crisp white/silver trim rings.
    f.rect((0, 38, N, 42), STEEL, 0.85, 1.0, 1, outline=False)
    f.rect((0, 86, N, 90), STEEL, 0.85, 1.0, 1, outline=False)
    band = (YS >= 42) & (YS < 86)
    bv = np.clip(0.50 + grain * 0.8 + wear, 0.12, 0.88)
    f.img[band] = paint(BLUE, bv, 0.22)[band]
    # Subtle longitudinal weld seam & machined collar groove.
    f.img[(YS == 14) | (YS == N - 15)] = DARK[1]
    return f.rgba()


def pipe_steam():
    """High-pressure insulated steam pipe wrapped around a 3D cylinder: ribbed pale thermal lagging bound by riveted
    stainless clamping straps and a muted crimson-red high-temperature band edged in brass."""
    X, Y = coords()
    f = Face(179, CONCRETE, 1)
    # Ribbed canvas/mineral-wool thermal lagging (horizontal ribbing along Y).
    rib = 0.06 * np.sin(YS / 8.0 * np.pi)
    weave = (fbm(X * 3.0, Y * 2.0, 14, 2, 180) - 0.5) * 0.10
    v = np.clip(0.68 + rib + weave, 0.18, 0.94)
    f.img = paint(CONCRETE, v, 0.22)
    # Stainless steel lagging retention bands with bolts.
    for y0, y1 in ((0, 12), (24, 32), (96, 104), (N - 12, N)):
        f.rect((0, y0, N, y1), STEEL, 0.56, 1.0, 2, outline=False)
        cy = (y0 + y1) // 2
        f.bolts(tuple((x, cy) for x in range(16, N, 32)), 2, BRONZE)
    # Crimson high-temperature warning band with narrow brass trim rings.
    f.rect((0, 44, N, 48), BRONZE, 0.62, 1.0, 1, outline=False)
    f.rect((0, 80, N, 84), BRONZE, 0.62, 1.0, 1, outline=False)
    band = (YS >= 48) & (YS < 80)
    f.img[band] = paint(RED, np.clip(0.48 + weave, 0.12, 0.86), 0.22)[band]
    return f.rgba()


def pump_side():
    """Industrial marine-blue & cast-iron centrifugal pump volute housing with radial cooling fins and pressure gauge."""
    f = Face(564, STEEL, 7)
    f.rect((8, 8, 120, 120), BLUE, 0.36, 1.0, 5, grain=0.20)
    # Cast steel mounting flange ribs top and bottom.
    f.rect((8, 10, 120, 24), STEEL, 0.44, 1.0, 3)
    f.rect((8, 104, 120, 118), STEEL, 0.44, 1.0, 3)
    # Recessed finned cooling ribs on the left, brass pressure gauge on the right.
    f.slots((16, 32, 60, 96), 6, False, DARK)
    f.gauge((88, 64), 24, needle=0.62, glow=0.45)
    f.bolts(((18, 17), (64, 17), (110, 17), (18, 111), (64, 111), (110, 111)), 3, BRONZE)
    return f.rgba()


def pump_top():
    """Pump motor top cowling & valve cap: bolted dark steel flange with radial fan vent and bronze eye."""
    f = Face(565, STEEL, 7)
    f.rect((10, 10, 118, 118), BLUE, 0.32, -1.0, 5, grain=0.18)
    f.fan((64, 64), 38, blades=8, tones=STEEL, inner=DARK)
    f.bolts(((18, 18), (110, 18), (18, 110), (110, 110)), 3, BRONZE)
    return f.rgba()


def outlet_side():
    """Cast-iron hydraulic discharge valve body: dark bolted flange rings, bronze collar, and water-blue flow chevron."""
    f = Face(566, STEEL, 7)
    f.rect((8, 8, 120, 120), STEEL, 0.32, 1.0, 4, grain=0.22)
    f.rect((8, 12, 120, 26), BRONZE, 0.50, 1.0, 3)
    f.rect((8, 102, 120, 116), BRONZE, 0.50, 1.0, 3)
    f.rect((18, 34, 110, 94), DARK, 0.24, -1.0, 4)
    f.chevrons((32, 40, 96, 88), BLUE, count=2, up=False, glow=0.30, thick=10)
    f.bolts(((20, 19), (64, 19), (108, 19), (20, 109), (64, 109), (108, 109)), 2, STEEL)
    return f.rgba()


def dock_side():
    f = Face(196, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.45, -1.0, 4)
    f.hazard((14, 90, 114, 108), GOLD, DARK, 18, 0.6)
    f.slots((20, 24, 108, 78), 3, False, DARK)
    f.bolts()
    return f.rgba()


def dock_top(load):
    f = Face(197, STEEL, 7)
    _recess(f)
    f.chevrons((34, 30, 94, 100), GOLD if load else BLUE, 2, not load, 0.8, 13)
    f.bolts()
    return f.rgba()


def signal():
    f = Face(199, STEEL, 7)
    _recess(f)
    f.bar((64, 114), (64, 60), 12, STEEL, 0.5)
    f.disc((64, 40), 22, BRONZE, 0.5, 1.0, 4)
    f.disc((64, 40), 15, RED, 0.7, -1.0, 6, 0.9, 0.5)
    return f.rgba()


# ---------------------------------------------------------------------------------------------------- power

def boiler_side():
    """Riveted industrial pressure boiler barrel (wraps cleanly around horizontal round_x drum: X around, Y along):
    slate-blue riveted boiler-plate courses, three raised bronze clamping hoops with drop shadows, copper collector
    piping, and a brass builder's inspection plate."""
    X, Y = coords()
    f = Face(141, STEEL, 1)
    # Slate-blue boiler-plate steel barrel with subtle lap-seam darkening across courses.
    boiler_steel = paint(STEEL, np.clip(0.36 + (fbm(X, Y, 10, 3, 141) - 0.5) * 0.16, 0.06, 0.88), 0.24)
    blue_tint = paint(BLUE, np.clip(0.28 + (fbm(X, Y, 8, 2, 142) - 0.5) * 0.14, 0.04, 0.72), 0.24)
    f.img = ((boiler_steel.astype(int) * 2 + blue_tint.astype(int)) // 3).astype(np.uint8)
    # Staggered vertical boiler-plate seam lines with double rivet rows.
    for row, (y0, y1) in enumerate(((0, 42), (42, 86), (86, 128))):
        seam_x = 32 if row % 2 == 0 else 96
        f.rect((seam_x - 1, y0, seam_x + 2, y1), DARK, 0.22, -1.0, 1)
        for ry in range(y0 + 8, y1 - 4, 14):
            f.bolts(((seam_x - 6, ry), (seam_x + 6, ry)), 2, STEEL)
    # Three raised riveted bronze pressure-jacket clamping bands around the drum with drop shadows.
    for y0 in (10, 58, 106):
        y1 = y0 + 12
        f.rect((-8, y0, 136, y1), BRONZE, 0.50, 1.0, 3, outline=False)
        shad = (YS >= y1) & (YS < y1 + 3)
        f.img[shad] = (f.img[shad].astype(int) * 3 // 5).astype(np.uint8)
        f.bolts(tuple((x, y0 + 6) for x in range(8, 128, 16)), 2, STEEL)
    # Brass steam pressure gauge and copper feed-valve manifold nestled between upper hoops.
    f.gauge((64, 38), 14, needle=0.62, glow=0.45)
    f.pipe((16, 22, 26, 58), True, COPPER, 0.52)
    f.pipe((102, 22, 112, 58), True, COPPER, 0.52)
    return f.rgba()


def boiler_top():
    """Boiler smokebox / pressure-drum circular end-head: bolted cast-iron flange rim, radial stiffening ribs, heavy
    central bronze inspection hatch dog-wheel, and steam pressure gauge."""
    f = Face(142, STEEL, 7)
    f.rect((8, 8, 120, 120), STEEL, 0.34, 1.0, 5)
    f.disc((64, 64), 48, STEEL, 0.38, 1.0, 6)
    f.disc((64, 64), 38, DARK, 0.24, -1.0, 4)
    f.disc((64, 64), 34, STEEL, 0.42, 1.0, 4)
    # Radial cast-iron stiffening ribs and central bronze inspection hatch latch wheel.
    for p0, p1 in (((34, 64), (94, 64)), ((64, 34), (64, 94)), ((42, 42), (86, 86)), ((86, 42), (42, 86))):
        f.bar(p0, p1, 4, STEEL, 0.52)
    f.disc((64, 64), 16, BRONZE, 0.54, 1.0, 4)
    f.disc((64, 64), 7, STEEL, 0.44, -1.0, 2)
    for k in range(12):
        a = k * np.pi / 6.0
        f.bolts(((int(64 + np.cos(a) * 43), int(64 + np.sin(a) * 43)),), 2, BRONZE)
    f.bolts()
    return f.rgba()


def turbine_side():
    """Multistage split-case steam turbine cylinder cladding (wraps cleanly around round_x): precision ribbed steel
    expansion stages, heavy bolted horizontal split-flange seam, riveted bronze expansion bands, and brass gauges."""
    X, Y = coords()
    f = Face(143, STEEL, 1)
    grain = (fbm(X * 0.5, Y * 3.0, 10, 2, 143) - 0.5) * 0.14
    rib = 0.08 * np.sin(YS / 12.0 * np.pi)
    f.img = paint(STEEL, np.clip(0.50 + rib + grain, 0.10, 0.92), 0.22)
    # Heavy bolted horizontal split-casing flange seam running along X at mid-height (with shadow).
    f.rect((-8, 54, 136, 74), STEEL, 0.40, 1.0, 4, outline=False)
    f.rect((-8, 62, 136, 66), DARK, 0.18, -1.0, 1, outline=False)
    f.bolts(tuple((x, 58) for x in range(10, 128, 16)), 2, BRONZE)
    f.bolts(tuple((x, 70) for x in range(10, 128, 16)), 2, BRONZE)
    # Raised bronze thermal expansion rings near the stage ends.
    for y0 in (6, 110):
        f.rect((-8, y0, 136, y0 + 12), BRONZE, 0.52, 1.0, 3, outline=False)
        f.bolts(tuple((x, y0 + 6) for x in range(16, 128, 24)), 2, STEEL)
    # Recessed steam-stage vent louvers and twin brass telemetry gauges.
    f.slots((14, 24, 54, 48), 4, False, DARK)
    f.slots((74, 80, 114, 104), 4, False, DARK)
    f.gauge((94, 36), 14, needle=0.72, glow=0.45)
    f.gauge((34, 92), 14, needle=0.48, glow=0.45)
    return f.rgba()


def turbine_top():
    """Machined steam turbine end-bell & rotor bearing housing: concentric cast-steel flange, 8 radial stiffening
    webs around a bronze journal bearing collar, and perimeter bolts."""
    f = Face(144, STEEL, 7)
    f.rect((8, 8, 120, 120), STEEL, 0.36, 1.0, 5)
    f.disc((64, 64), 48, STEEL, 0.44, 1.0, 6)
    f.disc((64, 64), 38, DARK, 0.22, -1.0, 4)
    f.fan((64, 64), 36, 8, STEEL, AETHER, 0.35)
    f.disc((64, 64), 15, BRONZE, 0.56, 1.0, 4)
    f.disc((64, 64), 6, STEEL, 0.42, -1.0, 2)
    for k in range(8):
        a = k * np.pi / 4.0
        f.bolts(((int(64 + np.cos(a) * 43), int(64 + np.sin(a) * 43)),), 2, BRONZE)
    f.bolts()
    return f.rgba()


def crusher_side():
    """A jaw crusher's cast frame cheek: heavy plate under a flange, crossed stiffener ribs round a bearing boss, a
    hazard band along the foot (the jaws are on top, the flywheels outside)."""
    f = Face(145, STEEL, 7)
    f.rect((4, 4, 124, 124), STEEL, 0.34, 1.0, 4)
    f.rect((4, 6, 124, 18), STEEL, 0.55, 1.0, 2)
    f.bar((16, 28), (112, 86), 10, STEEL, 0.58)
    f.bar((16, 86), (112, 28), 10, STEEL, 0.58)
    f.disc((64, 57), 14, BRONZE, 0.5, 1.0, 4)
    f.disc((64, 57), 6, DARK, 0.3, -1.0, 2)
    f.hazard((4, 98, 124, 118), GOLD, DARK, 18, 0.6)
    f.bolts(((10, 26), (117, 26), (10, 90), (117, 90)), 3)
    return f.rgba()


def crusher_top():
    """The crusher's deck from above: a dark feed slot between two toothed jaw plates, bolted steel round it."""
    f = Face(146, STEEL, 7)
    f.rect((4, 4, 124, 124), STEEL, 0.44, 1.0, 4)
    f.rect((18, 24, 110, 104), DARK, 0.22, -1.0, 5)
    for y0, y1, tip in ((24, 44, 1), (84, 104, -1)):
        f.rect((18, y0, 110, y1), STEEL, 0.5, 1.0, 3)
        for x in range(22, 106, 12):
            y = y1 if tip > 0 else y0 - 6
            f.rect((x, y, x + 8, y + 6), STEEL, 0.62, 1.0, 2)
    f.bolts()
    return f.rgba()


def silo_side():
    f = Face(147, CONCRETE, 7)
    # Flat paint: the round body the game draws it on shades itself (the box shader, `factory::push_round`).
    f.fill(np.ones((N, N), bool), CONCRETE, 0.55)
    for y in (4, 62, 120):
        f.rect((0, y - 3, N, y + 4), STEEL, 0.45, 1.0, 2, outline=False)
    f.rect((50, 84, 78, 112), STEEL, 0.45, -1.0, 4)
    f.disc((64, 98), 8, DARK, 0.3, -1.0, 3)
    f.gauge((64, 34), 16, 0.7)
    return f.rgba()


def silo_top():
    f = Face(148, STEEL, 7)
    _recess(f)
    f.disc((64, 64), 44, CONCRETE, 0.5, 1.0, 8)
    f.disc((64, 64), 22, STEEL, 0.5, -1.0, 5)
    f.disc((64, 64), 8, BRONZE, 0.55, 1.0, 3)
    return f.rgba()


def arc_side():
    """Electric arc furnace vessel shell: ribbed water-cooled tubular steel jacket with copper cooling manifolds and
    blue coolant headers over a slag-weathered refractory firebrick lower hearth bound by riveted steel straps."""
    X, Y = coords()
    f = Face(151, STEEL, 1)
    f.img = paint(STEEL, np.clip(0.32 + (fbm(X, Y, 10, 2, 151) - 0.5) * 0.14, 0.05, 0.85), 0.22)
    # Horizontal water-cooled steel tubular jacket panels (y = 2..82).
    for y in range(2, 82, 10):
        f.pipe((-8, y, 136, y + 9), False, STEEL, 0.52)
    # Heavy vertical copper/blue water-cooling supply headers with bolted flange collars.
    for x in (28, 100):
        f.pipe((x - 7, 0, x + 7, 84), True, BLUE, 0.46)
        for y in (12, 42, 72):
            f.rect((x - 9, y - 3, x + 9, y + 3), BRONZE, 0.52, 1.0, 2)
            f.bolts(((x - 5, y), (x + 5, y)), 1, STEEL)
    # Center high-current observation & cooling manifold plate.
    f.rect((50, 18, 78, 66), STEEL, 0.40, 1.0, 3)
    f.gauge((64, 34), 11, needle=0.72, glow=0.55)
    f.rect((56, 50, 72, 60), DARK, 0.20, -1.0, 2)
    f.rect((58, 52, 70, 58), VIOLET, 0.72, -1.0, 2, glow=0.65)
    # Heavy bolted hearth transition ring (y = 82..94) with shadow below.
    f.rect((-8, 82, 136, 94), STEEL, 0.48, 1.0, 3)
    f.bolts(tuple((x, 88) for x in range(8, 128, 16)), 2, BRONZE)
    # Refractory firebrick lower hearth with staggered joints and dark thermal patina.
    f.rect((-8, 94, 136, 136), FIREBRICK, 0.38, 1.0, 3, grain=0.38)
    for row, (y0, y1) in enumerate(((94, 112), (112, 128))):
        f.rect((-8, y1 - 2, 136, y1), DARK, 0.20, -1.0, 1)
        for k in range(4):
            x = (k * 32 + row * 16) % 128
            f.rect((x, y0, x + 2, y1), DARK, 0.25, -1.0, 1)
    return f.rgba()


def arc_top():
    """Electric arc furnace refractory delta roof: concentric water-cooled tubular steel rings with radial structural
    stiffeners, high-current violet-accented copper bus ring, and blue coolant headers."""
    X, Y = coords()
    f = Face(152, STEEL, 1)
    f.img = paint(STEEL, np.clip(0.30 + (fbm(X, Y, 10, 2, 152) - 0.5) * 0.14, 0.06, 0.86), 0.22)
    for y in range(1, 128, 9):
        f.pipe((-8, y, 136, y + 8), False, STEEL, 0.48)
    # Heavy copper busbar ring edged with glowing high-voltage violet insulator band.
    f.rect((-8, 50, 136, 56), COPPER, 0.56, 1.0, 2)
    f.stripe((-8, 56, 136, 68), VIOLET, glow=0.50)
    f.rect((-8, 68, 136, 74), COPPER, 0.56, 1.0, 2)
    for x in (16, 80):
        f.pipe((x - 5, 0, x + 5, 128), True, BLUE, 0.46)
        f.bolts(((x, 24), (x, 104)), 2, BRONZE)
    return f.rgba()


def solar_top():
    """Monocrystalline silicon photovoltaic array: anodized aluminium frame holding a 4×4 grid of deep navy-indigo
    octagonal-corner silicon wafers with fine metallic collector fingers, twin silver busbars, and subtle glass sheen."""
    X, Y = coords()
    f = Face(158, STEEL, 5)
    # Brushed anodized silver-steel outer frame & pale silver-white cell backsheet.
    f.rect((6, 6, 122, 122), STEEL, 0.78, -1.0, 3)
    cell_tones = ramp(["#060d24", "#0c1b44", "#152d6b", "#224696", "#3d6ec4", "#7aa6e8"])
    # Diagonal anti-reflective glass sheen across the whole module.
    sheen = 0.14 * np.exp(-(((XS + YS - 110.0) / 36.0) ** 2))
    for cx in range(4):
        for cy in range(4):
            x0, y0 = 9 + cx * 28, 9 + cy * 28
            x1, y1 = x0 + 26, y0 + 26
            m = (XS >= x0) & (XS < x1) & (YS >= y0) & (YS < y1)
            # Chamfered octagonal monocrystalline silicon wafer corners showing pale backsheet diamonds.
            dx = np.minimum(XS - x0, x1 - 1 - XS)
            dy = np.minimum(YS - y0, y1 - 1 - YS)
            m &= (dx + dy) >= 3
            base_v = 0.34 + 0.08 * ((cx + cy) % 2) + sheen + (fbm(X, Y, 14, 2, 158 + cx + cy * 4) - 0.5) * 0.06
            f.img[m] = paint(cell_tones, np.clip(base_v, 0.05, 0.94), 0.22)[m]
            # Ultra-fine horizontal collector grid fingers & twin vertical silver busbars.
            fingers = m & (((YS - y0) % 4) == 2)
            f.img[fingers] = paint(cell_tones, np.clip(base_v + 0.14, 0.1, 0.96), 0.18)[fingers]
            bus = m & ((XS == x0 + 7) | (XS == x0 + 18))
            f.img[bus] = STEEL[6]
    # Center structural mullion bar & corner mounting clips.
    f.rect((62, 6, 66, 122), STEEL, 0.52, 1.0, 1)
    f.rect((6, 62, 122, 66), STEEL, 0.52, 1.0, 1)
    f.bolts(((10, 10), (118, 10), (10, 118), (118, 118)), 2, STEEL)
    return f.rgba()


def solar_side():
    """Solar array anodized aluminium frame & DC inverter junction box: heat-sink fins, cable glands, warning strip."""
    f = Face(159, STEEL, 6)
    f.rect((8, 8, 120, 120), STEEL, 0.44, 1.0, 4)
    # Recessed extruded aluminium inverter heat-sink cooling fins across upper half.
    f.slots((16, 16, 112, 56), 10, True, DARK)
    # Lower weatherproof junction box cover with DC lightning hazard strip & grid-sync LED.
    f.rect((18, 64, 110, 108), STEEL, 0.34, -1.0, 4)
    f.hazard((22, 68, 84, 80), GOLD, DARK, 14, 0.60)
    f.disc((98, 74), 5, GREEN, 0.72, -1.0, 2, glow=0.80)
    f.lines((24, 86, 104, 102), 2, STEEL, 0.75)
    f.bolts()
    return f.rgba()


def accumulator_top():
    """High-voltage industrial capacitor bank roof: insulated deck with ceramic-ringed copper terminal turrets,
    bolted busbar inspection hatch, and recessed cooling vent louvers."""
    f = Face(160, STEEL, 7)
    f.rect((8, 8, 120, 120), STEEL, 0.34, 1.0, 5)
    f.rect((16, 16, 112, 112), DARK, 0.24, -1.0, 5)
    # Twin ceramic-insulated high-voltage copper terminal turrets.
    for x in (38, 90):
        f.disc((x, 54), 22, CONCRETE, 0.68, 1.0, 5)
        f.disc((x, 54), 16, STEEL, 0.36, -1.0, 3)
        f.disc((x, 54), 12, COPPER, 0.56, 1.0, 4)
        f.disc((x, 54), 5, EMBER, 0.70, -1.0, 2, glow=0.55)
    # Lower bolted busbar cover & cooling vents.
    f.rect((22, 84, 106, 106), STEEL, 0.44, 1.0, 3)
    f.slots((30, 89, 98, 101), 6, True, DARK)
    f.bolts()
    return f.rgba()


def accumulator_side():
    """High-capacity energy storage cabinet side: heavy dark-steel cabinet with side heat-sink cooling fins,
    recessed glass charge-cell bay with 4 graduated glowing emerald capacitive bars, and bottom HV hazard band."""
    f = Face(161, STEEL, 7)
    f.rect((8, 8, 120, 120), STEEL, 0.36, 1.0, 4)
    # Side extruded heat-sink cooling ribs on left and right flanks.
    f.slots((12, 18, 26, 94), 7, False, DARK)
    f.slots((102, 18, 116, 94), 7, False, DARK)
    # Heavy bronze-framed central glass charge-cell meter bay.
    f.rect((30, 18, 98, 94), BRONZE, 0.46, 1.0, 4)
    f.rect((35, 23, 93, 89), DARK, 0.18, -1.0, 4)
    for i in range(4):
        x0 = 39 + i * 13
        f.rect((x0, 28, x0 + 10, 84), GREEN, 0.62, -1.0, 2, glow=0.82)
        # Subtle horizontal segment graduation notches across each capacitive cell bar.
        for gy in (42, 56, 70):
            f.img[gy:gy + 2, x0:x0 + 10] = DARK[1]
            f.glow[gy:gy + 2, x0:x0 + 10] = 0.0
    # Bottom high-voltage safety hazard band & rivets.
    f.hazard((10, 100, 118, 116), GOLD, DARK, 18, 0.62)
    f.bolts(((14, 14), (114, 14), (14, 96), (114, 96)), 2, BRONZE)
    return f.rgba()
