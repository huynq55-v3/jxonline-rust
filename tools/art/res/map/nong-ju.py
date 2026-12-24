"""Things in the yards of Chu Tiên Trấn, as own models: hay stacks, a hay rack, wheels in a frame, a hand cart, stone mills, a well, sieves and ploughs. No pixel of the original art is used.
From the original files come only where the parts stand on the picture, the size of the frames, and the mean colour and contrast.
  blender -b --factory-startup --python-exit-code 1 -P nong-ju.py -- OUT_FOLDER RESOURCE_ID [samples]"""
import sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'lib')); sys.path.insert(0, str(Path(__file__).resolve().parent))
from props import *

S = Sheet(); g, R = S.g, S.R; RID = S.rid; SHADE = dict(strong=.45, to=(.42, .30))
BLUE, DARK = np.array((.060, .070, .068)), np.array((.055, .038, .026))


# ---- hay
def hay(ox, oy, cx, cy, rad, high, rim, lower):
    """A stack with a round top. (cx, cy): the middle of its foot on the picture; rim: the corners left, front and right of the old slabs around it."""
    tier = lambda t: (np.clip(t, 0, .999) / .29) % 1; Rz = lambda t: rad * np.where(t < .42, 1.0 - .13 * (t / .42), .87 * np.clip(1 - ((t - .42) / .58) ** 1.7, 0, 1) ** .56) + 7.5 * (1 - tier(t)) * smooth(t, 1., .85) * (t < .87); C = up(ox + cx, oy + cy, 0); n = 40
    f = lambda a, t, d=0.: C + np.stack(np.broadcast_arrays(np.cos(a) * (Rz(t) + d), np.sin(a) * (Rz(t) + d), t * high), -1); A, T = np.meshgrid(np.linspace(0, TAU, 90, endpoint=False), np.linspace(0, 1, n)); V = f(A, T, -2.); g.add('straw', V.reshape(-1, 3), [(i * 90 + j, i * 90 + (j + 1) % 90, (i + 1) * 90 + (j + 1) % 90, (i + 1) * 90 + j) for i in range(n - 1) for j in range(90)], STRAW * .16, True, True)
    N = 22000; a = R.uniform(math.pi * .92, TAU * 1.04, N); t = np.sqrt(R.random(N)) * .3 + R.random(N) * .72; t = np.clip(t, .03, .995); P = f(a, t, R.uniform(-1.2, 1.4, N)); lock = lumps(np.stack([np.cos(a) * 9, np.sin(a) * 9, np.floor(t / .29) * 7 + t * 2], -1), 1, 9) - .5; Q = f(a + R.normal(0, .02, N) + .16 * lock, np.clip(t - .10, 0, 1), 1.); D = unit(Q - P + R.normal(0, .8, (N, 3))); k = lumps(np.stack([a * 9, t * 3, 0 * a], -1), 1, 3); row = (.28 + 1.0 * smooth(tier(t), .98, .45)) * (.55 + .9 * smooth(np.abs(lock), .0, .16)); dark = (.42 + .85 * smooth(1 - t, .0, .62)); col = STRAW * (.94, 1, 1.12) * (R.uniform(.35, 1.5, N) * (.55 + .9 * k) * dark * row)[:, None] * (1 + R.normal(0, .06, (N, 3))); blades(g, P, D, R.uniform(9, 20, N) * (1.1 - .5 * t), R.uniform(.55, 1.05, N), col * .85, .12, unit(P - C + 1e-3), n=4, tip=1.4)
    rim = [((x0, y0 - 7), (x1, y1 - 7), wide, layers) for (x0, y0), (x1, y1), wide, layers in rim]
    for (x0, y0), (x1, y1), wide, layers in rim:                # broken slabs of slate in rows
        L = math.hypot(x1 - x0, y1 - y0); d = np.array((x1 - x0, y1 - y0)) / L; out = np.array((-d[1], d[0])); out *= np.sign(out[1])
        for z in range(layers):
            for w in np.linspace(-wide, wide, max(2, int(wide / 3.6))) * (1 - .10 * z):
                s = -R.uniform(0, 14)
                while s < L:
                    l = R.uniform(8, 30); c0, c1 = max(s, 0), min(s + l, L); s += l + R.uniform(0, 1.5)
                    if c1 - c0 < 6: continue
                    q = [np.array((x0, y0)) + d * c + out * (w + R.normal(0, 2.6)) for c in (c0, c1)]; bar(g, *(up(ox + p[0], oy + p[1], 2 + z * 3.1 + R.uniform(-.8, .8)) for p in q), (R.uniform(2.3, 4.2), R.uniform(1.1, 1.7)), BLUE * R.uniform(.45, 1.7) * (1, R.uniform(.95, 1.1), R.uniform(.9, 1.15)), bend=.35, pw=.32, grain=1.5, nu=16, step=2.6)
    for x, y, l, w, an in lower: q = np.array((math.cos(an), math.sin(an) * .5)) * l / 2; bar(g, up(ox + x - q[0], oy + y - q[1], 2.), up(ox + x + q[0], oy + y + q[1], R.uniform(1.6, 4)), (w, 1.7), BLUE * R.uniform(.8, 1.7), bend=.3, pw=.35, grain=1.5, nu=16)
    for _ in range(46): (x0, y0), (x1, y1), wide, layers = rim[R.integers(len(rim))]; c = R.random(); stone(g, up(ox + x0 + (x1 - x0) * c + R.normal(0, wide * .4), oy + y0 + (y1 - y0) * c + R.normal(0, wide * .35), layers * 2.6 + R.uniform(-1, 1)), (R.uniform(2, 5.5), R.uniform(2, 5.5), R.uniform(1, 2)), BLUE * R.uniform(.7, 2.4), 8, 1.2, (26, 18))
    for _ in range(230):                                        # dry leaves
        if R.random() < .62: a_, t_ = R.uniform(math.pi, TAU), R.beta(1.3, 1.1); p = f(np.array(a_), np.array(t_), 2.2); nrm = unit(p - C)
        else: (x0, y0), (x1, y1), wide, layers = rim[R.integers(len(rim))]; c = R.random(); p = up(ox + x0 + (x1 - x0) * c + R.normal(0, wide * .5), oy + y0 + (y1 - y0) * c + R.normal(0, wide * .35), 3.2 * layers + 1); nrm = np.array((0, -.3, 1.))
        c = np.array([(.33, .115, .060), (.30, .155, .100), (.10, .105, .035), (.27, .20, .12)][R.choice(4, p=(.42, .25, .2, .13))]) * R.uniform(.45, 1.15); blades(g, p, np.cross(nrm, R.normal(0, 1, 3)), R.uniform(3, 5.5), R.uniform(1.8, 3), c, .15, nrm, 'leaf', 5, 1.1)


def rack(ox, oy):
    p = lambda x, y, z=0.: at(ox + x, oy + y, z); POLE = np.array((.150, .110, .085))
    bar(g, p(3, 83), p(17, 40, 48), 2.9, POLE, bend=.5); bar(g, p(30, 93), p(9, 29, 62), 2.9, POLE * .55, bend=.5); bar(g, p(60, 54), p(77, 1, 62), 2.8, POLE, bend=.5); bar(g, p(84, 65), p(66, 1, 66), 3.1, POLE * 1.15, bend=.5); bar(g, p(-1, 44, 52), p(80, 2, 60), 2.5, POLE * 1.25, bend=.6)
    tie(g, p(14, 45, 45), p(9, 29, 62) - p(30, 93), 4.6, CORD * .7, 4, .8); tie(g, p(70, 20, 47), (0, 0, 1), 4.8, CORD * .7, 4, .8)
    for tx, ty, z0, w in ((26, 40, 12, 6.5), (54, 53, 6, 7.5)):   # two halves of a bundle of hay over the pole
        n = 800; a = R.uniform(0, TAU, n); r = np.sqrt(R.random(n)); top = p(42, 4, 62) + np.stack([np.cos(a) * r * 2.6, np.sin(a) * r * 2.6, R.uniform(-3, 4, n)], -1); end = p(tx, ty, z0) + np.stack([np.cos(a) * r * w, np.sin(a) * r * w, R.uniform(-3, 6, n)], -1); blades(g, top, end - top, np.linalg.norm(end - top, axis=1) * R.uniform(.75, 1.05, n), R.uniform(.8, 1.4, n), STRAW * .62 * R.uniform(.35, 1.5, (n, 1)), .05, n=7)
    tie(g, p(41, 13, 52), (0, 0, 1), 5.2, CORD * .7, 4, .8); a = R.uniform(0, TAU, 90); blades(g, p(42, 5, 60) + np.zeros((90, 1)), np.stack([np.cos(a), np.sin(a), R.uniform(.4, 1.6, 90)], -1), R.uniform(3, 7, 90), 1, STRAW * .6 * R.uniform(.4, 1.5, (90, 1)), .2)


# ---- wheels
def ring(p, r0, r1, h, col, n=230):                              # a heavy stone ring that lies flat
    A = np.linspace(0, TAU, n, endpoint=False)
    prof = [(r1, 0), (r1 + .6, h * .3), (r1, h * .8), (r1 - 1.2, h), ((r0 + r1) / 2, h + .3), (r0 + 1, h), (r0, h * .7), (r0, 0)]; rr = np.concatenate([np.linspace(a[0], b[0], 7, endpoint=False) for a, b in zip(prof, prof[1:])]); hh = np.concatenate([np.linspace(a[1], b[1], 7, endpoint=False) for a, b in zip(prof, prof[1:])]); AA, k = np.meshgrid(A, np.arange(len(rr))); P = np.stack([np.cos(AA) * rr[k], np.sin(AA) * rr[k], hh[k]], -1); w = lumps(P + 40, 5.0, 8); e, v = pebbles(P, 3.0); P = P * (1 + (.03 * (w - .5) + .022 * (e - .6))[..., None]); C = np.asarray(col) * np.clip(v * (.7 + .7 * w), .08, 2.2)[..., None]; m = len(rr); g.add('rock', (np.asarray(p) + P).reshape(-1, 3), [(i * n + j, i * n + (j + 1) % n, (i + 1) * n + (j + 1) % n, (i + 1) * n + j) for i in range(m - 1) for j in range(n)], C.reshape(-1, 3), True, True)


def lying_wheel(ox, oy, hub, r, post0, bar1, post1, feet, low):
    """A stone ring with wooden spokes that turns around the post of a frame."""
    p = lambda x, y, z=0.: at(ox + x, oy + y, z); hz = 30; H = p(*hub, hz); COL = np.array((.130, .092, .070)); GREYP = np.array((.120, .108, .108)); ring(H - (0, 0, 8), r - 8.5, r, 11, ROCK * 1.25)
    for i in range(13): a = i / 13 * TAU + .1; d = np.array((math.cos(a), math.sin(a), 0)); bar(g, H + d * 2, H + d * (r - 7) + (0, 0, R.normal(0, .3)), (r * .068 + .4, 1.), COL * R.uniform(1.1, 2.1), bend=.2, pw=.35, taper=1.7, nu=12)
    pot(g, H - (0, 0, 4), [(4, 0), (4.4, 3), (3.6, 7), (.2, 7.4)], COL * .8, 'timber')
    (x0, y0, y0b), (x1, y1, y1b) = post0, post1; F = lambda y: max(0, y) * 0
    for x, yt, yb in (post0, post1): bar(g, p(x, yb), p(x, yt, (yb - yt) / .866), (2.6, 3.2), GREYP * (.95 if x == post0[0] else .85), bend=.12, pw=.25, ref=(1, 1, 0))
    (a0, a1), z = bar1, lambda q: (q[2] - q[1]) / .866; bar(g, p(a0[0], a0[1], z(post0)), p(a1[0], a1[1], z(post1)), (3.2, 2.6), COL * 1.15, bend=.12, pw=.25)
    for q0, q1 in feet: bar(g, p(*q0, 2.5), p(*q1, 2.5), (3.2, 2.7), COL * 1.05, bend=.12, pw=.25)
    for q0, q1 in low: bar(g, p(*q0, 5), p(*q1, 5), (2.4, 3.2), GREYP, bend=.12, pw=.25)


def cart(ox, oy):
    p = lambda x, y, z=0.: at(ox + x, oy + y, z); PALE = np.array((.300, .215, .135)); W = 13.0; e = unit(np.array((1., 1., 0)))
    for (cx, cy), shade in (((22.5, 14), 1.25), ((51, 29.5), 1.)):
        c = p(cx, cy, W); A = np.linspace(0, TAU, 41); f = lambda r, a, d=0.: c + (np.cos(a)[..., None] * e + np.sin(a)[..., None] * np.array((0, 0, 1.))) * np.asarray(r)[..., None] + unit((1., -1., 0)) * d
        for d in (-1.1, 1.1): g_tube(g, 'timber', f(0 * A + W - 1.4, A, d), 1.35, PALE * 1.25 * shade, 7)
        g_tube(g, 'iron', f(0 * A + W, A), .9, (.05, .042, .035), 6)
        for i in range(16): a = np.array(i / 16 * TAU + .1); line(g, [f(1.5, a), f(W - 1.6, a)], .72, PALE * R.uniform(.8, 1.15) * shade, 'timber', 6, 5)
        n = unit((1., -1., 0)); bar(g, c - n * 3, c + n * 4, 2.3, PALE * .7, bend=.05, nu=12)
    bar(g, p(20, 15, W), p(53, 31, W), 1.3, WOOD, bend=.1)
    for a, b, r, z in (((1, 22), (75, 2), 1.7, 16), ((24, 34), (98, 13), 1.8, 15)): bar(g, p(*a, z), p(*b, z + 5), r, PALE * .55, bend=.25, nu=12)
    for i in range(11): t = (i + .5) / 11; q0, q1 = np.array((11, 21)) * (1 - t) + np.array((26, 33)) * t, np.array((44, 10)) * (1 - t) + np.array((62, 20)) * t; bar(g, p(*q0, 17), p(*q1, 18.5), (1.5, .8), PALE * R.uniform(.55, 1.2), bend=.15, pw=.35, nu=10)
    for t in (.12, .5, .9): q0, q1 = np.array((11, 21)) * (1 - t) + np.array((44, 10)) * t, np.array((26, 33)) * (1 - t) + np.array((62, 20)) * t; bar(g, p(*q0, 18.6), p(*q1, 18.6), 1.0, PALE * .8, bend=.1, nu=10)


# ---- stone
def mill(ox, oy, second):
    cx, top, r = (73.5, 68.5, 55.5); hz = 45; C = at(ox + cx, oy + top, hz); T = 23.; STONE = np.array((.30, .30, .285))
    prof = [(r - 1, -T), (r, -T + 2), (r + .4, -T * .5), (r - .3, -2), (r - 2.2, 0), (r * .7, .5), (r * .35, .7), (.3, .8)]
    def rel(u, v, P): a = lumps(P, 9, 21); b = lumps(P, 1.8, 22); q = P - C; d = np.hypot(q[..., 0], q[..., 1]); dots = smooth(lumps(P, 1.5, 23), .50, .66); side = smooth(q[..., 2], -1, -3); track = np.exp(-((d - r * .62) / 9) ** 2) * (1 - side); return 1.0 * (a - .5) * (.3 + side) + .9 * (b - .5) * (.4 + side) - 1.0 * dots * (.3 + side), np.clip(.35 + .75 * a + .6 * b, .2, 1.8) * (1 - .5 * dots * (.4 + .6 * side)) * (1 + .22 * track)
    pot(g, C, prof, STONE, 'rock', rel, (230, 120))
    for x, y, a, b, c, lit in ((20, 108, 9, 7, 9, 1), (32, 121, 9, 7, 8, .9), (44, 126, 10, 7, 9, 1.1), (56, 115, 13, 6, 6, 2.1), (62, 128, 9, 8, 9, 1), (77, 127, 9, 7, 9, 1.1), (72, 116, 8, 6, 6, 1.8), (103, 124, 11, 8, 9, 1.05), (112, 111, 12, 7, 7, 1.7), (126, 111, 8, 8, 10, .8), (117, 120, 7, 6, 7, .9), (94, 112, 8, 7, 9, .5), (86, 116, 7, 6, 7, .5), (36, 108, 10, 8, 10, .6)): stone(g, at(ox + x, oy + y, max(2, (131 - y) * .55)), (a, b * 1.1, c), ROCK * lit * ((1.3, 1, .58) if lit > 1.5 else (1.1, 1, .95)), 10, 1.6)
    for _ in range(62):
        x = R.uniform(17, 88) if R.random() < .65 else R.uniform(94, 131); y = 100 + 30 * math.sqrt(max(0, 1 - ((x - cx) / 60) ** 2)) + R.uniform(-13, 2); stone(g, at(ox + x, oy + y, max(1, (134 - y) * .6 + 3)), R.uniform(2, 5.2) * np.array((1.2, 1, .8)), ROCK * R.uniform(.45, 1.7), 9, 1.4, (26, 18))
    p = lambda x, y, z=0.: at(ox + x, oy + y, hz + z); BEAM = np.array((.185, .140, .092)); W = lambda q: p(q[0], q[1], q[2])
    if second: a, b, rad = p(75, 63, 15), p(96, 88, 15), 14.5; beams = [((37, 70, 14), (101, 41, 16), 3.6), ((52, 96, 12), (116, 67, 14), 4.2), ((59, 62, 14), (72, 86, 13), 2.2), ((94, 46, 15), (107, 70, 14), 2.2)]; peg = (72, 42)
    else: a, b, rad = p(79, 58, 15), p(116, 72, 15), 14.5; beams = [((52, 83, 13), (92, 35, 20), 3.7), ((95, 98, 13), (134, 51, 18), 4.2), ((60, 68, 14), (112, 88, 14), 2.1), ((80, 40, 20), (131, 57, 18), 2.1)]; peg = (75, 46)
    ax = unit(b - a); u = unit(np.cross(ax, (0, 0, 1.))); w = np.cross(u, ax); L = np.linalg.norm(b - a); zz = [0, .3, 1.2, *np.linspace(3, L - 3, 26), L - 1.2, L - .3, L]; rr = [rad * .1, rad * .93, rad * .985] + [rad] * 26 + [rad * .985, rad * .93, rad * .1]
    def rel2(uu, v, P): q = lumps(P, 5, 31); d = smooth(lumps(P, 1.3, 32), .58, .72); return .8 * (q - .5) - .5 * d, np.clip(.6 + .7 * q, .3, 1.6) * (1 - .35 * d)
    skin(g, 'rock', [(a + ax * z, u * x, w * x) for z, x in zip(zz, rr)], STONE * 1.5, rel2, (90, 60))
    for q0, q1, t in beams: bar(g, W(q0), W(q1), (t, t * .92), BEAM * R.uniform(.8, 1.2), bend=.25, pw=.42 if t > 3 else 1., grain=1.4)
    bar(g, a - ax * 6, a + ax * 2, 2, BEAM, bend=.05); bar(g, b - ax * 2, b + ax * 6, 2, BEAM, bend=.05); bar(g, p(*peg, 0), p(peg[0], peg[1] - 5, 6), 2.1, np.array((.36, .22, .045)), bend=.1)


def well(ox, oy):
    p = lambda x, y, z=0.: at(ox + x, oy + y, z); C = p(39, 85.5); r = 17.6; H = 25.; BARK = np.array((.150, .078, .062))
    prof = [(r - .4, 0), (r, 2), (r + .3, H * .5), (r, H - 1.5), (r - 1.5, H), (r - 4, H - .3), (r - 4.6, H - 3), (r - 4.8, 2)]
    def rel(u, v, P):
        z = P[..., 2] - C[2]; row = z / 4.4 + 1.1 * (lumps(np.stack([np.cos(u * TAU) * 3, np.sin(u * TAU) * 3, 0 * u], -1), 1, 3) - .5); i = np.floor(row); s = u * 19 + .5 * (i % 2) + .25 * np.sin(i * 7); j = np.minimum(np.minimum(row - i, 1 - row + i) * 4.4, np.minimum(s % 1, 1 - s % 1) * 5.8); gap = smooth(j, .75, .15); k = lumps(np.stack([np.floor(s) * 3.7, i * 5.3, 0 * u], -1), 1, 5); q = lumps(P, 1.8, 6); inn = v > .62; return np.where(inn, 0, -.9 * gap + .8 * (q - .5)), np.where(inn, .10, (.35 + .75 * k + .5 * q) * (1 - .75 * gap))
    pot(g, C, prof, np.array((.160, .155, .150)), 'rock', rel, (200, 90)); pot(g, C, [(r - 4, 3), (.2, 3)], (.006, .007, .008), 'dark', n=(30, 4))
    for i in range(24): a = i / 24 * TAU + R.normal(0, .05); stone(g, C + ((r - 1.7) * math.cos(a), (r - 1.7) * math.sin(a), H), (2.6, 2.2, 1.7), ROCK * R.uniform(.5, 1.25), 8, 1., (26, 18))
    Z = lambda y, b: (b - y) / .866
    bar(g, p(15, 94), p(11, 46, Z(46, 94)), 3.0, BARK, bend=.8, grain=1.8); bar(g, p(11, 48, Z(48, 94)), p(4.5, 34, Z(34, 94)), 2.4, BARK, bend=.5, grain=1.8, taper=.8); bar(g, p(11.5, 48, Z(48, 94)), p(16, 39, Z(39, 94)), 2.0, BARK * .9, bend=.5, grain=1.8, taper=.8)
    bar(g, p(53, 74), p(51, 24, Z(24, 74)), 2.9, BARK * .95, bend=.8, grain=1.8); bar(g, p(51, 27, Z(26, 74)), p(47.5, 2, Z(2, 74)), 2.0, BARK, bend=.5, grain=1.8, taper=.8); bar(g, p(51, 27, Z(26, 74)), p(58, 7, Z(7, 74)), 2.4, BARK, bend=.5, grain=1.8, taper=.8)
    A, B = p(9, 48, 52), p(56, 11, 73); bar(g, A, B, 1.9, BARK * (.75, 1.15, 1.05), bend=.7, grain=1.8); m = A + (B - A) * .55; tie(g, m, B - A, 2.5, CORD * .9, 7, .8); line(g, [m - (0, 1, 2), C + (3, 0, H - 2)], .7, CORD * .8)


# ---- sieves on a stand
def sieve(ox, oy, w, f, flip):                                 # w: the picture turns over around w / 2
    X = (lambda x: w - x) if flip else (lambda x: x); p = lambda x, y, z=0.: at(ox + X(x), oy + y, z); LOG = np.array((.115, .088, .072)); RIM, NET = np.array((.250, .125, .075)), np.array((.200, .135, .080)); TI = np.array((.46, .43, .30))
    def disc(c, a, b, z0, z1, rim, n, col, dark):           # a round tray; a and b: its half axes on the picture
        c, a, b = np.array(c, float), np.array(a, float), np.array(b, float); zz = lambda t: z0 + (z1 - z0) * t; Q = lambda r, t, d=0.: (lambda x: p(x[0], x[1], np.clip(zz(.5 - .5 * (x[1] - c[1]) / (abs(a[1]) + abs(b[1]) + 1e-6)), 0, None)) + np.array((0, -.8, .5)) * d)(c + a * r * math.cos(t) + b * r * math.sin(t)); T = np.linspace(0, TAU, 61)
        g_tube(g, 'timber', np.array([Q(1, t, 1.5) for t in T]), rim, RIM, 9); g_tube(g, 'timber', np.array([Q(.93, t, .4) for t in T]), rim * .8, RIM * .6, 8); g.add('cane', np.array([Q(r, t, -.7) for r in (0, .5, .98) for t in T[:-1]]), [(i * 60 + j, i * 60 + (j + 1) % 60, (i + 1) * 60 + (j + 1) % 60, (i + 1) * 60 + j) for i in range(2) for j in range(60)], NET * dark * 1.8, True, True)
        for way in (0, 1):
            for i in range(n):
                s = (i + .5) / n * 2 - 1; e = math.sqrt(1 - s * s) * .95; m = max(5, int(n * e) * 2 + 1); L = [Q(math.hypot(s, v), math.atan2(*((v, s) if way else (s, v))), .35 * (1 if (j + i + way) % 2 else -1) - .6) for j, v in enumerate(np.linspace(-e, e, m))]; g_tube(g, 'cane', np.array(L), .42, col * R.uniform(.45, .9), 5)
    for q0, q1, r in f['logs']: bar(g, p(*q0), p(*q1), r, LOG * R.uniform(.8, 1.3), bend=.35, grain=.9)
    for d in f['discs']: disc(*d, NET * (1.25, 1.1, 1) if f is FACE else NET, .95 if f is FACE else .75)
    for (x, y, z), T, r in f['ties']: tie(g, p(x, y, z), p(*T[1]) - p(*T[0]), r, TI, 3, .8)


BACK = dict(logs=[((2, 48, 24), (70, 10, 62), 2.4), ((2, 60, 12), (66, 28, 44), 2.4), ((10, 82), (17, 28, 60), 3.2), ((22, 85), (12, 50, 38), 3.4), ((64, 55), (72, 1, 62), 3.1), ((76, 58), (63, 26, 40), 3.3)], discs=[((26, 32), (25, -19), (9, 13), 14, 40, 1.7, 24)], ties=[((15.5, 38, 40), ((2, 48, 24), (70, 10, 62)), 4.6), ((14, 55, 24), ((2, 60, 12), (66, 28, 44)), 4.8), ((69, 11, 55), ((2, 48, 24), (70, 10, 62)), 4.4), ((66, 29, 36), ((2, 60, 12), (66, 28, 44)), 4.6)])
FACE = dict(logs=[((4, 47, 38), (72, 12, 54), 2.4), ((4, 68, 14), (60, 44, 30), 2.5), ((4, 96), (13, 58, 34), 3.3), ((15, 97), (4, 30, 62), 3.5), ((62, 40, 20), (64, 0, 54), 2.9)], discs=[((52.5, 53), (20, 29), (-22, 9), -6.5, 69.5, 1.7, 34), ((62, 67), (15, 19), (-16, 10), -6.5, 51.5, 1.5, 28)], ties=[((6.5, 44, 44), ((4, 47, 38), (72, 12, 54)), 4.8), ((9.5, 65, 22), ((4, 68, 14), (60, 44, 30)), 5.), ((64.5, 15, 52), ((4, 47, 38), (72, 12, 54)), 4.2)])     # a tray leans back only while its height grows less than 1.15 for each pixel up

# ---- ploughs: points and thickness of the parts, then the pins
PLOUGH = [([([(2, 1), (13, 20), (20, 33)], 2.7), ([(20, 32), (33, 27), (46, 19)], 3.3), ([(18, 29), (17, 19), (26, 11), (41, 6)], 1.9)], []), ([([(2, 2), (13, 33), (16, 46)], 2.6), ([(16, 45), (30, 53), (42, 59)], 3.5), ([(17, 39), (26, 33), (37, 40)], 1.9)], [((2, 12), (13, 7))]),
          ([([(39, 2), (28, 33), (26, 46)], 2.7), ([(27, 45), (13, 52), (1, 58)], 3.5), ([(25, 39), (15, 32), (5, 40)], 1.9)], [((28, 8), (39, 14))]), ([([(52, 2), (39, 20), (33, 38)], 2.9), ([(34, 38), (18, 32), (3, 23)], 4.2), ([(34, 38), (30, 24), (19, 11), (7, 8)], 2.3)], [])]


def plough(ox, oy, parts, pins):
    low = max(y for Q, r in parts for x, y in Q); f = lambda x, y: at(ox + x, oy + y, max(1.5, (low - y) * .75))
    for i, (Q, r) in enumerate(parts):
        t = np.linspace(0, 1, 22); P = curve(np.array([f(*q) for q in Q]), t); s = R.uniform(0, 99)
        rope(g, 'timber', P, [(r * (1 + .45 * x), r * .7) if i == 1 else (r * (.8 + .35 * math.sin(x * 3)), r * (.75 - .2 * x)) for x in t], np.array((.140, .100, .068)) * R.uniform(.85, 1.15), lambda u, v, P_, s=s: (.5 * (lumps(np.stack([np.cos(u * TAU) * 2.5, np.sin(u * TAU) * 2.5, v * 3 + s], -1), 1, 2) - .5), .45 + .9 * lumps(np.stack([np.cos(u * TAU) * 2.5, np.sin(u * TAU) * 2.5, v * 3 + s], -1), 1, 2)), (22, 40))
    for a, b in pins: bar(g, f(*a) + (0, -2, 0), f(*b) + (0, -2, 0), 1.3, np.array((.125, .09, .062)), bend=.2, nu=12)


if RID in ('cao-duo-c1', 'cao-duo-c2'):
    S.lay([[0, 1]]); (ox, oy), = S.spot
    if RID.endswith('1'): hay(ox, oy, 123, 94, 65, 108, [((8, 95), (122, 153), 12, 4), ((128, 154), (232, 96), 12, 4), ((26, 88), (66, 58), 9, 2), ((186, 62), (226, 88), 9, 2)], [(8, 90, 13, 4.5, .3), (62, 130, 15, 4.5, .6), (97, 146, 17, 3.6, .1), (131, 153, 15, 4, .3), (140, 146, 17, 4, 1.1), (47, 115, 18, 4.5, 2.2), (232, 93, 12, 4, .5)])
    else: hay(ox, oy, 137, 104, 66, 119, [((8, 103), (128, 164), 13, 4), ((134, 165), (255, 102), 13, 4), ((24, 96), (72, 66), 9, 2), ((206, 72), (244, 98), 9, 2)], [(8, 102, 14, 4.5, .4), (56, 138, 16, 4.5, .6), (22, 119, 11, 5, 1.2), (118, 167, 17, 4, .2), (78, 145, 17, 5, 1.5), (108, 160, 17, 4, 2.4), (182, 146, 17, 5, 1.6), (205, 142, 16, 4.5, 2.7), (240, 121, 11, 5, 1.2), (255, 104, 12, 4, .6)])
    S.finish(0)
elif RID == 'cao-jia-b1': S.lay([[0, 1]]); rack(*S.spot[0]); S.finish(.62, (.35, .30), 5)
elif RID == 'lun-che': S.lay([[0, 1]]); lying_wheel(*S.spot[0], (49, 38), 33, (14, 27, 81), ((13, 26), (52, 6)), (49.5, 8, 66), [((3, 74), (33, 91)), ((46, 60), (62, 71))], [((14, 82), (50, 65))]); S.finish(.34, (.42, .25), 20)
elif RID == 'lun-che-1': S.lay([[0, 1]]); lying_wheel(*S.spot[0], (31, 47), 30.5, (62.5, 6, 62), ((30, 22), (64, 5)), (31, 23, 74), [((58, 58), (75, 67)), ((19, 68), (43, 82))], [((31, 74), (62, 62))]); S.finish(.34, (.3, .25), 20)
elif RID == 'jia-zi-che': S.lay([[0, 1]]); cart(*S.spot[0]); S.finish(.45, (.40, .15))
elif RID in ('shi-nian-1', 'shi-nian-2'): S.lay([[0, 1]]); mill(*S.spot[0], RID.endswith('2')); S.finish(.5, (.46, .22), 10)
elif RID == 'jing-061-1': S.lay([[0, 1]]); well(*S.spot[0]); S.finish(.5, (.42, .28), 5)
elif RID == 'shai-zi': S.lay(cols=2); [sieve(S.spot[k][0], S.spot[k][1] + dy, w, f, w > 0) for k, f, w, dy in ((0, BACK, 0, 0), (1, BACK, 77, 0), (2, FACE, 0, 0), (3, FACE, 83.5, -2))]; S.finish(.75, (.30, .12), 4)
elif RID == 'li': S.lay(cols=2); [plough(*o, *q) for o, q in zip(S.spot, PLOUGH)]; S.finish(.75, (.42, .10), 4)
