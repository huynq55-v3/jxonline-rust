"""Goods and small things of Chu Tiên Trấn, as own models: herb racks, the weapon rack, sacks, wine jars, tubs, brooms, potted plants, barrels and lamps. No pixel of the original art is used.
From the original files come only where the parts stand on the picture, the size of the frames, and the mean colour and contrast.
  blender -b --factory-startup --python-exit-code 1 -P qi-wu.py -- OUT_FOLDER RESOURCE_ID [samples]"""
import sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'lib')); sys.path.insert(0, str(Path(__file__).resolve().parent))
from props import *

S = Sheet(); g, R = S.g, S.R; RID = S.rid; rgb = lambda *c: np.array(c, float); circle = np.linspace(0, TAU, 33)
RED, WINE, BLACK, STEEL, BRASS = rgb(.27, .040, .034), rgb(.105, .028, .020), rgb(.080, .055, .046), rgb(.33, .36, .38), rgb(.36, .21, .06)


def turned(ox, oy, cx, foot, rows, col, mat, rough=.3, n=(48, 60), tint=.8):   # rows: (radius, line on the picture) from the foot up
    rows = [(r, (foot - y) / .8660254) for r, y in rows]
    pot(g, at(ox + cx, oy + foot, 0), rows, col, mat, lambda u, v, P: (rough * (lumps(P, 1.6, 3) - .5), np.clip(1 - tint / 2 + tint * lumps(P, 2.6, 5) + .25 * tint * (lumps(P, 1.1, 6) - .5), .2, 1.9)), n)


def jar(ox, oy, x, low, r, tall, body, cloth=RED, mat='glaze', z=.3):
    """A wine jar. (x, low): the lowest point on the picture; r: half width; tall: its height on the picture; its mouth is covered with cloth."""
    H = (tall - r * .62) / .8660254; p = at(ox + x, oy + low - r * .32, z); q = lambda *a: [(r * x, H * y) for x, y in a]; s = R.uniform(0, 9)
    pot(g, p, q((.55, 0), (.80, .10), (.98, .30), (1., .48), (.86, .62), (.58, .71), (.50, .75), (.1, .75)), body, mat, lambda u, v, P: (.15 * (lumps(P, 1.4, 3) - .5), .65 + .7 * lumps(P, 2.2, 4)), (44, 40))
    fold = lambda u, a, k: a * (np.sin(u * TAU * 7 + s) * .5 + np.sin(u * TAU * 3 + 2 * s)) * k; C = lambda u, v: np.clip(.9 + .13 * np.sin(u * TAU * 7 + s) + .25 * v, .3, 1.6)
    pot(g, p, q((.50, .74), (.52, .785), (.70, .84), (.74, .92), (.60, .98), (.05, 1.0)), cloth * 1.1, 'cloth', lambda u, v, P: (fold(u, .05 * r, 1 - v), C(u, v)), (60, 26))
    pot(g, p, q((.52, .785), (.62, .765), (.80, .72), (1.0, .65)), cloth, 'cloth', lambda u, v, P: (fold(u, .14 * r, v), C(u, 1 - v)), (60, 18)); tie(g, p + (0, 0, H * .785), (0, 0, 1), r * .57, CORD * .5, 2, .4)


def planks(cx, count, hoops=()):     # the relief of a vessel of wooden staves around a point
    def f(u, v, P): i = u * count; e = np.minimum(i % 1, 1 - i % 1); k = lumps(np.stack([np.floor(i) * 3.1 + cx, 0 * v, 0 * v], -1), 1, 5); w = lumps(np.stack([i * 5, v * 3 + np.floor(i) * 7, 0 * v], -1), 1, 6); return -.3 * smooth(e, .12, .02) + .3 * (w - .5), (.45 + .6 * k + .5 * w) * (1 - .5 * smooth(e, .10, .02))
    return f


def bucket(ox, oy, x, top, low, r, rope=1, col=rgb(.150, .078, .048)):
    H = (low - r * .45 - top) / .8660254; p = at(ox + x, oy + low - r * .45, .3); pot(g, p, [(r * .82, 0), (r * .9, H * .4), (r, H), (r * .90, H + .2), (r * .84, H - 1), (r * .74, 2.2), (.2, 2)], col, 'timber', planks(x, 17), (110, 60))
    for h in (.22, .62, .90): c = r * (.84 + .16 * h) + .35; g_tube(g, 'cord', p + np.stack([np.cos(circle) * c, np.sin(circle) * c, 0 * circle + H * h + .2 * np.sin(circle * 3)], -1), .55, CORD * .55 * R.uniform(.7, 1.2), 6)
    if rope: a = R.uniform(-.4, .5); d = rgb(math.cos(a), math.sin(a), 0); line(g, [p + d * r + (0, 0, H * .9), p + d * r * .3 + (0, 0, H + 3.2), p - d * r * .4 + (0, 0, H + 2.6), p - d * r + (0, 0, H * .9)], .6, CORD * .7); line(g, [p + rope * d * r + (0, 0, H * .9), p + rope * d * (r + 3) + (0, -2, H * .3), p + rope * d * (r + 4) + (0, -4, .8), p + rope * d * (r + 1) + (0, -9, .8)], .5, CORD * .7)


def pile(p, r, h, n, cols, size=1.4, mat='leaf'):               # dried herbs on a tray: p(s, t, d) on the tray
    for _ in range(n):
        a, q = R.uniform(0, TAU), math.sqrt(R.random()) * .85; c = cols[R.integers(len(cols))] * R.uniform(.5, 1.6); d = R.normal(0, 1, 3) * (1, 1, .5); hgt = h * (1 - q * q) + R.uniform(0, .8); A = p(q * math.cos(a), q * math.sin(a), hgt)
        if mat == 'leaf': blades(g, A, d + (0, 0, .4), R.uniform(2, 4.5) * size, R.uniform(.8, 1.6) * size, c, .2, (0, -.6, .8), 'leaf', 4, 1.3)
        else: line(g, [A - unit(d) * size * 1.4, A + (0, 0, .3), A + unit(d) * size * 1.4], .7 * size * .7, c, 'timber', 6, 5)


# ---- racks
def lean(ox, oy):               # a leaning rack with herbs in trays
    p = lambda x, y, z=0.: at(ox + x, oy + y, z); LIGHT = rgb(.200, .140, .092); TL, TR, BR, BL = (p(*q) for q in ((11, 38, 40), (87, 1, 40), (95, 40, 3), (22, 74, 3))); f = lambda s, t, d=0.: TL * (1 - s) * (1 - t) + TR * s * (1 - t) + BR * s * t + BL * (1 - s) * t + unit(np.cross(TR - TL, BL - TL)) * d * SG
    SG = 1.; n = unit(np.cross(TR - TL, BL - TL)); SG = np.sign(n @ rgb(0, -.5, .8)) or 1.
    for t in np.linspace(.04, .96, 15): bar(g, f(-.01, t, -1.2), f(1.01, t + R.normal(0, .006), -1.2), (1.0, .8), rgb(.075, .056, .040) * R.uniform(.6, 1.5), bend=.35, pw=.6, nu=10)
    for t, k in ((0, 1.), (.50, 1.5), (.98, 1.25)): bar(g, f(-.03, t, .8), f(1.03, t, .8), 1.45, LIGHT * k, bend=.4, grain=1.5)
    for q0, q1 in (((11, 36, 42), (22, 75, 2)), ((11, 37, 40), (3, 67, 2)), ((87, 0, 41), (96, 40, 2)), ((12, 66, 5), (3, 66, 3))): bar(g, p(*q0), p(*q1), 1.5, LIGHT * R.uniform(.7, 1.2), bend=.4, grain=1.5)
    for i in range(6): t = i / 5; bar(g, p(3 + 18 * t * .9 + 1, 66 + 8 * t, 1.5), p(14 + 10 * t, 61 + 8 * t, 1.5), (1.5, .8), LIGHT * R.uniform(.6, 1.2), bend=.3, pw=.4, nu=10)
    G, B, C, D = rgb(.13, .15, .045), rgb(.22, .125, .06), rgb(.25, .15, .095), rgb(.17, .085, .04)
    for x, y, r, herb, how in ((33, 39, 7.2, (B, D), 'timber'), (49, 30, 7.2, (G, G * 1.4), 'leaf'), (72, 19, 7.6, (B, D), 'timber'), (28, 63, 7.6, (G, B), 'leaf'), (43, 53, 9.8, (C, C * .8, B), 'timber'), (60, 44, 9.6, (B, D), 'timber'), (79, 33, 10.2, (B * 1.2, D), 'timber')):
        z = 12 + (62 - y - (x - 28) * -.5) * 0 + 24; q = tray(g, p(x, y, z), p(x + r * .94, y - r * .30, z + r * .30), p(x + r * .10, y + r * 1.02, z - r * .55), .95, LIGHT * 1.15, rgb(.20, .13, .08), 12, sag=.12); pile(q, r, 1.1, int(r * r * 1.5), herb, .9, how)


def tiers(ox, oy):              # three round shelves with herbs
    p = lambda x, y, z=0.: at(ox + x, oy + y, z); W = rgb(.105, .080, .064); zz = (8, 31, 53)
    for x, y in ((3, 47), (33, 47), (18, 55), (18, 40)): bar(g, p(x, y + .5, 0), p(x, y - 45, 52), 1.45 if y != 40 else 1.2, W * R.uniform(.8, 1.2), bend=.3, pw=.5, grain=1.4)
    for i, z in enumerate(zz):
        y = 47 + 6.9 - z * .866; c = p(18, y, z); L = [p(18 + 15.3 * a, y + 8.2 * b, z) for a, b in ((1, 0), (0, 1), (-1, 0), (0, -1))]
        for a, b in zip(L, L[1:] + L[:1]): m = (a + b) / 2 + (0, 0, -1.4); line(g, [a, m, b], 1.15, W * 1.3, 'timber', 8, 10)
        q = tray(g, c + (0, 0, 1), p(18 + 15, y, z + 1), p(18, y + 7.6, z + 1), .9, W * 1.6, W * 2.2, 14, sag=.22); pile(q, 14, 4.0, 260, ((rgb(.035, .15, .035), rgb(.02, .085, .025)) if i == 1 else (rgb(.15, .15, .012), rgb(.075, .085, .012), rgb(.05, .06, .015)) if i == 2 else (rgb(.08, .09, .015), rgb(.03, .10, .03), rgb(.09, .06, .03))), 1.0)


def arms(ox, oy):               # the weapon rack
    p = lambda x, y, z=0.: at(ox + x, oy + y, z); W = rgb(.235, .115, .048); d = unit(p(92, 141) - p(5, 98)); side = unit(np.cross((0, 0, 1.), d)); side *= np.sign(-side[1])
    grainy = dict(pw=.22, grain=1.8, bend=.05)
    bar(g, p(10, 103, 4), p(94, 144.5, 4), (3.4, 3.2), W, **grainy); bar(g, p(8, 82, 27), p(94, 122.5, 27), (5.2, 3.6), W * 1.05, **grainy); bar(g, p(8, 78, 31), p(94, 118.5, 31), (5.6, 1.1), W * .75, **grainy); bar(g, p(10, 95, 12) - side * 5, p(92, 136, 12) - side * 5, (.8, 9), W * .10, pw=.3)
    for x, y, t in ((9, 101, 34), (100, 142, 27)): bar(g, p(x, y - 1, 0), p(x, y - 1 - t * .866, t), (8.2, 5.2), W * .95, ref=d, **grainy); bar(g, p(x - 9, y - t * .866 - 3 + 4.5, t + 1), p(x + 9, y - t * .866 - 3 - 4.5, t + 1), (6.5 if x < 50 else 4.5, 2.6), W * 1.3, **grainy)
    SH = rgb(.175, .125, .118); F = lambda x, foot: (lambda dx, y: p(x + dx, y, max(0, (foot - y) / .866)))
    def shaft(x, top, foot, r=1.35): f = F(x, foot); bar(g, f(0, foot), f(0, top), r, SH, bend=.05, grain=.25, nu=14); return f
    def tassel(f, y0, y1): n = 110; a = R.uniform(0, TAU, n); P = f(0, y0) + np.stack([np.cos(a), np.sin(a), 0 * a], -1); D = np.stack([np.cos(a) * .15 - .06, np.sin(a) * .15, 0 * a - 1], -1); blades(g, P, D, (y1 - y0) / .8 * R.uniform(.6, 1.05, n), 1.1, rgb(.46, .11, .065) * R.uniform(.5, 1.5, (n, 1)) * (1, R.uniform(.7, 1.6), 1), 0, (0, -1, .4), 'cloth', 5, 1.2)
    ball = lambda f, y, r, c=BRASS: hull(g, f(0, y), r, c, 'iron')
    f = shaft(22, 14, 100); plate(g, [f(-1.4, 14), f(-1.5, 9), f(0, 1), f(1.5, 9), f(1.4, 14)], (f(0, 14), f(0, 2)), 1.2, STEEL); ball(f, 14.5, (2, 2, 1.3)); tassel(f, 15, 28)
    f = shaft(34, 28, 106); plate(g, [f(-1.6, 28), f(-2.6, 20), f(-4.6, 9), f(-3, 11), f(-1.7, 12), f(0, 5), f(1.7, 12), f(3.4, 11.5), f(4.8, 12), f(3, 19), f(1.6, 28)], (f(0, 28), f(0, 7)), 1.5, STEEL); ball(f, 29.5, (3, 3, 1.4)); ball(f, 32, (2, 2, 1.8), rgb(.03, .08, .05))
    f = shaft(47, 37, 113, 1.5); plate(g, [f(-2, 37), f(-2.6, 24), f(-2.4, 11), f(0, 9), f(4.2, 6), f(2.6, 12), f(2.5, 18), f(5.4, 17.5), f(2.8, 21), f(2.4, 30), f(1.7, 37)], (f(-1.2, 36), f(0, 12)), 1.4, STEEL); ball(f, 38.5, (3, 3, 1.7)); ball(f, 41, (2, 2, 1.6), rgb(.03, .08, .05))
    f = shaft(61, 24, 118); plate(g, [f(-1.2, 24), f(-1.3, 19), f(0, 14.5), f(1.3, 19), f(1.2, 24)], (f(0, 24), f(0, 15)), 1, STEEL * 1.2)
    for s in (-1, 1): line(g, [f(0, 25), f(3.4 * s, 25), f(4.2 * s, 30), f(3.6 * s, 34), f(0, 34)], .8, STEEL * 1.2, 'iron', 7); line(g, [f(3.4 * s, 25), f(6.8 * s, 22.5)], .7, STEEL * 1.3, 'iron', 6); line(g, [f(3.8 * s, 34), f(6 * s, 35.5)], .7, STEEL * 1.3, 'iron', 6)
    tassel(f, 37, 51); f = shaft(73, 48, 125, 1.5); hull(g, f(0, 42), (7, 6, 6.2), rgb(.24, .135, .06), 'iron', (40, 28)); plate(g, [f(-1, 37), f(0, 32.5), f(1, 37)], (f(0, 37), f(0, 33)), .9, STEEL); ball(f, 49.5, (1.9, 1.9, 1.6))
    f = shaft(85, 47, 131); t = np.linspace(0, 1, 90); a = t * TAU * 6; X = np.array([f(1.5 * math.cos(q) * (1 - .75 * u), 45 - 28 * u) + rgb(0, 1.5 * math.sin(q), 0) for q, u in zip(a, t)]); g_tube(g, 'iron', X, .62, STEEL, 6); turned(ox, oy, 85, 131, [(1.6, 52), (2.2, 50.5), (2.1, 46), (1.2, 44.5), (.1, 44.4)], rgb(.07, .05, .045), 'iron', n=(20, 20))
    f = shaft(97, 47, 122, 1.8); plate(g, [f(-3.6, 48), f(-1.2, 47.5), f(-1.2, 59), f(-3.6, 60)], (f(-2, 50), f(-2, 58)), 1.6, STEEL * .16); plate(g, [f(-1.4, 50), f(2.2, 51), f(5.2, 46), f(7.2, 51), f(7.6, 60), f(6.6, 66), f(4.6, 70), f(2.4, 64), f(-1.4, 61)], (f(0, 55), f(3.5, 57)), 1.7, STEEL)


# ---- sacks and trays on the ground
def sack(ox, oy, corners, z=2., puff=2.2, col=rgb(.300, .215, .150), ribs=0, sel=0):
    n, m = 60, 46; s, t = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, m)); a, b, c, d = (rgb(*q) for q in corners); w = lambda k, q: (lumps(np.stack([q * 5 + 11 * k, 0 * q + z, 0 * q], -1), 1, 7) - .5) * 5; s2, t2 = s, t
    X = (a * ((1 - s2) * (1 - t2))[..., None] + b * (s2 * (1 - t2))[..., None] + c * (s2 * t2)[..., None] + d * ((1 - s2) * t2)[..., None]); e = np.minimum(np.minimum(s, 1 - s), np.minimum(t, 1 - t)); X[..., 0] += w(1, t) * np.abs(2 * s - 1) + w(2, s) * .4; X[..., 1] += w(3, s) * np.abs(2 * t - 1) * .8; W = lumps(np.stack([X[..., 0] / 9, X[..., 1] / 5, 0 * s + z], -1), 1, 9); fine = np.sin(s * 150) * np.sin(t * 110); H = puff * np.clip(e / .10, 0, 1) ** .5 * (.45 + 1.0 * W) + .12 * fine + (.55 * np.sin(s * TAU * ribs) if ribs else 0) * np.clip(e / .05, 0, 1)
    P = at(ox + X[..., 0], oy + X[..., 1], z) + np.stack([0 * H, 0 * H, H], -1); K = np.clip(.55 + .8 * W + .12 * fine + (.25 * np.sin(s * TAU * ribs) if ribs else 0), .2, 1.7) * (.55 + .45 * np.clip(e / .035, 0, 1)); C = col * K[..., None]; F = [(i * n + j, i * n + j + 1, (i + 1) * n + j + 1, (i + 1) * n + j) for i in range(m - 1) for j in range(n - 1)]; g.add('cloth', P.reshape(-1, 3), F, C.reshape(-1, 3), True, True)


SACKS = [dict(cloth=[((22, 27), (50, 20), (64, 39), (37, 45), 1.5, 0), ((56, 32), (76, 21), (91, 26), (70, 36), 1.5, 0), ((47, 15), (72, 9), (79, 28), (46, 31), 5, 0)], trays=[(40, 21.5, 10, 0, 0, 10, 13, 8), (60, 11, 10, 0, 0, 4.8, 12, 0)], jars=[(15, 36, 6, 15.5, 1), (6.5, 41, 5.8, 13.5, 0)]),
         dict(cloth=[((0, 22), (13, 13), (38, 24), (22, 31), 1.5, 0), ((25, 30), (62, 18), (80, 34), (40, 45), 1.5, 15), ((40, 6), (56, 2), (63, 16), (50, 20), 1.5, 9), ((6, 9), (38, 6), (51, 22), (18, 29), 5, 13)], trays=[(33, 6, 12, 0, 0, 5.6, 12, 0), (52, 19, 9.5, 5.5, -5.5, 7, 12, 5)], jars=[(48, 53, 7, 19, 1), (60, 56, 6.6, 15, 0)]),
         dict(cloth=[((0, 26), (20, 15), (58, 31), (38, 43), 1.5, 0), ((46, 12), (62, 7), (84, 24), (54, 33), 1.5, 0), ((14, 8), (47, 5), (64, 28), (29, 33), 5, 0)], trays=[(37, 11, 12, 0, 0, 8, 13, 1), (59, 4.5, 11.5, 4, -1.5, 2.6, 12, 0)], jars=[(87, 25, 7, 19, 1), (97.5, 18, 6.6, 15.5, 0)])]


def sacks(ox, oy, q):
    for a, b, c, d, z, ribs in q['cloth']: sack(ox, oy, (a, b, c, d), z, 2.4, rgb(.300, .215, .150) * R.uniform(.85, 1.1), ribs)
    for x, y, ax, ay, bx, by, z, dz in q['trays']: C = at(ox + x, oy + y, z); f = tray(g, C, at(ox + x + ax, oy + y + ay, z), at(ox + x + bx, oy + y + by, z - dz), 1.15, rgb(.40, .29, .20), rgb(.33, .235, .155), 14, sag=.15)
    for x, low, r, tall, lid in q['jars']:
        H = (tall - r * .6) / .866; p = at(ox + x, oy + low - r * .32, .3); top = .70 if lid else .86; pot(g, p, [(r * .5, 0), (r * .8, H * .1), (r, H * .36), (r * .92, H * .55), (r * .6, H * top), (r * .4, H * (top + .04)), (.1, H * (top + .04))], WINE * (.6, .7, .8), 'glaze', None, (36, 30))
        if lid: pot(g, p, [(r * .62, H * .66), (r * .74, H * .72), (r * .70, H * .82), (r * .72, H * .90), (r * .5, H * .97), (.1, H)], rgb(.30, .27, .235), 'clay', lambda u, v, P: (.2 * (lumps(P, 1.2, 3) - .5), .5 + lumps(P, 1.8, 4)), (36, 26))
        else: hull(g, p + (0, 0, H * .93), (r * .36, r * .36, r * .22), WINE, 'glaze')


def barrel(A, B, r, col=rgb(.150, .115, .090), end=1):         # a barrel along A to B, in the world; B is the near end
    A, B = np.asarray(A, float), np.asarray(B, float); T = unit(B - A); a = unit(np.cross(T, (0, 0, 1.) if abs(T[2]) < .9 else (0, 1., 0))); b = np.cross(a, T); L = np.linalg.norm(B - A); f = lambda t: .70 + .30 * (1 - (2 * t - 1) ** 2) ** .9; t = np.linspace(0, 1, 26); s = R.uniform(0, 90); v0 = np.concatenate([[0, .001], t, [.999, .985, .985, .985, .985, .985]]); rr = np.concatenate([[.02, f(0) * .9], f(t), [f(1) * .88, f(1) * .84, .5, .3, .12, .02]])
    def rel(u, v, P): i = u * 19; e = np.minimum(i % 1, 1 - i % 1); k = lumps(np.stack([np.floor(i) * 3.1 + s, 0 * v, 0 * v], -1), 1, 5); w = lumps(np.stack([i * 5, v * 4 + np.floor(i) * 7, 0 * v + s], -1), 1, 6); side = (v > .05) & (v < .92); m = lumps(P, 6, 9); C = (P - B) @ T > -1.2; rad = (P - B) @ a; e2 = np.abs((rad / 4.2) % 1 - .5); return np.where(side, -.25 * smooth(e, .09, .02) + .3 * (w - .5), 0), np.where(side, (.50 + .55 * k + .45 * w) * (1 - .45 * smooth(e, .09, .02)) * (.55 + .9 * m), .75 * (.5 + .9 * lumps(np.stack([rad * 1.2, (P @ b) / 7, 0 * v], -1), 1, 3)) * (1 - .6 * smooth(e2, .42, .5)))
    skin(g, 'timber', [(A + (B - A) * x, a * r * max(q, .02), b * r * max(q, .02)) for x, q in zip(v0, rr)], col, rel, (120, 110))
    for h, w in ((.03, .5), (.41, .8), (.60, .8), (.97, .5)): q = r * f(h) + .35; c = circle; P = A + (B - A) * h; [g_tube(g, 'iron', P + T * dx + (np.cos(c)[:, None] * a + np.sin(c)[:, None] * b) * q, .55, rgb(.040, .034, .030) * R.uniform(.8, 1.4), 6) for dx in (-w * .7, w * .7)]


# ---- plants in pots
def planter(ox, oy, x, rim, low, r, col):
    H = (low - rim - r * .32) / .866; p = at(ox + x, oy + low - r * .36, .3); wave = lambda u: np.sin(u * TAU * 10); pot(g, p, [(r * .72, 0), (r * .84, H * .15), (r * .88, H * .5), (r * .80, H * .75), (r * .98, H * .95), (r * 1.10, H), (r * .98, H + .4), (r * .8, H - 1.2), (.1, H - 1.4)], col, 'glaze', lambda u, v, P: (np.where((v > .55) & (v < .88), .6 * wave(u), 0), np.clip(.5 + .9 * lumps(P, 1.7, 4) + np.where(v > .85, -.35, 0), .2, 1.7)), (80, 70))
    pot(g, p + (0, 0, H - 1.2), [(r * .82, 0), (r * .5, .8), (.1, 1.3)], rgb(.10, .055, .035), 'clay', lambda u, v, P: (.5 * (lumps(P, 1.2, 3) - .5), .4 + 1.1 * lumps(P, 1.4, 4)), (40, 14)); return p + (0, 0, H - 1)


def bush(ox, oy, x, foot, x0, x1, top, low, soil, n, size):     # a small cone tree of fine leaves
    f = lambda X, Y, D=0.: at(ox + X, oy + Y, max(1, (foot - Y) / .866)) + rgb(0, D, 0); line(g, [soil, f(x, low), f(x, (top + low) / 2), f(x, top + 3)], np.linspace(1.3, .4, 20), rgb(.10, .07, .045), 'timber', 7, 20); P, D, C = [], [], []
    for _ in range(int(n)):
        t = R.beta(1.5, 1.25); y = top + (low - top) * t; w = (.08 + .92 * min(1, t / .72) ** .85) * (1 if t < .75 else 1 - (t - .75) * 1.1); cx, half = x + ((x0 + x1) / 2 - x) * t, (x1 - x0) / 2; a = R.uniform(0, TAU); q = R.random() ** .45; L = f(cx + half * w * q * math.cos(a), y + 2.4 * q, half * w * q * math.sin(a)); k = 7; P.append(L + R.normal(0, 1.7 * size, (k, 3))); D.append(R.normal(0, .7, (k, 3)) + (math.cos(a) * .8, math.sin(a) * .8, .5)); C.append(np.tile(rgb(.046, .100, .006) * (.40 + .9 * q) * R.uniform(.6, 1.5) * (R.uniform(.8, 1.35), 1, 1), (k, 1)))
        if R.random() < .15: line(g, [f(x, y + 5), L], .4, rgb(.09, .07, .035), 'timber', 5, 5)
    P, D, C = map(np.concatenate, (P, D, C)); blades(g, P, D, R.uniform(2.2, 4.4, len(P)) * size, R.uniform(.5, .9, len(P)) * size, C, .1, (0, -.7, .7), 'leaf', 4, 1.5)


def climber(ox, oy, x, foot, x0, x1, top, low, soil, n):        # thin twisted stems with small blossoms
    f = lambda X, Y, D=0.: at(ox + X, oy + Y, max(1, (foot - Y) / .866)) + rgb(0, D, 0); c = (x0 + x1) / 2
    for i in range(n):
        X = x0 + (x1 - x0) * (i + R.random()) / n; q = np.linspace(0, 1, 26); s, k = R.uniform(0, 9), R.uniform(1.8, 4.2); L = np.array([f(x + (X - x) * u ** .7 + k * math.sin(u * 11 + s) * min(1, u * 3), low + (top + R.uniform(0, 6) * 0 + 7 * (i % 3) - low) * u, k * math.cos(u * 11 + s)) for u in q]); L[0] = soil + R.normal(0, 1, 3) * (1, 1, 0); g_tube(g, 'timber', L, np.linspace(.75, .35, 26), rgb(.115, .105, .070) * R.uniform(.7, 1.4), 6)
        for u in R.uniform(.15, 1, 15):
            A = L[int(u * 25)] + R.normal(0, 1.2, 3); pink = R.random() < .5; m = 4; blades(g, np.tile(A, (m, 1)), R.normal(0, 1, (m, 3)), R.uniform(1.4, 2.8, m), 1.1, (rgb(.25, .115, .085) if pink else rgb(.075, .11, .045)) * R.uniform(.6, 1.5), 0, (0, -.7, .7), 'leaf', 4, 1.3)


# ---- lamps: rows of (radius, line on the picture) from the foot up
GOLD, RUST, WOODR, SLATE, INK, MARBLE = rgb(.44, .265, .115), rgb(.27, .078, .030), rgb(.17, .040, .015), rgb(.175, .130, .125), rgb(.068, .048, .045), rgb(.42, .33, .27)


def hood(ox, oy, cx, y, r, foot, col, sides=8, tall=9):         # the hat of a stone lamp, with corners
    p = at(ox + cx, oy + y, (foot - y) / .866); a = (np.arange(sides) + .5) / sides * TAU; ringp = lambda q, z, k=0.: p + np.stack([np.cos(a) * q, np.sin(a) * q, 0 * a + z], -1); L = [ringp(r * .55, -2.2), ringp(r, -.6), ringp(r, 1.0), ringp(r * .55, tall * .45), ringp(r * .22, tall * .72)]
    for i in range(4):
        for j in range(sides): q = [L[i][j], L[i][(j + 1) % sides], L[i + 1][(j + 1) % sides], L[i + 1][j]]; g.add('rock', np.array(q), [(0, 1, 2, 3)], col * R.uniform(.75, 1.25) * (1.15 if i else .5), False, True)
    pot(g, p + (0, 0, tall * .66), [(r * .26, 0), (r * .27, 1.2), (r * .15, 2.4), (r * .20, 3.6), (.1, 5)], col, 'rock', None, (20, 14))


def horns(ox, oy, cx, foot, L, col, mat='clay', r=1.1):         # curved ornaments on both sides
    for Q in L:
        for s in (-1, 1): line(g, [at(ox + cx + s * x, oy + y, (foot - y) / .866 + 2) for x, y in Q], np.linspace(r, r * .45, 12), col * R.uniform(.8, 1.25), mat, 7, 12)


def lamps(o):
    t = lambda k, cx, foot, rows, col, mat='clay', **q: turned(*o[k], cx, foot, rows, col, mat, **q); H = lambda k, *a, **q: horns(*o[k], *a, **q)
    t(0, 10, 66.5, [(8, 67), (7.2, 64), (4.6, 59), (3.6, 57), (4.4, 55), (3.3, 53), (3.2, 40), (4.4, 38.5), (3.4, 37), (3.2, 30), (6.4, 26), (5.2, 22), (6.4, 19), (4.2, 15), (3.1, 12), (3.6, 9), (7.4, 6), (8.2, 3.5), (6.6, 3.2), (4, 6), (.2, 6.4)], GOLD, tint=1.1); H(0, 10, 66.5, [[(3, 48), (6, 50), (8.5, 54)], [(3, 47), (7.5, 46)], [(4, 24), (8, 21), (7, 16)], [(3, 42), (6, 40), (6.5, 35)]], GOLD * 1.1)
    t(1, 7, 21.5, [(4.6, 22), (4.2, 19.5), (2.2, 17), (1.8, 13), (2.6, 11.5), (2, 9), (3, 7), (6, 4.8), (5.8, 3.6), (.2, 2.8)], RUST * (.75, .7, .9)); H(1, 7, 21.5, [[(1.5, 13), (4, 14), (5.5, 12)], [(1.5, 9), (4.5, 10)]], RUST * .7, r=.6)
    t(2, 12, 81, [(5, 83), (5.6, 80), (4.2, 74), (5.2, 71), (4, 66), (5, 62), (3.4, 57), (2.7, 54), (2.6, 42), (5, 40), (4.6, 37), (2.8, 34), (2.8, 26), (6.6, 23), (7.6, 21), (6, 19.6), (.2, 19.5)], GOLD, tint=1.1); t(2, 12, 81, [(7.2, 20), (7.4, 10), (7, 7), (.2, 6.8)], rgb(.42, .24, .035), 'glaze', rough=.05, tint=.4); t(2, 12, 81, [(8, 6.5), (8.3, 5.2), (6.5, 3.4), (2.2, 2.6), (1.6, 1.2), (.2, .9)], rgb(.52, .36, .16)); H(2, 12, 81, [[(4, 76), (8, 82), (11, 86)], [(5, 73), (8, 74), (10, 77)], [(4, 68), (7, 64), (6, 59)], [(3, 39), (8, 41), (9.5, 36)], [(3, 32), (8, 30), (8, 34)]], GOLD * 1.1)
    t(3, 10, 32, [(5, 33.5), (4.8, 31), (2.8, 29), (4.6, 27), (2.8, 24.5), (4, 23.5), (.2, 23.4)], RUST * .55); t(3, 10, 32, [(4.6, 23), (6, 20), (6.2, 14), (5.6, 11), (.2, 10.8)], rgb(.36, .30, .28), 'glaze', rough=.1); hood(*o[3], 10, 8.5, 9.6, 32, RUST * 1.2, 8, 6)
    for k, cx, hat, base in ((4, 15, MARBLE * .82, MARBLE * .8), (5, 14.5, rgb(.21, .150, .115), SLATE * .85)):
        d = 0 if k == 4 else 1; t(k, cx, 58 + d, [(11.8, 60 + d), (11.6, 57 + d), (7.4, 49 + d), (6.2, 47.6 + d), (.2, 47.5 + d)], base, 'rock', rough=.9, n=(9, 40)); t(k, cx, 58 + d, [(6, 49 + d), (5.8, 45 + d), (4.8, 43.5 + d)], rgb(.20, .085, .055), 'rock'); t(k, cx, 58 + d, [(5, 44 + d), (4.6, 40 + d), (6, 37 + d), (4.8, 33 + d), (5.6, 29 + d), (5, 26 + d), (5.4, 18 + d), (5.8, 13 + d), (.2, 12.8 + d)], INK * 1.15, 'rock', rough=.6); H(k, cx, 58 + d, [[(4, 32 + d), (7, 29 + d), (9, 23 + d)], [(4, 36 + d), (8, 36 + d), (11, 33 + d)]], INK * 1.3, 'rock'); hull(g, at(o[k][0] + cx - 3, o[k][1] + 21.5 + d, 46), (2.1, 1.2, 2), rgb(.003, .003, .003), 'dark'); hood(*o[k], cx, 10 + d, 13.4, 58 + d, hat, 8, 8)
    t(6, 7.5, 62, [(1.8, 61), (2, 56), (3.6, 54), (2, 52), (1.8, 50), (1.7, 25), (2.8, 23.5), (1.8, 22), (2.9, 19.5), (2.2, 18), (.2, 17.8)], WOODR); H(6, 7.5, 62, [[(1.5, 60), (4, 62), (7, 65)], [(1.5, 53), (5, 53), (5, 58), (2, 60)]], RUST * .75, r=1.2); t(6, 7.5, 62, [(2.5, 18), (3.9, 14), (3.4, 12.4), (.2, 13)], SLATE * .8); [bar(g, at(o[6][0] + 7.5 + q, o[6][1] + 13, 56), at(o[6][0] + 7.5 + q, o[6][1] + 6, 64), .3, INK, nu=8) for q in (-3, 0, 3)]; t(6, 7.5, 62, [(6, 6), (5.8, 4.4), (3.6, 3.2), (.2, 2.6)], MARBLE)
    t(7, 5, 51.5, [(3.2, 52), (3, 50.4), (2, 49.4), (3, 47.6), (2.8, 45.8), (1.6, 44.5), (1.6, 13), (2.5, 11), (1.6, 9), (2, 7.5), (.2, 7.4)], MARBLE * (.8, .72, .68)); t(7, 5, 51.5, [(1.8, 7), (3.5, 4.6), (3.4, 2.6), (.2, 1.4)], rgb(.42, .39, .41), 'glaze')
    t(8, 8.5, 18, [(5.6, 18), (5.2, 16), (3, 13.5), (2.6, 11), (4.6, 9.5), (3.4, 8), (5.8, 5), (5.4, 3.4), (.2, 2.4)], SLATE * .55)
    t(9, 11, 29, [(3, 28), (6.4, 24), (6.6, 21.5), (5.8, 20.6), (.2, 21.5)], SLATE * .7, 'iron'); H(9, 11, 29, [[(2.6, 27), (4, 30), (3, 33)]], SLATE * .7, r=1.1); [bar(g, at(o[9][0] + 11 + q, o[9][1] + 21, 9), at(o[9][0] + 11 + q, o[9][1] + 12, 19), .32, SLATE, nu=8) for q in (-5, -1.7, 1.7, 5)]; t(9, 11, 29, [(6, 13), (9.4, 10), (8.6, 7), (6.5, 5), (.2, 3.4)], SLATE * 1.15); H(9, 11, 29, [[(6, 9), (9.4, 6.5)], [(4, 6), (5.4, 1.5)], [(1, 5), (1.4, 1)]], SLATE * 1.2, r=.8)
    t(10, 16, 79, [(8, 80), (7.6, 77.5), (4, 75), (3.4, 71), (2.2, 69), (1.9, 60), (1.7, 24), (2, 19), (4.2, 15), (3.6, 13), (.2, 14)], WOODR * .75); t(10, 16, 79, [(8.2, 80.5), (8, 78), (4.4, 75.4)], RUST * .65); cups = [(16, 14, 6, 8), (26, 11, 6, 3), (6, 21, 6, 10.5), (28, 23, 6, 15), (6, 30, 6, 20.5)]
    for x, y, r, y2 in cups:
        if x != 16: t(10, x, 79, [(.8, y + 1.5), (3, y - 1.5), (3.4, y - 4), (.2, y - 3.6)], INK * .9)
        t(10, x, 79, [(4, y2 + 1.8), (5.4, y2 + .4), (4.8, y2 - .8), (2.6, y2 - 1.8), (.2, y2 - 2.2)], MARBLE * (.62, .50, .46))
    P = lambda x, y: at(o[10][0] + x, o[10][1] + y, (79 - y) / .866); [line(g, [P(*a), P(*b)], .65, WOODR * .55, 'iron', 6, 5) for a, b in (((16, 30), (27.5, 24)), ((16, 29), (28, 35)), ((28, 24), (28, 35)), ((15, 36), (6, 30)), ((15, 38), (6.5, 42)), ((6.5, 31), (6.5, 42)))]
    t(11, 6, 22, [(3.4, 23), (3.2, 21.6), (1.4, 20), (.9, 18), (.8, 8), (1.6, 6.5), (.2, 6.4)], WOODR * .8, n=(20, 40)); t(11, 6, 22, [(2, 3), (2, 2.2), (.2, 1.4)], RUST * .8, n=(20, 12)); [t(11, x, 22, [(.3, y + 9), (.7, y + 5), (1.6, y + 1.2), (1.2, y), (.2, y - .4)], MARBLE * (.55, .42, .36), n=(16, 16)) for x, y in ((1.8, 5), (10.6, 3), (2, 10), (10.6, 8))]
    t(12, 5.5, 11.2, [(3, 12), (2.6, 10.6), (2, 9.6), (2.9, 8.2), (2, 7), (.2, 6.9)], MARBLE * .8, n=(24, 24)); t(12, 5.5, 11.2, [(2.6, 7), (4, 4.6), (3.6, 2.4), (.2, 1.4)], rgb(.44, .41, .42), 'glaze', n=(24, 24))
    t(13, 14.5, 84, [(7.6, 85), (7.2, 82), (4.4, 78), (4, 76.6), (2.7, 75), (2.6, 50), (4, 49), (6.4, 47), (5.6, 44.5), (4, 43), (4.2, 38), (5.8, 36), (4.4, 32), (5, 28), (5.6, 24), (6, 17), (.2, 16.8)], RUST * .55, tint=1.1); t(13, 14.5, 84, [(7.8, 85.4), (7.3, 82), (4.6, 78.6)], RUST * .85, tint=1.2); H(13, 14.5, 84, [[(4, 33), (7, 30), (9, 25)], [(4, 36), (8, 37), (10, 34)]], RUST * .5); hull(g, at(o[13][0] + 11, o[13][1] + 23, 72), (2.2, 1.3, 1.9), rgb(.003, .003, .003), 'dark'); hood(*o[13], 14.5, 12, 13, 84, RUST * 1.15, 8, 7)
    t(14, 2.8, 13, [(1.7, 13.6), (1.4, 12), (.9, 10), (1, 6), (1.7, 4.6), (.9, 3), (1, 1.6), (.2, 1)], WOODR * .7, n=(16, 24))
    t(15, 6, 24.5, [(4, 25), (3.6, 23.6), (1.6, 22), (1.3, 20), (1.2, 8), (2, 6.8), (.2, 6.6)], SLATE * .6, n=(24, 40)); t(15, 6, 24.5, [(1, 5), (2.8, 3.4), (2.2, 2), (.2, 1.2)], SLATE * .9, n=(20, 14)); P2 = lambda x, y: at(o[15][0] + x, o[15][1] + y, (24.5 - y) / .866); [line(g, [P2(6, 15), P2((x + 6) / 2, 16.5), P2(x, 14), P2(x, y)], .7, SLATE * .6, 'iron', 6, 12) for x, y in ((1.8, 8), (10.4, 9))]; [t(15, x, 24.5, [(.5, y + 3), (1.9, y + 1), (1.4, y), (.2, y - .4)], SLATE * .8, n=(16, 14)) for x, y in ((2, 7), (10.2, 9))]
    t(16, 6, 15.5, [(4.2, 16), (4, 14.6), (2.2, 13), (2, 9), (.2, 8.8)], INK * 1.1, n=(28, 30)); t(16, 6, 15.5, [(2.6, 9.5), (2.4, 6)], WOODR * .8, n=(24, 10)); t(16, 6, 15.5, [(3, 6), (4.8, 4), (4.6, 2.8), (3.6, 2.4), (.2, 3.4)], MARBLE * (.62, .5, .36), n=(28, 20))
    t(17, 2.4, 11, [(1, 11.4), (.9, 2), (.7, 1), (.2, .6)], GOLD * 1.1, n=(14, 24))
    t(18, 7.6, 8.4, [(2.6, 9), (3.4, 7.4), (6, 4.6), (5.6, 3), (3.4, 2), (.2, 1.4)], SLATE * .45, n=(32, 30))
    t(19, 6, 13, [(4, 13.6), (3.6, 12), (2, 10), (2.8, 8), (1.8, 6.6), (4.2, 4), (3.8, 2.4), (.2, 1.6)], SLATE * .42, n=(28, 30))


if RID == 'cao-yao-jia-2': S.lay([[0, 1]]); lean(*S.spot[0]); S.finish(0)
elif RID == 'yao-jia-035-2': S.lay([[0, 1]]); tiers(*S.spot[0]); S.finish(0)
elif RID == 'bing-qi-jia-a4':
    S.lay([[0, 1]]); arms(*S.spot[0]); S.finish(.42, (.40, .22), 4); w0, (w, h) = S.fr[0][0], S.fr[2][:2]; J = np.concatenate([S.done[0][:h, :w0], S.done[1][:h]], 1); out = np.zeros((h, w, 4)); out[:J.shape[0], 3:3 + J.shape[1], 3] = J[..., 3]; save(RID, 2, out, *S.src['size'])      # frame 2 is the shape of the whole rack in black
elif RID == 'ma-dai': S.lay(cols=2); [sacks(*o, q) for o, q in zip(S.spot, SACKS)]; S.finish(.5, (.30, .16), 7)
elif RID == 'jiu-tan':
    S.lay(cols=3); (o, a, b, c, e) = S.spot; bench = rgb(.165, .058, .046); p = lambda x, y, z=0.: at(o[0] + x, o[1] + y, z)
    bar(g, p(14, 43.5, 9), p(75, 11.5, 9), (9.2, 1.7), bench, pw=.25, bend=.06); [bar(g, p(x, y - 6, 8), p(x, y, 0), (4.4, 1.6), bench * .7, pw=.25, bend=.05, ref=(1, -1, 0)) for x, y in ((20, 50), (46, 36.5), (74, 22.5))]
    for x, low, r, tall in ((60, 21, 8.4, 21), (42, 29, 6.4, 17.5), (31, 37, 8.4, 20.5), (18, 40, 6.2, 15)): jar(*o, x, low, r, tall, WINE, z=11)
    jar(*a, 10, 16.5, 6.2, 16.5, WINE); jar(*b, 12, 22.5, 8.2, 22, WINE); jar(*c, 10, 23, 8, 22.5, WINE)
    for x, low in ((189, 26), (165, 35), (153, 44), (97, 51), (138, 53), (121, 58), (101, 61), (82, 60), (54, 69), (64, 70), (46, 74), (104, 72), (90, 72), (88, 80), (67, 82), (20, 84), (47, 85), (32, 89), (69, 92), (11, 91), (53, 98), (9, 106), (29, 109)): jar(*e, x + R.normal(0, .3), low, 9.2, 26.5, rgb(.105, .046, .040) * R.uniform(.7, 1.2), RED * R.uniform(.6, .95), 'clay')
    S.finish(.55, (.32, .18), 5)
elif RID == 'gang':
    S.lay(); H = 41.; turned(*S.spot[0], 19.5, 39, [(12.4, 39.4), (15.2, 35), (17.8, 27), (18.3, 21), (16.6, 14.5), (12.4, 11), (11, 9.6), (12.8, 7.6), (12.9, 6.2), (11.2, 5.6), (9.4, 6.8), (9, 10), (12, 20), (.2, 26)], rgb(.185, .152, .110), 'clay', .55, (100, 100), 1.05); S.finish(.4, (.2, .12))
elif RID == 'mu-tong': S.lay(); a, b = S.spot; bucket(*a, 12.5, 5.5, 19.5, 8.4, 0); bucket(*a, 38.5, 6, 23, 10.6, 1); bucket(*b, 16, 7.5, 26, 10.6, -1); bucket(*b, 39, 5.5, 20, 8.8, 1); S.finish(.35, (.3, .15), 6)
elif RID == 'mu-pen-1034':
    S.lay(); (ox, oy), = S.spot; p = at(ox + 26, oy + 23, .3); r, H = 25., 11.8; pot(g, p, [(r * .86, 0), (r * .93, H * .4), (r, H), (r * .955, H + .3), (r * .93, H - 1), (r * .82, 2.4), (r * .80, 2.2)], rgb(.175, .092, .052), 'timber', planks(3, 34), (260, 90))
    for i in range(13): x = -21 + 42 * (i + .5) / 13; e = math.sqrt(max(0, 1 - (x / 21.2) ** 2)) * 20.5; bar(g, p + (x, -e, 2.2), p + (x, e, 2.2), (1.55, .7), rgb(.150, .100, .062) * R.uniform(.6, 1.3), bend=.05, pw=.3, nu=10)
    for h in (.20, .72): c = r * (.86 + .14 * h) + .5; [g_tube(g, 'cane', p + np.stack([np.cos(circle) * c, np.sin(circle) * c, 0 * circle + H * h + d], -1), .75, TAN * .75 * R.uniform(.8, 1.2), 7) for d in (-.7, .7)]
    bar(g, p + (6, 22.4, 2), p + (6, 23.6, H + 1.4), (1.5, .8), rgb(.36, .22, .10), pw=.3, bend=.05); S.finish(.3, (.2, .1))
elif RID == 'jiu-tan-1030': S.lay(); jar(*S.spot[0], 22, 25, 10, 25, rgb(.23, .20, .22), rgb(.36, .115, .095)); tie(g, at(S.spot[0][0] + 22, S.spot[0][1] + 21.8, .3) + (0, 0, 17.1), (0, 0, 1), 6.6, rgb(.03, .05, .09), 3, .55); S.finish(.45, (.30, .14), 6)
elif RID == 'jiu-tan-1029': S.lay(); turned(*S.spot[0], 18.5, 30, [(7.6, 30.6), (10.6, 27), (12.4, 21), (12.2, 15), (9.6, 10), (8.2, 8.2), (.2, 8)], rgb(.058, .070, .105), 'glaze', .35, tint=1.); turned(*S.spot[0], 18.5, 30, [(9, 8.6), (9.4, 7), (8.8, 5.4), (5.4, 3.8), (.2, 3.2)], rgb(.30, .050, .030), 'clay'); S.finish(.5, (.42, .2), 7)
elif RID == 'sao-zhou-096':
    S.lay()
    for k, (ox, oy) in enumerate(S.spot):
        q = lambda x, y, z=0.: at(ox + (x if k == 0 else S.fr[k][0] - x), oy + y, z); bar(g, q(2, -1, 34), q(9, 35, 5), 1.15, rgb(.165, .115, .062), bend=.2, grain=.6, nu=14)
        t = np.linspace(0, 1, 120); A, B = q(2, -1, 34), q(9, 35, 5); g.add('straw', np.array([B + (0, 0, -1.2), q(7.6, 46.2, -.6), q(12, 46, -.6), q(17.6, 41.8, -.6)]), [(0, 1, 2), (0, 2, 3)], rgb(.17, .115, .065), False, True); g_tube(g, 'cord', A + (B - A) * t[:, None] + np.stack([np.cos(t * 62), np.sin(t * 62), 0 * t], -1) * 1.05, .36, CORD * .5, 5); n = 1000; u = R.random(n); e = np.array([q(7 + 11.5 * x + R.normal(0, .3), 47 - 5.5 * x + R.normal(0, .5), .8) for x in u]); s = B + (e - B) * .05 + R.normal(0, .8, (n, 3)); blades(g, s, e - s, np.linalg.norm(e - s, axis=1) * R.uniform(.85, 1.05, n), R.uniform(.5, .9, n), rgb(.30, .205, .115) * R.uniform(.5, 1.4, (n, 1)), .0, n=5); m = B + (q(11, 44, 1) - B) * .28; tie(g, m, q(11, 44, 1) - B, 2.4, CORD * .6, 3, .5)
    S.finish(0)
elif RID == 'pen-zai-014':
    S.lay(cols=3); o = S.spot; BLUE = rgb(.075, .100, .130); s = planter(*o[0], 20, 62, 79, 10.4, rgb(.19, .165, .130)); climber(*o[0], 21, 75, 3, 31, 1, 58, s, 9); s = planter(*o[1], 12, 34, 47.5, 8.6, BLUE); climber(*o[1], 12, 44, 5, 17, 1, 32, s, 6); s = planter(*o[2], 15.5, 30, 42.5, 8.2, BLUE * 1.1); bush(*o[2], 15, 39.5, 2, 28, 0, 28, s, 230, .62)
    s = planter(*o[3], 28.5, 61, 75.5, 9, rgb(.10, .095, .09)); bush(*o[3], 28, 72, 1, 53, 1, 56, s, 560, .85); s = planter(*o[4], 24, 48, 60.5, 8.4, BLUE * 1.15); bush(*o[4], 23, 57.5, 1, 43, 1, 45, s, 430, .78); S.finish(.32, (.36, .10), 9)
elif RID == 'zhuo-shang-1041':
    S.lay(); (ox, oy), = S.spot; p = at(ox + 20, oy + 20, .3); pot(g, p, [(10, 0), (13, .8), (17, 4), (17.4, 4.8), (16.6, 5), (12.5, 2), (.2, 1.4)], rgb(.080, .062, .080), 'glaze', None, (70, 40)); [line(g, [p + (sx * 16.5, y0 * 5, 4.4), p + (sx * 21, y0 * 4 + 2, 6), p + (sx * 21, -5, 5), p + (sx * 16.5, -6, 4.2)], 1., rgb(.13, .11, .14), 'glaze', 8, 16) for sx, y0 in ((-1, 1), (1, 1))]
    H = 20.; pot(g, p + (0, -7, 1), [(8.2, 0), (9.2, 3), (9.4, 6), (8.9, 13), (9.6, H - 3), (9.8, H), (8.8, H + .3), (8.4, H - 2), (8, H - 5), (.2, H - 5)], rgb(.235, .160, .125), 'timber', planks(7, 15), (110, 80)); [g_tube(g, 'cane', p + (0, -7, 1) + np.stack([np.cos(circle) * c, np.sin(circle) * c, 0 * circle + z], -1), .45, TAN * .35, 6) for z, c in ((4.4, 9.6), (12, 9.2), (18.5, 9.8))]; S.finish(.5, (.42, .2), 6)
elif RID == 'zhuo-shang-1039':
    S.lay(); (ox, oy), = S.spot; p = at(ox + 13, oy + 20.5, .3); r = 12.2; f = lambda s, t, d: p + rgb(math.cos(s * TAU) * (r * (.52 + .48 * math.sin(min(t, .62) / .62 * math.pi / 2) - .55 * max(0, t - .62)) + d), math.sin(s * TAU) * (r * (.52 + .48 * math.sin(min(t, .62) / .62 * math.pi / 2) - .55 * max(0, t - .62)) + d) * .8, t * 11.5); weave(g, f, 44, 9, .55, rgb(.42, .24, .085), out=.45); g.add('cane', np.array([f(s, t, -.7) for t in np.linspace(0, 1, 12) for s in np.arange(40) / 40]), [(i * 40 + j, i * 40 + (j + 1) % 40, (i + 1) * 40 + (j + 1) % 40, (i + 1) * 40 + j) for i in range(11) for j in range(40)], rgb(.16, .08, .03), True, True)
    [g_tube(g, 'cane', np.array([f(s, 1., d) for s in np.linspace(0, 1, 41)]), .8, rgb(.36, .20, .08), 7) for d in (0, 1.)]; pot(g, p + (0, 0, 10.6), [(9.6, 0), (6.5, 1.8), (.2, 2.6)], rgb(.42, .22, .07), 'cane', lambda u, v, P: (.5 * (pebbles(P, 1.6)[0] - .5), .35 + 1.0 * lumps(P, 1.1, 4)), (60, 24)); q = lambda x, y, z: at(ox + x, oy + y, z); line(g, [q(3, 11, 11), q(4, 5, 18), q(10.5, 1.2, 22), q(17, 5, 18), q(19, 10, 11)], .85, rgb(.115, .080, .050), 'timber', 8, 30); S.finish(.5, (.42, .12), 6)
elif RID == 'zhuo-shang-1025':
    S.lay(); PURPLE = rgb(.085, .042, .060); turned(*S.spot[0], 11, 16.5, [(4.6, 17), (6.3, 15), (6.6, 12), (4.6, 9), (3.4, 8.2), (4.8, 6.6), (5.5, 4.8), (4.4, 3), (2, 2.2), (.2, 2)], PURPLE, 'clay', .1); (ox, oy), = S.spot; line(g, [at(ox + 16, oy + 11.5, 6), at(ox + 19, oy + 11.2, 6.5), at(ox + 21.6, oy + 10.8, 7)], np.linspace(1.3, .9, 8), PURPLE * 1.5, 'glaze', 8, 8); tie(g, at(ox + 11, oy + 16.5, 9.6), (0, 0, 1), 3.7, CORD * .35, 2, .5); S.finish(.45, (.5, .2), 5)
elif RID == 'tong-10-22':
    S.lay(cols=2); L0 = [(43, 69, 35, 17, 12), (65, 58, 32, 16, 12), (89, 46, 32, 16, 12), (55, 39, 35, 17, 36), (78, 28, 35, 18, 36)]; L1 = [(9, 47, -33, 17, 12), (33, 60, -33, 17, 12), (57, 70, -34, 17, 12), (21, 28, -34, 17, 36), (46, 41, -34, 18, 36)]
    for (ox, oy), L in zip(S.spot, (L0, L1)):
        for x, y, dx, dy, z in L: barrel(at(ox + x - dx, oy + y - dy, z), at(ox + x, oy + y, z), 13.4, rgb(.165, .132, .115) * R.uniform(.85, 1.15))
    (ox, oy) = S.spot[2]; barrel(at(ox + 17, oy + 47.5, .5), at(ox + 17, oy + 6.5, 47.8), 16.6, rgb(.150, .120, .104)); S.finish(.45, (.36, .20), 8)
elif RID == 'zhao-ming-wu': S.lay(cols=7, gap=40); lamps(S.spot); S.finish(.42, (.50, .20), 6)
