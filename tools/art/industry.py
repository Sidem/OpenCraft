"""Wave 1 of the industry faces: belts and logistics, the miners, the first machines (constructor, lab, assembler and its
ports, blast furnace, motor, concrete). Each is a short list of `kit.Face` parts; accents follow the function: ember
orange for fuel and heat, aether cyan for power and data, teal for assembly, violet for the far tech. Tier machines wear
the tier ramp as a band with one pip per Mk. Recipes return `Face.rgba()` tiles; `registry.py` maps them to layers.
"""
import numpy as np

from kit import AETHER, BLUE, BRONZE, CONCRETE, COPPER, DARK, EMBER, FIREBRICK, GOLD, GREEN, RED, STEEL, TIERS, VERDIGRIS, VIOLET, XS, YS, Face
from lib import N, blur, coords, fbm, hash2, paint, ramp, rgba, vnoise, worley
from machines import rivet
from natural import RAMPS

TIER_BELT = TIERS[:4]


def belt(tier=0, seed=0):
    """A rubber belt between bronze rails, chevrons inlaid in the tier colour; wraps along its length (the texture scrolls)."""
    X, Y = coords()
    v = 0.17 + 0.12 * vnoise(X * 40, Y * 40, 40, seed + 1) - 0.05 * ((YS % 8) < 2)
    img = paint(STEEL, v, 0.3)
    dist = np.minimum(XS, N - 1 - XS)
    rail = dist < 12
    rv = 0.62 - np.abs(dist - 5.5) * 0.045 + np.where(XS < 64, 0.1, -0.12) * (dist > 6)
    img = np.where(rail[..., None], paint(BRONZE, np.where(dist < 1, 0.0, np.where(dist > 10, 0.05, rv)), 0.2), img)
    for k in range(4):
        rivet(img, 6, 16 + 32 * k, 3)
        rivet(img, N - 7, 16 + 32 * k, 3)
    dx = np.abs(XS - 63.5)
    phase = (YS - dx * 0.75) % 64
    chev = (phase < 18) & (dx < 46)
    tones = TIER_BELT[tier]
    img = np.where(chev[..., None], paint(tones, 0.78 - phase / 18 * 0.45, 0.15), img)
    edge = chev & ((phase < 2) | (phase > 16))
    img = np.where(edge[..., None], tones[1], img)
    return rgba(img, glow=np.where(chev, 0.35, 0.0))


# The routers' roofs, front at row 0: their ports in the port hatches' language (`port_in`, `port_out`), cyan where items
# come in, gold where they go out, each an arrow the way items move. A splitter is one cyan arrow in and three gold out,
# a merger three cyan in and one gold out, a filter one in, three out through a bronze sieve with a sorted item at each
# outlet. They are also the routers' inventory icons (`item_models/belts.rs`), where a roof is a diamond about 30 pixels
# wide: the arrows are fat and run to the edges so the three differ at a glance.
_HUB = (64, 64)
_EDGES = {"front": (64, 9), "left": (9, 64), "right": (118, 64), "back": (64, 118)}


def _arrow(f, p0, p1, tones, w=16, head=27):
    """A glowing arrow from `p0` to its tip at `p1`."""
    (ax, ay), (bx, by) = p0, p1
    L = max(np.hypot(bx - ax, by - ay), 1e-6)
    ux, uy = (bx - ax) / L, (by - ay) / L
    f.bar(p0, (bx - ux * head * 0.6, by - uy * head * 0.6), w, tones, 0.6, 0.7)
    u = (XS - bx) * -ux + (YS - by) * -uy
    v = np.abs(-(XS - bx) * uy + (YS - by) * ux)
    m = (u >= 0) & (u <= head) & (v <= u * 0.75)
    f.fill(m, tones, 0.62, 0.8, 0.1)
    f.img[m & (v > u * 0.75 - 2.5)] = tones[1]


def _router_face(seed):
    f = Face(seed, STEEL, 4)
    f.rect((6, 6, 122, 122), DARK, 0.3, -1.0, 3)
    return f


def splitter_top():
    f = _router_face(31)
    _arrow(f, _EDGES["back"], (64, 74), AETHER)
    for side in ("front", "left", "right"):
        _arrow(f, _HUB, _EDGES[side], GOLD)
    f.disc(_HUB, 13, STEEL, 0.55, 1.0, 3)
    return f.rgba()


def merger_top():
    f = _router_face(472)
    for side in ("back", "left", "right"):
        (x, y) = _EDGES[side]
        _arrow(f, (x, y), (64 + (x - 64) * 0.2, 64 + (y - 64) * 0.2), AETHER, 16, 27)
    _arrow(f, _HUB, _EDGES["front"], GOLD)
    f.disc(_HUB, 7, STEEL, 0.55, 1.0, 2)
    return f.rgba()


def filter_top():
    f = _router_face(32)
    _arrow(f, _EDGES["back"], (64, 80), AETHER, 16, 27)
    sorted_items = {"front": RED, "left": GREEN, "right": BLUE}
    for side, item in sorted_items.items():
        (x, y) = _EDGES[side]
        _arrow(f, _HUB, (x, y), GOLD, 14, 24)
        # The item this outlet takes, on its way out: one colour per outlet.
        cx, cy = 64 + (x - 64) * 0.42, 64 + (y - 64) * 0.42
        f.rect((cx - 11, cy - 11, cx + 11, cy + 11), item, 0.6, 1.0, 2, 0.5)
    # The sieve: a bronze ring with a grid of holes.
    sieve = f.disc(_HUB, 17, BRONZE, 0.62, 1.0, 4)
    holes = sieve & (np.hypot(XS - 63.5, YS - 63.5) < 12) & ((XS % 6) < 3) & ((YS % 6) < 3)
    f.img[holes] = DARK[0]
    return f.rgba()


def _band(f, tier, y=82):
    f.stripe((8, y, 120, y + 18), TIERS[tier])
    f.pips(tier, y + 6)


def miner_side(tier=0):
    """Heavy industrial drill-rig housing: louvered motor bay, hydraulic pressure gauge, tier band and safety chevrons."""
    f = Face(15 + tier, STEEL, 7)
    # Recessed armored motor panel with louvered cooling intake on the left and a brass hydraulic gauge on the right.
    f.rect((12, 12, 116, 75), STEEL, 0.50, 1.0, 4)
    f.rect((18, 18, 78, 68), DARK, 0.28, -1.0, 3)
    f.slots((22, 22, 74, 64), 5, False, STEEL, None, 0.42)
    # Brass-rimmed hydraulic pressure gauge with dark dial face and ember indicator needle.
    f.disc((97, 43), 15, BRONZE, 0.60, 1.0, 3)
    f.disc((97, 43), 11, DARK, 0.22, -1.0, 2)
    f.bar((97, 43), (104, 36), 3, EMBER, 0.78, 0.9)
    f.disc((97, 43), 3, GOLD, 0.72, 1.0, 1)
    f.bolts(((14, 14), (113, 14), (14, 72), (113, 72)), 3, BRONZE)
    _band(f, tier, y=79)
    f.hazard((8, 101, 120, 117), GOLD, DARK, 18, 0.82)
    return f.rgba()


def miner_top():
    """Drill-rig roof deck: bolted heavy steel plate with a circular recessed cooling-fan well and protective guard."""
    f = Face(16, STEEL, 7)
    f.rect((12, 12, 116, 116), STEEL, 0.44, -1.0, 4)
    # Raised circular steel shroud rim surrounding a dark recessed fan intake well.
    f.disc((64, 64), 48, STEEL, 0.56, 1.0, 4)
    f.disc((64, 64), 41, DARK, 0.18, -1.0, 4)
    f.fan((64, 64), 34, 6, STEEL, DARK, 0.34)
    # Protective guard bars across the fan well and heavy bronze corner bolts.
    f.bar((24, 64), (104, 64), 4, STEEL, 0.58, 0.0)
    f.bar((64, 24), (64, 104), 4, STEEL, 0.58, 0.0)
    f.disc((64, 64), 10, BRONZE, 0.62, 1.0, 2)
    f.bolts(((16, 16), (111, 16), (16, 111), (111, 111)), 4, BRONZE)
    return f.rgba()


def drill():
    """Hardened rotary drill steel with bold high-contrast helical fluting and carbide cutting lips; wraps."""
    X, Y = coords()
    phase = ((XS + YS) % 32) / 32.0
    grain = (vnoise(X * 16, Y * 16, 16, 3) - 0.5) * 0.08
    # Sharp cutting land (0.24..1.0) separated by a deep oil-shadowed flute (0.0..0.24) so rotation reads clearly.
    land = np.where(phase < 0.24, 0.14 + 0.14 * (phase / 0.24), 0.44 + 0.40 * np.sin((phase - 0.24) / 0.76 * np.pi))
    img = paint(STEEL, np.clip(land + grain, 0.06, 0.92), 0.22)
    # Warm carbide-bronze cutting edge along the leading flute lip.
    lip = (phase >= 0.24) & (phase < 0.33)
    img = np.where(lip[..., None], paint(BRONZE, np.clip(0.68 + grain, 0.4, 0.88), 0.18), img)
    return rgba(img)


def _oak_planks(seed, rows=4):
    """Seasoned oak tongue-and-groove planks with directional wood-fiber grain, knots and bevelled seams."""
    X, Y = coords()
    row = (YS * rows) // N
    local_y = (YS * rows) % N
    row_shift = np.array([hash2(r, 3, seed) for r in range(rows)])[row]
    row_tone = np.array([(hash2(r, 7, seed) - 0.5) * 0.16 for r in range(rows)])[row]
    warp = (fbm(X * 2.0 + row_shift, Y * 0.8, 4, 2, seed + 1) - 0.5) * 0.12
    fiber = vnoise((X + row_shift) * 3.0, (Y + warp) * 54.0, 4, seed + 2)
    fine = vnoise(X * 14.0, Y * 96.0, 14, seed + 3)
    mottle = fbm(X, Y, 6, 3, seed + 4)
    seam = local_y < 2
    lit_lip = (local_y >= 2) & (local_y < 5)
    shad_lip = local_y >= (N - 3)
    v = 0.46 + row_tone + (fiber - 0.5) * 0.24 + (fine - 0.5) * 0.10 + (mottle - 0.5) * 0.14
    v = np.where(lit_lip, v + 0.12, np.where(shad_lip, v - 0.10, v))
    v = np.where(seam, 0.06, v)
    return paint(RAMPS["oak"], np.clip(v, 0.02, 0.92), 0.25)


def box_side():
    """Reinforced oak supply chest side: grained horizontal planks, stile rails, forged iron straps and bronze rivets."""
    f = Face(18, STEEL, 6)
    img = _oak_planks(180, rows=4)
    # Recessed oak panel bounded by vertical timber stiles so panels sit with real cabinet depth.
    X, Y = coords()
    vert_grain = vnoise(X * 54.0, Y * 3.0, 4, 185)
    stile_m = (XS >= 6) & (XS < 17) | (XS >= 111) & (XS < 122)
    stile_bevel = np.where((XS == 6) | (XS == 111), 0.14, np.where((XS == 16) | (XS == 121), -0.14, 0.0))
    stile_v = 0.40 + stile_bevel + (vert_grain - 0.5) * 0.20 + (fbm(X, Y, 7, 2, 186) - 0.5) * 0.12
    img = np.where(stile_m[..., None], paint(RAMPS["oak"], np.clip(stile_v, 0.04, 0.88), 0.25), img)
    # Subtle dark bevel line where stiles meet the inset plank field.
    stile_edge = (XS == 17) | (XS == 110)
    img = np.where(stile_edge[..., None], RAMPS["oak"][0], img)
    # Keep outer dark-iron perimeter frame from Face.
    inner = (XS >= 6) & (XS < 122) & (YS >= 6) & (YS < 122)
    f.img[inner] = img[inner]
    # Heavy forged dark-iron horizontal binding straps flush against top and bottom rails with bronze rivets.
    f.rect((6, 6, 122, 20), STEEL, 0.36, 1.0, 3, grain=0.14)
    f.rect((6, 108, 122, 122), STEEL, 0.36, 1.0, 3, grain=0.14)
    # Recessed shadow under the upper strap for crisp relief.
    f.rect((17, 20, 111, 23), DARK, 0.20, -1.0, 1, outline=False)
    # Central steel cross-brace bracket and bronze stud accents.
    f.rect((58, 20, 70, 108), STEEL, 0.32, 1.0, 3, grain=0.14)
    f.bolts(((14, 13), (40, 13), (88, 13), (114, 13), (14, 115), (40, 115), (88, 115), (114, 115)), 3, BRONZE)
    f.bolts(((64, 34), (64, 64), (64, 94)), 2, BRONZE)
    return f.rgba()


def box_top():
    """Reinforced oak supply chest lid: grained oak boards inside a bevelled dark-iron frame with forged hinge straps."""
    f = Face(19, STEEL, 8)
    img = _oak_planks(190, rows=4)
    inner = (XS >= 8) & (XS < 120) & (YS >= 8) & (YS < 120)
    f.img[inner] = img[inner]
    # Inner bevel shadow around the iron lid rim.
    f.rect((8, 8, 120, 11), DARK, 0.22, -1.0, 1, outline=False)
    f.rect((8, 8, 11, 120), DARK, 0.22, -1.0, 1, outline=False)
    # Two forged dark-iron lid reinforcing / hinge straps running across the boards.
    for x0, x1 in ((24, 36), (92, 104)):
        f.rect((x0, 8, x1, 120), STEEL, 0.38, 1.0, 3, grain=0.14)
        f.bolts(((x0 + 6, 22), (x0 + 6, 64), (x0 + 6, 106)), 2, BRONZE)
    # Domed bronze corner bolts on the lid interior corners.
    f.bolts(((15, 15), (113, 15), (15, 113), (113, 113)), 3, BRONZE)
    return f.rgba()


IVORY_LAB = ramp(["#343c4c", "#626d80", "#95a0b2", "#c4ccd8", "#e2e7f0", "#f4f7fc"])


def constructor_side():
    """Clean satin-ivory industrial press housing: stretch-safe horizontal enamel panel with a crisp cyan trim band,
    recessed dark-steel lower kick plate, and bronze corner bolts (no circular elements that distort on beams/posts)."""
    f = Face(29, STEEL, 7)
    # Recessed satin-ivory enameled body panel inside the gunmetal structural rim.
    f.rect((8, 8, 120, 120), IVORY_LAB, 0.68, 1.0, 4, grain=0.08)
    # Crisp horizontal aether-cyan accent band below the upper rim (subtle glow, calm industrial identity).
    f.stripe((12, 20, 116, 28), AETHER, glow=0.22)
    # Clean raised enamel access plate and recessed dark-steel lower vent skirt.
    f.rect((16, 35, 112, 84), IVORY_LAB, 0.73, 1.0, 3, grain=0.06)
    f.rect((16, 90, 112, 110), STEEL, 0.34, -1.0, 3)
    f.slots((24, 94, 104, 106), 2, False, DARK)
    f.bolts(((13, 13), (114, 13), (13, 114), (114, 114)), 2, BRONZE)
    return f.rgba()


def constructor_top():
    """Clean machined press crown & bed deck: satin-ivory perimeter collar framing a brushed-steel T-slot plate."""
    f = Face(30, STEEL, 7)
    f.rect((8, 8, 120, 120), IVORY_LAB, 0.66, 1.0, 4, grain=0.08)
    f.rect((18, 18, 110, 110), STEEL, 0.46, -1.0, 4)
    # Neat horizontal T-slot grooves across the machined steel plate (stretch-safe, no central circle).
    for y in range(28, 104, 16):
        f.rect((24, y, 104, y + 5), DARK, 0.26, -1.0, 2)
    f.bolts(((13, 13), (114, 13), (13, 114), (114, 114)), 2, BRONZE)
    return f.rgba()


def lab_side():
    """Precision scientific research lab bench side: porcelain-ivory laboratory enamel panel inside brushed dark-steel
    framing, recessed cyan oscilloscope waveform screen, brass rotary calibration dials, and intake louvers."""
    f = Face(41, STEEL, 7)
    f.rect((8, 8, 120, 120), IVORY_LAB, 0.72, 1.0, 4, grain=0.08)
    # Recessed oscilloscope / spectral analyzer instrument bay in upper half.
    f.rect((16, 16, 112, 68), STEEL, 0.34, 1.0, 3)
    f.screen((20, 20, 108, 64), AETHER, glow=0.82, style="wave")
    # Brass divider trim bar across mid-height.
    f.rect((12, 72, 116, 78), BRONZE, 0.56, 1.0, 2)
    # Lower instrument console: twin brass calibration dials & status readout + cooling vents.
    f.disc((30, 96), 12, BRONZE, 0.52, 1.0, 3)
    f.disc((30, 96), 7, AETHER, 0.68, -1.0, 2, glow=0.65)
    f.disc((58, 96), 10, STEEL, 0.44, 1.0, 3)
    f.disc((58, 96), 5, BRONZE, 0.62, 1.0, 2)
    f.slots((76, 84, 112, 110), 4, False, DARK)
    f.bolts(((14, 14), (114, 14), (14, 114), (114, 114)), 2, BRONZE)
    return f.rgba()


def lab_top():
    """Research lab optical spectrometer stage & observatory dome cap: porcelain-ivory collar framing a precision
    concentric bronze aperture ring around a glowing cyan optical lens with reticle crosshairs."""
    f = Face(42, STEEL, 7)
    f.rect((8, 8, 120, 120), IVORY_LAB, 0.70, 1.0, 5, grain=0.08)
    f.disc((64, 64), 46, STEEL, 0.42, 1.0, 5)
    f.disc((64, 64), 38, BRONZE, 0.54, 1.0, 4)
    f.disc((64, 64), 30, DARK, 0.20, -1.0, 4)
    f.disc((64, 64), 26, AETHER, 0.65, -1.0, 6, glow=0.78)
    # Precision optical reticle crosshairs inside the aperture lens.
    f.bar((42, 64), (86, 64), 2, STEEL, 0.78)
    f.bar((64, 42), (64, 86), 2, STEEL, 0.78)
    f.disc((64, 64), 6, GOLD, 0.78, 1.0, 2, glow=0.55)
    for k in range(8):
        a = k * np.pi / 4.0
        f.bolts(((int(64 + np.cos(a) * 42), int(64 + np.sin(a) * 42)),), 2, BRONZE)
    f.bolts()
    return f.rgba()


def center_side():
    """Research Center wall: ivory panels with a ribbon of windows along the top. The face is 1.74 wide and 0.68 high and the
    belt ports cover all but its top third and a strip in the middle, so everything to see is painted there; a texel is
    2.5 times as wide as high."""
    f = Face(567, IVORY_LAB, 1)
    f.rect((0, 0, 128, 128), IVORY_LAB, 0.70, 0.0, 1, grain=0.14, outline=False)
    f.rect((0, 46, 128, 50), BRONZE, 0.56, 0.0, 1, grain=0.05, outline=False)
    f.rect((0, 50, 128, 128), IVORY_LAB, 0.52, 0.0, 1, grain=0.14, outline=False)
    for x0 in (5, 70):
        f.rect((x0, 8, x0 + 53, 38), STEEL, 0.30, 0.0, 1, grain=0.05)
        for k in range(4):
            x = x0 + 2 + k * 13
            f.rect((x, 12, x + 10, 34), AETHER, 0.50, 0.0, 1, 0.45, 0.05, outline=False)
            f.rect((x, 12, x + 10, 17), AETHER, 0.30, 0.0, 1, 0.25, 0.05, outline=False)
    return f.rgba()


def center_top():
    """Research Center deck: a plain ivory floor in square slabs with one bronze ring let in under the dome's rim. The
    dome, its posts and the core's pedestal stand on it, so it carries no picture of its own."""
    f = Face(568, IVORY_LAB, 1)
    f.rect((0, 0, 128, 128), IVORY_LAB, 0.66, 0.0, 1, grain=0.08, outline=False)
    for k in (32, 64, 96):
        f.rect((k - 1, 0, k + 1, 128), IVORY_LAB, 0.40, 0.0, 1, grain=0.04, outline=False)
        f.rect((0, k - 1, 128, k + 1), IVORY_LAB, 0.40, 0.0, 1, grain=0.04, outline=False)
    f.disc((64, 64), 53, BRONZE, 0.56, 0.0, 1, grain=0.05)
    f.disc((64, 64), 49, STEEL, 0.50, 0.0, 1, grain=0.10)
    edge = np.minimum(np.minimum(XS, 127 - XS), np.minimum(YS, 127 - YS))
    f.fill(edge < 4, STEEL, 0.34, None, 0.06)
    return f.rgba()


def center_dome():
    """Research Center dome shell, wrapped round it four times, every other copy mirrored: ivory panels between steel ribs (one
    in the middle, half of one at each edge) over a bronze rim. A texel is four times as wide as high on the dome, so the
    lines that run round it are thick here."""
    f = Face(619, IVORY_LAB, 1)
    v = 0.54 + 0.20 * (1 - YS / 127.0) + (fbm(f.X, f.Y, 6, 2, 619) - 0.5) * 0.05
    f.img[:] = paint(IVORY_LAB, v, 0.25)
    rib = (np.abs(XS - 63.5) < 2) | (XS < 2) | (XS > 125)
    f.fill(rib, STEEL, 0.46, None, 0.05)
    f.fill(YS >= 108, BRONZE, 0.58, None, 0.06)
    f.fill((YS >= 100) & (YS < 108), STEEL, 0.30, None, 0.05)
    return f.rgba()


def pole_side():
    """A utility pole: grey post, crossarm, glass insulators that glint (a cutout)."""
    from draw import Pen, curve
    pen = Pen(glow=True)
    pen.stroke(curve((0.5, 0.0), (0.5, 0.95), 0.0), 0.05, STEEL, 0.5)
    pen.stroke(curve((0.2, 0.8), (0.8, 0.8), 0.0), 0.03, STEEL, 0.6)
    for x in (0.24, 0.5, 0.76):
        pen.ellipse((x, 0.86), 0.035, 0.05, 0.0, AETHER, 0.7, glow=0.7)
    return pen.rgba()


def assembler_side():
    """A machine cabinet: a teal strip under the lip, two louvred doors with handles, a status screen low on one. It
    covers the assembler's bed (a wide, low face), its carriage and drive cabinet, and the upgrader's housing, so
    nothing in it must stay round when stretched."""
    f = Face(121, STEEL, 7)
    f.rect((4, 4, 124, 124), STEEL, 0.36, 1.0, 3)
    f.stripe((4, 10, 124, 20), VERDIGRIS)
    for x0 in (10, 68):
        f.rect((x0, 26, x0 + 50, 118), STEEL, 0.5, 1.0, 4)
        f.slots((x0 + 8, 34, x0 + 42, 72), 4, False, DARK)
        f.rect((x0 + 8, 80, x0 + 42, 110), STEEL, 0.4, -1.0, 3)
    f.screen((18, 84, 50, 106), VERDIGRIS, 0.8, "bars")
    f.lines((84, 86, 108, 104), 3, STEEL, 0.75)
    f.bar((63, 60), (63, 84), 4, BRONZE, 0.6)
    f.bar((66, 60), (66, 84), 4, BRONZE, 0.6)
    f.bolts(((8, 8), (119, 8), (8, 119), (119, 119)), 3)
    return f.rgba()


def assembler_top():
    """The assembler's work table from above: a steel bed cut with T-slots, teal safety edges, bolted corners."""
    f = Face(122, STEEL, 7)
    f.rect((4, 4, 124, 124), STEEL, 0.48, 1.0, 4)
    for y in range(20, 112, 14):
        f.rect((14, y, 114, y + 5), DARK, 0.28, -1.0, 2)
    for box in ((4, 4, 124, 10), (4, 118, 124, 124), (4, 4, 10, 124), (118, 4, 124, 124)):
        f.rect(box, VERDIGRIS, 0.6, 1.0, 2, 0.25)
    f.bolts(((16, 14), (111, 14), (16, 113), (111, 113)), 3)
    return f.rgba()


def _port(tones, up):
    f = Face(123 + int(up), STEEL, 7)
    f.rect((14, 14, 114, 114), DARK, 0.28, -1.0, 5)
    f.chevrons((26, 26, 102, 102), tones, 2, up, 0.8, 12)
    f.bolts(((12, 12), (115, 12), (12, 115), (115, 115)), 3)
    return f.rgba()


def port_in():
    return _port(AETHER, False)


def port_out():
    return _port(GOLD, True)


def port_side():
    f = Face(129, STEEL, 7)
    f.rect((14, 14, 114, 114), DARK, 0.28, -1.0, 5)
    f.chevrons((26, 26, 102, 102), VIOLET, 2, False, 0.8, 12)
    f.bolts(((12, 12), (115, 12), (12, 115), (115, 115)), 3)
    return f.rgba()


def concrete(seed=0, tones=CONCRETE):
    """Poured concrete: pale smooth aggregate and subtle formwork panel seams; wraps."""
    X, Y = coords()
    v = 0.5 + (fbm(X, Y, 8, 4, seed + 1) - 0.5) * 0.45 + (vnoise(X * 60, Y * 60, 60, seed + 2) - 0.5) * 0.16
    v = v - ((YS % 64) < 2) * 0.16 - ((XS % 64) < 2) * 0.09
    img = paint(tones, v, 0.3)
    return rgba(img)


# Plain concrete's cement: lighter and smoother than any rock, so its icon never reads as stone (user, 2026-11-29).
CEMENT = ramp(["#2c3038", "#5c616a", "#8a8e95", "#a9acb0", "#c2c3c4", "#d6d6d4"])


# Sand and the aggregate's river pebbles, muted toward the cement so they only hint at the mix: slate, tan, rust, dark
# basalt, pale quartz. Each is a short dark-to-light ramp; a pebble is lit from the top left along its own ramp.
SAND = ramp(["#6e6a62", "#9a9282", "#b8ae9a"], 3)
PEBBLES = [ramp(stops, 5) for stops in (
    ["#3c4450", "#56606c", "#707a86", "#8a929c"], ["#5e5446", "#7c705c", "#9a8c74", "#b4a88e"],
    ["#5a3e38", "#76564c", "#927060", "#a88a78"], ["#2e3034", "#44474c", "#5c5f64", "#74777c"],
    ["#86847e", "#a4a29c", "#c0beb8", "#d6d4ce"])]


def formed_concrete(seed=0):
    """Plain concrete: pale cement with cloudy pour marks, specked with fine sand, a few coarse sand grains and sparse
    rounded aggregate pebbles of mixed stone, muted so they read as a hint of the mix; a soft joint round each block,
    so a wall shows its courses and an icon a framed cube. Reads apart from stone at 24 px by value (pale, flat, the
    pebbles too few to darken it); the tinted concretes keep `concrete`. Wraps."""
    X, Y = coords()
    v = 0.62 + (fbm(X, Y, 2, 4, seed + 1, 0.55) - 0.5) * 0.24 + (vnoise(X * 64, Y * 64, 64, seed + 2) - 0.5) * 0.05
    # Aggregate in three sizes (cells across the tile, share of cells holding a stone, radius range in cells).
    stone = np.zeros((N, N), bool)
    rim = np.zeros((N, N), bool)
    kind = np.zeros((N, N), int)
    for i, (cells, share, lo, hi) in enumerate(((5, 0.3, 0.16, 0.3), (9, 0.35, 0.14, 0.3), (18, 0.3, 0.12, 0.28))):
        f1, _, pid = worley(X, Y, cells, seed + 10 * i + 3, 0.95)
        cell = (pid * 1e6).astype(int)
        size = lo + hash2(cell, 0, seed + 4) * (hi - lo)
        squash = 0.75 + hash2(cell, 2, seed + 4) * 0.5  # water-worn: oval and lumpy, never a disc
        f = f1 * np.where(hash2(cell, 3, seed + 4) > 0.5, squash, 1 / squash) + (fbm(X, Y, 3 * cells, 2, seed + i) - 0.5) * 0.14
        mine = (pid < share) & (f < size) & ~stone
        rim |= (pid < share) & (f >= size) & (f < size + 0.06) & ~stone
        stone |= mine
        kind = np.where(mine, (hash2(cell, 1, seed + 8) * len(PEBBLES)).astype(int), kind)
    rim &= ~stone
    edge = np.minimum(np.minimum(XS, N - 1 - XS), np.minimum(YS, N - 1 - YS))
    v = v - rim * 0.07 - (edge < 2) * 0.2 + (edge == 2) * 0.05  # half a joint each side of the seam, lit inside
    img = paint(CEMENT, np.clip(v, 0, 1), 0.25)
    cement = img.copy()
    grain = hash2(XS, YS, seed + 6)
    fine = (grain > 0.95) & ~stone  # fine sand: single texels a shade off the cement
    img[fine] = SAND[1 + (grain[fine] * 40).astype(int) % 2]
    coarse = (hash2(XS // 2, YS // 2, seed + 7) > 0.992) & ~stone  # coarse sand: 2-texel grains, darker
    img[coarse] = SAND[0]
    # Pebbles: lit from the top left on the ramp their id picks, then half veiled by the cement film over them.
    h = blur(stone.astype(float), 1.5)
    light = np.clip(0.55 + (np.roll(h, -2, 1) - np.roll(h, 2, 1) + np.roll(h, -2, 0) - np.roll(h, 2, 0)) * 0.8, 0, 1)
    for k, tones in enumerate(PEBBLES):
        m = stone & (kind == k)
        img[m] = paint(tones, light, 0.35)[m]
    veil = stone & (fbm(X, Y, 16, 2, seed + 9) > 0.5)  # patches where the film still covers the stone
    img[veil] = ((img[veil].astype(int) + cement[veil]) // 2).astype(np.uint8)
    return rgba(img)


def motor_side():
    f = Face(126, STEEL, 7)
    f.coil((8, 30, 120, 98), COPPER, 7)
    f.rect((8, 24, 120, 30), BRONZE, 0.55, 1.0, 2)
    f.rect((8, 98, 120, 104), BRONZE, 0.55, 1.0, 2)
    f.bolts()
    return f.rgba()


def blast_side():
    """Blast furnace armor shell: kiln-fired refractory firebrick courses with heat variation and soot weathering, bound
    by heavy riveted dark-steel tension hoops with drop shadows and bronze buckstay bolts (wraps seamlessly around X)."""
    from masonry import bricks
    X, Y = coords()
    f = Face(127, STEEL, 1)
    base = bricks(127, heights=(26, 26, 26, 25, 25), mortar=2, moss=False)[..., :3]
    lum = (base.astype(float) @ [0.3, 0.59, 0.11]) / 255.0
    heat = (fbm(X, Y, 5, 3, 129) - 0.5) * 0.20
    soot = np.clip(1.0 - YS / 36.0, 0.0, 1.0) * (0.14 + 0.12 * fbm(X, Y, 8, 2, 130))
    f.img = paint(FIREBRICK, np.clip(lum * 1.04 + 0.03 + heat - soot, 0.03, 0.94), 0.26)
    # Three heavy forged steel stave-clamping hoops with drop shadows and bronze rivets.
    for y0 in (14, 56, 98):
        y1 = y0 + 14
        f.rect((-8, y0, 136, y1), STEEL, 0.38, 1.0, 3, outline=False)
        shad = (YS >= y1) & (YS < y1 + 3)
        f.img[shad] = paint(FIREBRICK, np.clip(lum * 0.42, 0.02, 0.36), 0.25)[shad]
        f.bolts(tuple((x, y0 + 7) for x in range(8, 128, 16)), 2, BRONZE)
    # Vertical cast-iron buckstay tie-plates between hoops.
    for cx in (32, 96):
        f.rect((cx - 4, 28, cx + 4, 56), STEEL, 0.34, 1.0, 2)
        f.rect((cx - 4, 70, cx + 4, 98), STEEL, 0.34, 1.0, 2)
        f.bolts(((cx, 42), (cx, 84)), 2, BRONZE)
    return f.rgba()


def blast_top():
    """Blast furnace top charging deck: riveted dark-steel crown plate with radial stiffening ribs, bronze bell-hopper
    flange ring, and glowing incandescent furnace throat."""
    f = Face(128, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.36, 1.0, 4)
    # Radial cast-steel crown stiffening ribs.
    for p0, p1 in (((16, 16), (112, 112)), ((112, 16), (16, 112)), ((64, 12), (64, 116)), ((12, 64), (116, 64))):
        f.bar(p0, p1, 6, STEEL, 0.48)
    f.port((64, 64), 40, EMBER, 0.85, BRONZE)
    for k in range(8):
        a = k * np.pi / 4.0
        f.bolts(((int(64 + np.cos(a) * 35), int(64 + np.sin(a) * 35)),), 2, STEEL)
    f.bolts()
    return f.rgba()


def ejector_side():
    """Belt ejector housing side: dark-steel panel, amber hazard lip, forward-pointing ejection chevrons and vents."""
    f = Face(559, STEEL, 7)
    f.rect((10, 10, 118, 118), STEEL, 0.36, 1.0, 4)
    f.hazard((10, 12, 118, 28), GOLD, DARK, 16, 0.62)
    f.rect((18, 34, 110, 92), DARK, 0.25, -1.0, 4)
    # Three directional throw chevrons in amber/ember.
    f.chevrons((26, 38, 102, 88), EMBER, count=2, up=True, glow=0.45, thick=10)
    f.slots((20, 98, 108, 112), 5, True, DARK)
    f.bolts()
    return f.rgba()


def ejector_top():
    """Belt ejector top deck / muzzle collar: bronze-trimmed steel deck with central ejection chute plate and bolts."""
    f = Face(560, BRONZE, 8)
    f.rect((12, 12, 116, 116), STEEL, 0.42, -1.0, 5)
    f.rect((24, 24, 104, 104), STEEL, 0.34, 1.0, 4)
    f.chevrons((34, 30, 94, 98), GOLD, count=2, up=True, glow=0.25, thick=9)
    f.bolts(((18, 18), (110, 18), (18, 110), (110, 110)), 3, BRONZE)
    return f.rgba()


def quarry_side():
    """Industrial gantry quarry control & hydraulic unit side: heavy steel frame, ochre machinery casing, bottom
    hazard skirt, glowing telemetry readout, pressure gauge, and cooling intake louvers."""
    f = Face(561, STEEL, 7)
    f.rect((8, 8, 120, 102), GOLD, 0.42, 1.0, 4, grain=0.25)
    f.rect((12, 12, 116, 98), STEEL, 0.34, 1.0, 4)
    # Recessed yellow-trimmed telemetry & hydraulic service bay.
    f.rect((16, 18, 66, 60), GOLD, 0.50, 1.0, 3)
    f.screen((20, 22, 62, 56), AETHER, glow=0.72, style="bars")
    f.gauge((92, 40), 18, needle=0.68, glow=0.55)
    # Recessed radiator intake louvers across the lower panel.
    f.slots((18, 68, 110, 92), 4, False, DARK)
    f.hazard((8, 102, 120, 120), GOLD, DARK, 18, 0.62)
    f.bolts(((14, 14), (114, 14), (14, 96), (114, 96)), 3, BRONZE)
    return f.rgba()


def quarry_top():
    """Quarry top machinery deck: industrial steel tread plate inside a high-vis yellow safety rim with fan vent."""
    f = Face(562, GOLD, 8)
    f.rect((10, 10, 118, 118), STEEL, 0.34, -1.0, 4)
    # Embossed diamond tread bumps across the service deck.
    tread = (((XS + YS) % 16 < 3) & ((XS - YS) % 16 < 8)) | (((XS - YS) % 16 < 3) & ((XS + YS) % 16 < 8))
    f.fill(tread & (XS >= 14) & (XS < 114) & (YS >= 14) & (YS < 114), STEEL, 0.54, grain=0.08)
    f.fan((64, 64), 32, blades=6, tones=STEEL, inner=DARK)
    f.bolts(((18, 18), (110, 18), (18, 110), (110, 110)), 3, BRONZE)
    return f.rgba()


def quarry_truss():
    """Seamless tiling structural steel gantry box-girder & shoring stanchion with yellow-accented X-bracing."""
    f = Face(563, STEEL, 1)
    f.fill(np.ones((N, N), bool), DARK, 0.18, grain=0.14)
    # Seamless X-bracing diagonals wrapping exactly at period 128.
    d1 = np.abs(((XS - YS + 64) % N) - 64)
    d2 = np.abs(((XS + YS + 64) % N) - 64)
    brace = (d1 < 8) | (d2 < 8)
    brace_rim = ((d1 >= 6) & (d1 < 9)) | ((d2 >= 6) & (d2 < 9))
    f.fill(brace, GOLD, 0.48, grain=0.12)
    f.fill(brace_rim, DARK, 0.12, grain=0.06)
    # Heavy vertical side flanges with riveted gusset bands (wraps vertically cleanly).
    f.rect((0, 0, 22, N), STEEL, 0.44, 1.0, 4, outline=False)
    f.rect((N - 22, 0, N, N), STEEL, 0.44, 1.0, 4, outline=False)
    for y in (0, 64):
        f.rect((0, y, N, y + 10), STEEL, 0.48, 1.0, 2, outline=False)
    pts = tuple((x, y) for x in (11, N - 11) for y in range(16, N, 32))
    f.bolts(pts, 3, BRONZE)
    return f.rgba()
