"""The launcher's bay, drawn here with cairo: what the shader in cena/ puts together and lights by the hour.
A place of our own: a tropical bay with its hills, a bridge, a skyline and palms in front.

  cidade.png    the skyline: r how much of the sky it hides, g how light the wall is, b how near, a windows
  luzes.png     r when each window lights up, g the colour of its light, b the red lamps on the masts
  palmas.jpg    the palms in daylight, the two groups side by side
  palmas-a.png  their shapes

(assets/baia.jpg is the bay as the launcher draws it from these at 20:36, for where the card's OpenGL cannot.)

Run: python3 arte/baia.py assets   (needs cairocffi, numpy, opencv-python-headless)"""
import math, random, sys
import cairocffi as cairo, cv2, numpy as np

OUT = sys.argv[1]
OP = cairo.OPERATOR_OVER

def surface(w, h):
    s = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h)
    c = cairo.Context(s); c.set_antialias(cairo.ANTIALIAS_BEST)
    return s, c

def pixels(s, w, h):
    return np.frombuffer(s.get_data(), np.uint8).reshape(h, w, 4).copy()   # b g r a, premultiplied

# ---------------------------------------------------------------- the skyline
# One unit is the window's height. The picture goes from X0 (left) to X0 + SPAN, and TOP units up from the water.
CW, CH = 2560, 448
SPAN, TOP = 2.30, 0.4025
U = CW / SPAN
X0 = -2.20
rnd = random.Random(23)

shape_s, shape = surface(CW, CH)      # r shade, g depth, a cover
win_s, win = surface(CW, CH)          # r window
when_s, when = surface(CW, CH)        # r threshold, g hue, b mast lamp

def px(x): return (x - X0) * U
def py(y): return CH - y * U

class Wall:
    """The outline of a building, drawn on the three pictures."""
    def __init__(self, depth): self.depth = depth
    def draw(self, path, shade):
        path(shape); shape.set_source_rgba(shade, self.depth, 0, 1); shape.fill()
        path(win); win.set_source_rgba(0, 0, 0, 1); win.fill()
        path(when); when.set_source_rgba(0, 0, 0, 1); when.fill()

def box(x, y, w, h):
    def p(c): c.rectangle(px(x), py(y + h), w * U, h * U)
    return p
def poly(*pts):
    def p(c):
        c.move_to(px(pts[0][0]), py(pts[0][1]))
        for a, b in pts[1:]: c.line_to(px(a), py(b))
        c.close_path()
    return p

def window(x, y, w, h, thr, hue, k=1.0):
    win.rectangle(px(x), py(y + h), w * U, h * U); win.set_source_rgba(k, 0, 0, 1); win.fill()
    g = 1.6
    when.rectangle(px(x) - g, py(y + h) - g, w * U + 2 * g, h * U + 2 * g); when.set_source_rgba(thr, hue, 0, 1); when.fill()

def grid(x, y, w, h, kind, dens):
    """Windows over a wall: some never light, and each has its own hour."""
    u = 1 / U
    dx, dy, ww, wh = {'office': (6, 8, 4.0, 3.0), 'flat': (8, 10, 3.2, 4.6), 'fine': (4.6, 6.4, 2.4, 2.8), 'band': (11, 8, 9.4, 2.6)}[kind]
    n = int((w * U - 4) // dx); m = int((h * U - 4) // dy)
    if n < 1 or m < 1: return
    off = (w * U - n * dx + (dx - ww)) / 2
    hue0 = rnd.choice([.12, .2, .3, .3, .42, .62, .7])
    for j in range(m):
        row = rnd.random()                      # a whole floor at work
        for i in range(n):
            if rnd.random() > dens and row > .06: continue
            thr = min(.98, max(.06, rnd.random() ** .8 if row > .06 else rnd.uniform(.05, .4)))
            hue = min(.79, max(.02, hue0 + rnd.gauss(0, .09)))
            window(x + (off + i * dx) * u, y + h - ((j + 1) * dy) * u, ww * u, wh * u, thr, hue, rnd.uniform(.6, 1))

def mast(x, y, h, w=1.6, lamp=True):
    u = 1 / U
    p = poly((x - w * u, y), (x - .5 * u, y + h), (x + .5 * u, y + h), (x + w * u, y))
    p(shape); shape.set_source_rgba(.3, cur.depth, 0, 1); shape.fill()
    if lamp:
        when.arc(px(x), py(y + h), 2.6, 0, 7); when.set_source_rgba(0, 0, 1, 1); when.fill()

cur = None
def building(x, w, h, depth, kind=None, lit=True):
    global cur
    cur = b = Wall(depth); shade = rnd.uniform(.42, .92); u = 1 / U
    side = rnd.choice([.18, .24, .3]) * w; dark = .66
    def slab(x, y, w, h, s=shade):
        b.draw(box(x, y, w, h), s)
        sw = side * w / max(w, 1e-6) if w > .02 else 0
        if sw: b.draw(box(x + w - min(sw, w * .34), y, min(sw, w * .34), h), s * dark)
    kind = kind or rnd.choices(['slab', 'deco', 'slant', 'round', 'crown', 'taper', 'twin'], [5, 3, 2, 1.6, 2, 1.4, 1])[0]
    g = rnd.choice(['office', 'flat', 'fine', 'band', 'office']); dens = rnd.uniform(.34, .62) if lit else 0
    if kind == 'slab':
        slab(x, 0, w, h); slab(x + w * .2, h, w * rnd.uniform(.25, .5), rnd.uniform(3, 9) * u, shade * .8)
        if lit: grid(x, .012, w, h - .02, g, dens)
        if rnd.random() < .3 and h > .12: mast(x + w * .35, h, h * rnd.uniform(.12, .26))
    elif kind == 'deco':
        slab(x, 0, w, h * .72); slab(x + w * .14, h * .70, w * .72, h * .18); slab(x + w * .29, h * .86, w * .42, h * .14)
        if lit: grid(x, .012, w, h * .69, g, dens); grid(x + w * .14, h * .72, w * .72, h * .15, g, dens); grid(x + w * .29, h * .88, w * .42, h * .11, g, dens)
        mast(x + w * .5, h, h * rnd.uniform(.14, .30))
    elif kind == 'slant':
        d = rnd.choice([1, -1]); a, c = (h, h - w * .55) if d > 0 else (h - w * .55, h)
        b.draw(poly((x, 0), (x, c), (x + w, a), (x + w, 0)), shade)
        b.draw(poly((x + w * .74, 0), (x + w * .74, c + (a - c) * .74), (x + w, a), (x + w, 0)), shade * dark)
        if lit: grid(x, .012, w, h - w * .6 - .012, g, dens)
    elif kind == 'round':
        def p(c):
            r = w / 2; c.new_path(); c.arc(px(x + r), py(h - r), r * U, math.pi, 0); c.line_to(px(x + w), py(0)); c.line_to(px(x), py(0)); c.close_path()
        b.draw(p, shade)
        if lit: grid(x, .012, w, h - w * .55 - .012, g, dens)
    elif kind == 'crown':
        slab(x, 0, w, h * .92)
        b.draw(poly((x + w * .06, h * .92), (x + w * .2, h), (x + w * .8, h), (x + w * .94, h * .92)), shade * .85)
        if lit:
            grid(x, .012, w, h * .88, g, dens)
            window(x + w * .1, h * .925, w * .8, 2.2 * u, .05, rnd.choice([.3, .84, .95]), 1)
        if rnd.random() < .5: mast(x + w * .5, h, h * rnd.uniform(.1, .2))
    elif kind == 'taper':
        b.draw(poly((x, 0), (x + w * .16, h), (x + w * .84, h * .97), (x + w, 0)), shade)
        b.draw(poly((x + w * .74, 0), (x + w * .66, h * .975), (x + w * .84, h * .97), (x + w, 0)), shade * dark)
        if lit: grid(x + w * .17, .012, w * .66, h * .92, g, dens)
        mast(x + w * .5, h * .98, h * .12)
    else:
        k = w * .44; slab(x, 0, k, h); slab(x + w - k, 0, k, h * .93); slab(x, 0, w, h * .12)
        if lit: grid(x, h * .13, k, h * .84, g, dens); grid(x + w - k, h * .13, k, h * .77, g, dens)

def bump(x, *hills):
    return max(math.exp(-((x - m) / d) ** 2) * g for m, d, g in hills)

# The hills across the bay, the farthest thing there is: one steep, bare and round, as granite does.
def hill(points, depth, shade):
    p = poly(*points)
    p(shape); shape.set_source_rgba(shade, depth, 0, 1); shape.fill()
def ridge(x0, x1, f, depth, shade):
    n = 260; pts = [(x0, 0)] + [(x0 + (x1 - x0) * i / n, max(0, f(x0 + (x1 - x0) * i / n))) for i in range(n + 1)] + [(x1, 0)]
    hill(pts, depth, shade)
def rough(x, s): return .5 * math.sin(x * 31 + s) + .3 * math.sin(x * 73 + s * 2.1) + .2 * math.sin(x * 151 + s * 3.7)
def dome(x, m, w, h, k=2.6):                       # a granite dome: steep sides, a round head
    t = abs(x - m) / w
    return h * max(0, 1 - t ** k) ** .62 if t < 1 else 0
ridge(-2.2, .1, lambda x: .050 * bump(x, (-1.9, .5, 1), (-1.2, .3, .8), (-.6, .4, .55)) + .006 * rough(x, 1), .02, .55)
ridge(-1.75, -.9, lambda x: max(dome(x, -1.255, .085, .150), dome(x, -1.385, .13, .072, 2.2), .034 * bump(x, (-1.52, .16, 1), (-1.1, .12, .7))) + .0022 * rough(x, 4), .07, .5)
# The skyline at its three depths.
x = X0
while x < .1:
    w = rnd.uniform(.020, .042); k = bump(x, (-.46, .20, 1), (-.12, .16, .86), (-1.95, .22, .6), (-.8, .16, .32))
    building(x, w, .018 + .235 * k * rnd.uniform(.6, 1), .28, lit=k > .12); x += w * rnd.uniform(.8, 1.15)
x = X0
while x < .1:
    w = rnd.uniform(.026, .052); k = bump(x, (-.38, .15, 1), (-.02, .13, .82), (-1.98, .18, .75), (-.74, .12, .30))
    if k > .10: building(x, w, .02 + .30 * k * rnd.uniform(.55, 1), .55)
    x += w * rnd.uniform(.84, 1.25)

# The bridge: two pylons and their cables, from the hills to the city.
cur = Wall(.80); u = 1 / U
B0, B1, DECK = -1.72, -.60, .034
cur.draw(box(B0, DECK, B1 - B0, 5.2 * u), .62)
for k in range(int((B1 - B0) / .052)): cur.draw(box(B0 + .02 + k * .052, 0, 3.0 * u, DECK), .5)
for m, h in ((-1.02, .190), (-1.36, .190)):
    for s in (-1, 1):
        shape.set_line_width(1.0)
        for k in range(1, 12):
            shape.move_to(px(m), py(h - .006 - .0052 * k)); shape.line_to(px(m + s * (.014 + k * .0136)), py(DECK + 4 * u))
            shape.set_source_rgba(.75, .8, 0, .62); shape.stroke()
    cur.draw(poly((m - 5 * u, 0), (m - 1.8 * u, h), (m + 1.8 * u, h), (m + 5 * u, 0)), .8)
    cur.draw(box(m - 7 * u, DECK - 4 * u, 14 * u, 4 * u), .6)
    when.arc(px(m), py(h), 2.8, 0, 7); when.set_source_rgba(0, 0, 1, 1); when.fill()
x = B0 + .01
while x < B1:
    window(x, DECK + 11 * u, 2.4 * u, 2.4 * u, .05, .18, .85); shape.rectangle(px(x) + .8, py(DECK + 11 * u), .8, 6 * 1.0); shape.set_source_rgba(.5, .8, 0, .7); shape.fill(); x += .0262

# In front, along the water: hotels, low houses and trees.
x = X0
while x < .1:
    w = rnd.uniform(.028, .060); k = bump(x, (-.30, .12, .9), (.03, .12, 1), (-2.02, .16, .8), (-.55, .10, .42))
    h = .020 + .150 * k * rnd.uniform(.5, 1)
    if x < -.62 and x > -1.74: x += .05; continue
    building(x, w, h, 1.0, None if h > .06 else rnd.choice(['slab', 'crown', 'round']))
    if h < .10 and rnd.random() < .75:
        hue = rnd.choice([.84, .84, .95, .95, .3])
        for k in range(rnd.choice([1, 2, 2])): window(x + .003, h * (.86 - .22 * k), w - .006, 2.0 * u, .05, hue, 1)
        if rnd.random() < .5:                    # a sign on edge, taller than the house
            sx = x + w * rnd.choice([.02, .9]); cur.draw(box(sx - 1.5 * u, 0, 6.5 * u, h * 1.32), .3); window(sx, h * .62, 3.4 * u, h * .64, .05, rnd.choice([.84, .84, .95]), 1)
    x += w * rnd.uniform(.95, 1.3)
cur = Wall(1.0)
def tree_line(x0, x1, h, shade):
    x = x0
    while x < x1:
        r = rnd.uniform(.4, 1) * h
        for c, col in ((shape, (shade * rnd.uniform(.8, 1.1), 1, 0, 1)), (win, (0, 0, 0, 1)), (when, (0, 0, 0, 1))):
            c.save(); c.translate(px(x), py(r * .35)); c.scale(r * U * 1.25, r * U * .75); c.arc(0, 0, 1, 0, 7); c.restore(); c.set_source_rgba(*col); c.fill()
        x += r * rnd.uniform(.5, 1.5)
tree_line(X0, -1.70, .013, .24); tree_line(-.63, .1, .011, .24)
cur.draw(box(X0, 0, .5, 3 * u), .3); cur.draw(box(-.63, 0, .75, 3 * u), .3)

a = pixels(shape_s, CW, CH).astype(np.float32); cov = a[..., 3:4]; un = np.where(cov > 0, a[..., :3] * 255 / np.maximum(cov, 1), 0)
city = np.dstack([un[..., 0] * 0 + a[..., 3], un[..., 2], un[..., 1], pixels(win_s, CW, CH)[..., 2]])
# (The colours go on past the outline, so that nothing dark shows at its edge.)
def bleed(img, mask):
    img = img.astype(np.uint8); m = (mask > 200).astype(np.uint8); out = img.copy()
    for _ in range(6):
        d = cv2.dilate(out * m[..., None] if out.ndim == 3 else out * m, np.ones((3, 3), np.uint8)); grow = cv2.dilate(m, np.ones((3, 3), np.uint8))
        out = np.where((m == 0)[..., None] if out.ndim == 3 else (m == 0), d, out); m = grow
    return out
gb = bleed(city[..., 1:3], a[..., 3])
city = np.dstack([city[..., 0], gb[..., 0], gb[..., 1], city[..., 3]]).astype(np.uint8)
city[..., 1:3] = np.where(cv2.dilate(city[..., :1], np.ones((9, 9), np.uint8))[..., None] > 0, city[..., 1:3], 0)
city[..., 1:3] &= 0xfc
city[..., 3] &= 0xf0
t = pixels(when_s, CW, CH); lights = np.dstack([t[..., 2], t[..., 1], t[..., 0]]); lights &= 0xf8
cv2.imwrite(f'{OUT}/cidade.png', city[..., [2, 1, 0, 3]], [cv2.IMWRITE_PNG_COMPRESSION, 9])
cv2.imwrite(f'{OUT}/luzes.png', lights[..., ::-1], [cv2.IMWRITE_PNG_COMPRESSION, 9])

# ---------------------------------------------------------------- the palms, as they are at noon
PW, PH = 1760, 1200           # near ones on the left 1060 pixels, far ones on the rest
rnd = random.Random(7)

def bez(p, t):
    u = 1 - t; return tuple(u * u * a + 2 * u * t * b + t * t * d for a, b, d in zip(*p))
def mix(a, b, t): return tuple(x + (y - x) * t for x, y in zip(a, b))
DARK, MID, LIGHT, DRY = (.055, .13, .085), (.17, .36, .15), (.50, .68, .26), (.52, .43, .22)

def frond(c, x, y, ang, ln, droop, back, dry=0.0):
    """A leaf: its rib bends down, and its blades hang from it; those above are in the sun."""
    tip = (x + math.cos(ang) * ln, y + math.sin(ang) * ln + droop * ln)
    ctl = (x + math.cos(ang) * ln * .55, y + math.sin(ang) * ln * .75 - ln * .10)
    p = ((x, y), ctl, tip); n = 46
    base = mix(DARK, MID, .25 if back else .75)
    c.set_line_cap(cairo.LINE_CAP_ROUND)
    for side in (1, -1):
        for i in range(3, n):
            t = i / n; a, b = bez(p, t), bez(p, min(1, t + .02)); d = math.atan2(b[1] - a[1], b[0] - a[0])
            l = ln * .24 * math.sin(math.pi * min(1, t * .86 + .12)) ** .8 * rnd.uniform(.82, 1.08)
            e = d + side * (.95 - .45 * t)
            q = (a[0] + math.cos(e) * l, a[1] + math.sin(e) * l + l * .36); m = (a[0] + math.cos(e) * l * .5, a[1] + math.sin(e) * l * .5 + l * .05)
            w = ln * .0078; nx, ny = -math.sin(e) * w, math.cos(e) * w
            up = -math.sin(e)                                   # towards the light
            col = mix(base, LIGHT, max(0, .35 + .5 * up) * (.30 if back else .85) * rnd.uniform(.6, 1.1))
            col = mix(col, DRY, dry * rnd.uniform(.4, 1))
            c.move_to(a[0] - nx * .5, a[1] - ny * .5); c.curve_to(m[0] - nx, m[1] - ny, m[0], m[1], *q); c.curve_to(m[0] + nx, m[1] + ny, m[0], m[1], a[0] + nx * .5, a[1] + ny * .5)
            g = cairo.LinearGradient(a[0], a[1], *q); g.add_color_stop_rgba(0, *mix(col, DARK, .35)); g.add_color_stop_rgba(.6, *col); g.add_color_stop_rgba(1, *mix(col, LIGHT, .25))
            c.set_source(g); c.fill()
    c.set_line_width(max(1.5, ln * .011)); c.move_to(x, y)
    for i in range(1, 25): c.line_to(*bez(p, i / 24))
    c.set_source_rgba(*mix(mix(MID, LIGHT, .6), DRY, .35 + dry * .5)); c.stroke()

def palm(c, bx, by, h, lean, fr):
    top = (bx + lean * h, by - h); p = ((bx, by), (bx + lean * h * .12, by - h * .55), top); n = 74
    # Leaves behind the head, then the trunk, the coconuts, and the leaves before it.
    def leaves(count, back):
        for k in range(count):
            f = k / (count - 1); a = -math.pi * (-.12 + 1.24 * f) + rnd.uniform(-.09, .09); up = abs(math.sin(a))
            frond(c, top[0], top[1], a, h * rnd.uniform(.26, .36), .30 + .18 * (1 - up) + rnd.uniform(-.06, .08), back, .5 if (f < .06 or f > .94) else 0)
    leaves(fr - 2, True)
    edge = lambda t: h * (.026 - .0135 * t) * (1 + .5 * (1 - t) ** 10)
    for i in range(n):
        t0, t1 = i / n, (i + 1.15) / n; (x0, y0), (x1, y1) = bez(p, t0), bez(p, min(1, t1)); w0, w1 = edge(t0) * 1.03, edge(t1) * .95
        g = cairo.LinearGradient(x0 - w0, 0, x0 + w0, 0); k = rnd.uniform(.85, 1.1)
        for s, col in ((0, (.17, .13, .10)), (.45, (.40, .33, .25)), (.8, (.60, .52, .41)), (1, (.42, .35, .27))): g.add_color_stop_rgba(s, *(v * k for v in col))
        c.move_to(x0 - w0, y0); c.line_to(x1 - w1, y1); c.line_to(x1 + w1, y1); c.line_to(x0 + w0, y0); c.close_path(); c.set_source(g); c.fill()
        c.move_to(x0 - w0, y0); c.line_to(x0 + w0, y0 - h * .001); c.set_line_width(h * .0016); c.set_source_rgba(.14, .10, .08, .8); c.stroke()
    for k in range(6):
        a = k / 6 * 6.28; cx, cy = top[0] + math.cos(a) * h * .020, top[1] + h * .020 + math.sin(a) * h * .012; r = h * .0135
        g = cairo.RadialGradient(cx - r * .3, cy - r * .4, 0, cx, cy, r); g.add_color_stop_rgba(0, .62, .58, .26); g.add_color_stop_rgba(1, .20, .20, .08)
        c.arc(cx, cy, r, 0, 7); c.set_source(g); c.fill()
    leaves(fr, False)

s, c = surface(PW, PH)
palm(c, 735, PH + 40, 925, -.115, 12); palm(c, 930, PH + 40, 690, .05, 11)
c.save(); c.rectangle(1060, 0, PW - 1060, PH); c.set_operator(cairo.OPERATOR_CLEAR); c.fill(); c.restore()
c.save(); c.rectangle(1064, 0, PW - 1064, PH); c.clip()
palm(c, 1345, PH + 24, 640, -.06, 10); palm(c, 1486, PH + 24, 470, .08, 10); c.restore()
a = pixels(s, PW, PH).astype(np.float32); al = a[..., 3]; rgb = np.where(al[..., None] > 0, a[..., :3] * 255 / np.maximum(al[..., None], 1), 0)
# (Under the edges and between the leaves, the nearest leaf's colour: the picture is a JPEG, and its shape is apart.)
w = (al > 128).astype(np.float32); fill = rgb * w[..., None]; k = w.copy(); out = rgb.copy(); done = w > 0
for r in (3, 7, 17, 41, 101, 241):
    f = cv2.blur(fill, (r, r)); g = cv2.blur(k, (r, r)); ok = (~done) & (g > 1e-3); out[ok] = f[ok] / g[ok][:, None]; done |= ok
out[~done] = (30, 50, 35)
cv2.imwrite(f'{OUT}/palmas.jpg', np.clip(out, 0, 255).astype(np.uint8), [cv2.IMWRITE_JPEG_QUALITY, 84, cv2.IMWRITE_JPEG_PROGRESSIVE, 0])
shape8 = al.astype(np.uint8); cv2.imwrite(f'{OUT}/palmas-a.png', shape8 & 0xf0 | shape8 >> 4, [cv2.IMWRITE_PNG_COMPRESSION, 9])
