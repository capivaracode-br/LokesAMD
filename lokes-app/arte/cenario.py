"""The launcher's scenery: a night beach city of our own, drawn here with cairo. assets/cenario.jpg, and the palms in
front of it apart, so that the launcher moves them in the wind (their shapes alone, palmas-longe.png and
palmas-perto.png: white where a palm is).
Run: python3 arte/cenario.py assets   (needs cairocffi, numpy, opencv-python-headless)"""
import math, random, sys
import cairocffi as cairo, cv2, numpy as np

W, H = 1920, 1200
HZ = 800                      # the horizon
SUN = (1390, 640, 250)        # x, y, radius
rnd = random.Random(11)

def hexc(h, a=1.0):
    return (int(h[1:3], 16) / 255, int(h[3:5], 16) / 255, int(h[5:7], 16) / 255, a)

def layer():
    s = cairo.ImageSurface(cairo.FORMAT_ARGB32, W, H)
    return s, cairo.Context(s)

def arr(s):
    return np.frombuffer(s.get_data(), np.uint8).reshape(H, W, 4).copy()

def over(dst, src, k=1.0):
    """src (premultiplied BGRA) over dst (BGR)."""
    a = src[..., 3:4].astype(np.float32) / 255 * k
    return np.clip(dst * (1 - a) + src[..., :3].astype(np.float32) * k, 0, 255)

def soft(src, r):
    """a wide blur, at quarter size"""
    q = cv2.resize(src, (W // 4, H // 4), interpolation=cv2.INTER_AREA)
    q = cv2.GaussianBlur(q, (0, 0), r / 4)
    return cv2.resize(q, (W, H), interpolation=cv2.INTER_CUBIC)

def add(dst, src, k):
    return np.clip(dst + src[..., :3].astype(np.float32) * k, 0, 255)

def vgrad(c, y0, y1, stops, x=0, w=W):
    g = cairo.LinearGradient(0, y0, 0, y1)
    for t, col in stops: g.add_color_stop_rgba(t, *hexc(col))
    c.rectangle(x, y0, w, y1 - y0); c.set_source(g); c.fill()

# --- sky, stars, sea
s, c = layer()
vgrad(c, 0, HZ, [(0, '#0b0616'), (.34, '#1c0b36'), (.62, '#4a1259'), (.82, '#9a1f6f'), (.95, '#e2467a'), (1, '#ff7d5c')])
for _ in range(260):
    y = rnd.random() ** 1.7 * HZ * .62; r = rnd.choice([.6, .8, 1.0, 1.0, 1.5])
    c.arc(rnd.random() * W, y, r, 0, 7); c.set_source_rgba(1, .9, 1, rnd.uniform(.15, .75) * (1 - y / HZ)); c.fill()
vgrad(c, HZ, H, [(0, '#b9336f'), (.10, '#5a1552'), (.45, '#1f0a33'), (1, '#0b0616')])
img = arr(s)[..., :3].astype(np.float32)

# --- sun, cut by bands that widen downward
s, c = layer(); x, y, r = SUN
c.arc(x, y, r, 0, 7); c.clip()
vgrad(c, y - r, y + r, [(0, '#ffd36b'), (.38, '#ff8f4d'), (.68, '#ff4f86'), (1, '#c92a8f')], x - r, 2 * r)
c.set_operator(cairo.OPERATOR_CLEAR)
for i in range(9):
    yy = y - r * .42 + i * r * .115; c.rectangle(x - r, yy, 2 * r, 3 + i * 2.2); c.fill()
sun = arr(s)
img = add(img, soft(sun, 150), .62)
sky = img.copy(); img = add(img, soft(sun, 48), .30)
img = over(img, sun)

# --- thin clouds across the sun
s, c = layer()
for (cx, cy, w, a) in [(1180, 560, 420, .30), (1560, 610, 520, .26), (1330, 700, 640, .34), (900, 690, 420, .22), (1760, 470, 360, .2)]:
    for k in range(5):
        c.save(); c.translate(cx + rnd.uniform(-80, 80), cy + k * 5 - 10); c.scale(w * rnd.uniform(.3, .55), rnd.uniform(3, 7))
        c.arc(0, 0, 1, 0, 7); c.restore(); c.set_source_rgba(*hexc('#2a0d40', a)); c.fill()
img = over(img, cv2.GaussianBlur(arr(s), (0, 0), 5))

# --- the city, three depths; its windows lit
def tower(c, x, w, h, col, lit, dens, base=HZ):
    top = base - h; kind = rnd.random()
    c.set_source_rgba(*hexc(col))
    if kind < .22:                       # stepped
        c.rectangle(x, top + h * .16, w, h * .84); c.rectangle(x + w * .16, top + h * .06, w * .68, h); c.rectangle(x + w * .32, top, w * .36, h)
    elif kind < .36:                     # rounded head
        c.new_path(); c.arc(x + w / 2, top + w / 2, w / 2, math.pi, 0); c.line_to(x + w, base); c.line_to(x, base); c.close_path()
    elif kind < .48:                     # slanted
        c.move_to(x, top + w * .45); c.line_to(x + w, top); c.line_to(x + w, base); c.line_to(x, base); c.close_path()
    else:
        c.rectangle(x, top, w, h)
    c.fill()
    if rnd.random() < .26:
        c.rectangle(x + w / 2 - 1, top - h * .16, 2, h * .2); c.fill()
    if lit:
        st = rnd.choice([(7, 9, 3, 3.6), (8, 11, 3.4, 5), (6, 8, 2.6, 2.6)])
        yy = top + max(h * .18, w * .5)
        while yy < base - 10:
            xx = x + 5
            while xx < x + w - 6:
                if rnd.random() < dens:
                    c.rectangle(xx, yy, st[2], st[3]); c.set_source_rgba(*hexc(rnd.choice(lit), rnd.uniform(.35, .95))); c.fill()
                xx += st[0]
            yy += st[1]

def city(col, lit, hmin, hmax, wmin, wmax, dens, bump):
    s, c = layer(); x = -20
    while x < W:
        w = rnd.uniform(wmin, wmax); k = max(math.exp(-((x - m) / d) ** 2) * g for m, d, g in bump)
        tower(c, x, w, hmin + (hmax - hmin) * k * rnd.uniform(.6, 1), col, lit, dens); x += w * rnd.uniform(.86, 1.12)
    return arr(s)
far = city('#7a1c66', None, 30, 250, 34, 70, 0, [(1120, 260, 1), (1700, 240, .9), (560, 300, .55)])
mid = city('#3d1050', ['#ff9d6b', '#ff6fae', '#ffd9a0'], 34, 330, 40, 84, .16, [(1010, 200, .95), (1770, 190, 1), (420, 330, .5)])
near = city('#1a0829', ['#ffb36b', '#ff5fa8', '#48e4ff', '#ffe2b0'], 26, 190, 44, 96, .20, [(860, 260, .9), (1840, 170, 1), (240, 300, .7), (1400, 200, .35)])
for l in (far, mid, near):
    img = over(img, l)
glow = soft(np.where((mid[..., :3].max(-1, keepdims=True) > 110) | (near[..., :3].max(-1, keepdims=True) > 90), near + mid, 0).astype(np.uint8), 14)
img = add(img, glow, 1.1)

# --- the sea: the sky and city mirrored, broken into ripples, and the sun's path
mirror = img[:HZ][::-1][: H - HZ].copy(); mh, _ = mirror.shape[:2]
yy, xx = np.mgrid[0:mh, 0:W].astype(np.float32)
amp = 2 + yy / mh * 26
mirror = cv2.remap(mirror, xx + np.sin(yy * .55 + np.sin(xx * .012) * 2) * amp, np.clip(yy * 1.35 + np.sin(yy * .9 + xx * .01) * amp * .25, 0, mh - 1), cv2.INTER_LINEAR, borderMode=cv2.BORDER_REFLECT)
fade = (1 - yy / mh)[..., None] ** 1.4 * .62
img[HZ:] = img[HZ:] * (1 - fade) + mirror * fade
s, c = layer()
for i in range(150):
    t = rnd.random() ** 1.5; y = HZ + 5 + t * (H - HZ); w = rnd.uniform(10, 60) * (1 + 2.2 * t); x = SUN[0] + rnd.gauss(0, 60 + 190 * t)
    c.rectangle(x - w / 2, y, w, 1.2 + 2.6 * t); c.set_source_rgba(*hexc(rnd.choice(['#ff8f6b', '#ff5f97', '#ffc07a']), rnd.uniform(.12, .55) * (1 - t * .6))); c.fill()
img = over(img, cv2.GaussianBlur(arr(s), (0, 0), 1.1))
s, c = layer(); vgrad(c, HZ - 26, HZ + 14, [(0, '#ff6a7a'), (1, '#ff6a7a')]); line = arr(s)
img = add(img, soft(line, 24), .16)

# --- palms in front
def bez(p, t):
    u = 1 - t; return tuple(u*u*a + 2*u*t*b + t*t*d for a, b, d in zip(*p))
def frond(c, x, y, ang, ln, droop, col):
    tip = (x + math.cos(ang) * ln, y + math.sin(ang) * ln + droop * ln)
    ctl = (x + math.cos(ang) * ln * .55, y + math.sin(ang) * ln * .75 - ln * .10)
    p = ((x, y), ctl, tip); c.set_source_rgba(*hexc(col)); n = 34
    c.set_line_cap(cairo.LINE_CAP_ROUND); c.set_line_width(max(1.4, ln * .012)); c.move_to(x, y)
    for i in range(1, 25): c.line_to(*bez(p, i / 24))
    c.stroke()
    for i in range(3, n):
        t = i / n; a, b = bez(p, t), bez(p, min(1, t + .02)); d = math.atan2(b[1] - a[1], b[0] - a[0])
        l = ln * .23 * math.sin(math.pi * min(1, t * .86 + .12)) ** .8 * rnd.uniform(.85, 1.08)
        for side in (1, -1):
            e = d + side * (.95 - .45 * t) ; q = (a[0] + math.cos(e) * l, a[1] + math.sin(e) * l + l * .34)
            m = (a[0] + math.cos(e) * l * .5, a[1] + math.sin(e) * l * .5 + l * .06); w = ln * .0085
            nx, ny = -math.sin(e) * w, math.cos(e) * w
            c.move_to(a[0] - nx * .5, a[1] - ny * .5); c.curve_to(m[0] - nx, m[1] - ny, m[0], m[1], *q); c.curve_to(m[0] + nx, m[1] + ny, m[0], m[1], a[0] + nx * .5, a[1] + ny * .5); c.fill()
def palm(c, bx, by, h, lean, col, fr=9):
    top = (bx + lean * h, by - h); p = ((bx, by), (bx + lean * h * .12, by - h * .55), top); n = 60
    L, R = [], []
    for i in range(n + 1):
        t = i / n; x, y = bez(p, t); w = h * (.030 - .017 * t) * (1 + .10 * ((i % 3) == 0)) + (h * .022 * (1 - t) ** 9)
        L.append((x - w, y)); R.append((x + w, y))
    c.set_source_rgba(*hexc(col)); c.move_to(*L[0])
    for q in L[1:] + R[::-1]: c.line_to(*q)
    c.close_path(); c.fill()
    for k in range(4): c.arc(top[0] + (k - 1.5) * h * .016, top[1] + h * .022, h * .014, 0, 7); c.fill()
    for k in range(fr):
        f = k / (fr - 1); a = -math.pi * (-.10 + 1.20 * f) + rnd.uniform(-.09, .09); up = abs(math.sin(a))
        frond(c, top[0], top[1], a, h * rnd.uniform(.27, .36), .30 + .16 * (1 - up) + rnd.uniform(-.06, .08), col)
s, c = layer()
palm(c, 1085, H + 20, 520, -.06, '#170826'); palm(c, 1190, H + 20, 390, .08, '#170826')
far = arr(s)
s, c = layer()
palm(c, 1660, H + 40, 960, -.10, '#0a0412', 11); palm(c, 1840, H + 40, 700, .05, '#0a0412', 11)
near = arr(s)
s, c = layer()
c.move_to(0, H)                          # the shore
for i in range(0, 41): c.line_to(W * i / 40, H - 46 - 26 * math.sin(i * .31) - 34 * (i / 40) ** 2)
c.line_to(W, H); c.close_path(); c.set_source_rgba(*hexc('#0a0412')); c.fill()
front = arr(s); img = over(img, front)

# --- grain against banding, then out
g = np.random.default_rng(3).normal(0, 1.5, (H, W, 1)); img = np.clip(img + g, 0, 255).astype(np.uint8)
for name, palms in (('palmas-longe', far), ('palmas-perto', near)):
    cv2.imwrite(f'{sys.argv[1]}/{name}.png', palms[..., 3] & 0xf0 | palms[..., 3] >> 4, [cv2.IMWRITE_PNG_COMPRESSION, 9])
cv2.imwrite(f'{sys.argv[1]}/cenario.jpg', img, [cv2.IMWRITE_JPEG_QUALITY, 86, cv2.IMWRITE_JPEG_PROGRESSIVE, 0])
