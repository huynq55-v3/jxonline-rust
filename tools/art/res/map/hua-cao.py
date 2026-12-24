"""Lotus, reeds, grass, flowers and fallen leaves of Chu Tiên Trấn, as own models. No pixel of the original art is used.
From the original files come only where the flowers, leaves and stones stand, the size of the frames, and the mean colours.
  blender -b --factory-startup --python-exit-code 1 -P hua-cao.py -- OUT_FOLDER RESOURCE_ID [samples]"""
import runpy, sys, zlib
from pathlib import Path
sys.dont_write_bytecode = True
ART = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ART / 'lib')); sys.path.insert(0, str(Path(__file__).resolve().parent))
from build3d import *
from sculpt import *

argv = sys.argv[sys.argv.index('--') + 1:]
OUT[0], RID, SAMPLES = Path(argv[0]).resolve() / 'raw', argv[1], int(argv[2]) if len(argv) > 2 else 48
SAME = {'chui-zhi-da-ye-cong': 'da-ye-cong', 'chui-zhi-cao': 'cao', 'chui-zhi-cao-cong': 'cao-cong', 'di-mian-grass-1025-03': 'grass-1025-03', 'di-mian-flower-1028-04': 'flower-1028-04'}      # the original has these pictures twice
KIND = SAME.get(RID, RID); sys.argv = ['art', 'list']; A = runpy.run_path(str(ART / 'art'), run_name='lib'); SRC = A['load'](A['original'](A['res'](RID))); FR = [SRC['frame'](k) for k in range(SRC['n'])]
R = np.random.default_rng(zlib.crc32(KIND.encode())); LIFT = 60; g = Batch()
PIX = [np.array([p if p else (0, 0, 0, 0) for p in f[4]], float).reshape(f[1], f[0], 4) for f in FR]; GAP, COLS = 48, {'he-hua': 3, 'shu-ye': 1, 'wu-du-zhi-wu-2': 3}.get(KIND, 4); CW, CH = max(f[0] for f in FR) + GAP, max(f[1] for f in FR) + 40
JOIN = KIND == 'wu-du-zhi-wu-2'                                 # its frames are three parts of one bush
if JOIN: SPOT = [(20 + sum(f[0] for f in FR[:k]), 20) for k in range(3)]; W, H = 240, 190
else: SPOT = [((k % COLS) * CW + 20, (k // COLS) * CH + 24) for k in range(len(FR))]; W, H = CW * min(COLS, len(FR)), CH * -(-len(FR) // COLS)
MAT.update(leaf=material('leaf', .62, .16, .14, .12, dirt=.60), petal=material('petal', .7, .06, .06, .05, dirt=.30), pad=material('pad', .58, .20, .16, .25, dirt=.55), twig=material('twig', .9, .2, .2, .4, dirt=.6), rock=material('rock', .95, .22, .30, .5, dirt=.75))
linear = lambda c: (np.asarray(c, float) / 255) ** 2.2
unit = lambda v: v / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-9)


def at(x, y, foot, d=0.):
    """The point (x, y) of the picture. foot: the picture line of the ground under it; d: nearer to the viewer."""
    x, y, foot, d = np.broadcast_arrays(np.asarray(x, float), y, foot, d); return np.stack([x, -2 * (foot + .8660254 * LIFT) - d, (foot + d / 2 - y) / .8660254 + LIFT], -1)


def blur(m, r):
    k = np.exp(-np.arange(-int(3 * r) - 1, int(3 * r) + 2) ** 2 / (2 * r * r)); k /= k.sum(); n = len(k)
    for ax in (0, 1): m = np.apply_along_axis(lambda v: np.convolve(np.pad(v, n), k, 'same')[n:-n], ax, m)
    return m


def peaks(m, r, near, low=.18, most=400):                       # the middles of the spots of a mask, not nearer to each other than near
    b = blur(m * 1., r); P = []; yy, xx = np.mgrid[0:b.shape[0], 0:b.shape[1]]; top = max(b.max(), 1e-6)
    while len(P) < most:
        i = b.argmax(); y, x = divmod(i, b.shape[1])
        if b[y, x] < max(low, .12 * top): break
        P.append((x + .5, y + .5)); b[(xx - x) ** 2 + ((yy - y) * 1.25) ** 2 < near ** 2] = 0
    return P


def spots(m, n):                                                # n random points inside a mask
    I = np.argwhere(m); q = I[R.integers(0, len(I), n)] + R.random((n, 2)); return q[:, 1], q[:, 0]


def palette(p, m, n=5):                                         # a few mean colours of an area, from dark to light
    c = p[m][:, :3]; c = c[np.argsort(c.mean(1))]; return [linear(q.mean(0)) for q in np.array_split(c, n) if len(q)]


greenness = lambda c: smooth((c[..., 1] - np.maximum(c[..., 0], c[..., 2])) / (c.max(-1) + 12), -.03, .07)


def tones(im):
    """The mean colour and the contrast of the original, for the green parts and for the others (flowers, stones, dry leaves) apart."""
    o = np.concatenate([p.reshape(-1, 4) for p in PIX]); kind = greenness; q, n = o[(o[:, 3] > 200) & (o[:, :3].max(1) > 34)][:, :3], im[(im[..., 3] > 200) & (im[..., :3].max(-1) > 34)][:, :3]; L = []
    for f in (lambda c: kind(c), lambda c: 1 - kind(c)):
        a, b = f(q), f(n)
        if a.sum() < 25 or b.sum() < 25: L.append((1., np.ones(3))); continue
        ma, mb = np.average(q, 0, a), np.average(n, 0, b); sa, sb = (math.sqrt(np.average((c.mean(1) - m.mean()) ** 2, weights=w)) / m.mean() for c, m, w in ((q, ma, a), (n, mb, b))); e = float(np.clip(sa / sb, .8, 1.35)); L.append((e, np.clip(ma / np.average(255 * (n / 255) ** e, 0, b), .4, 2.4))); print('TONE', RID, 'old', ma.round(), 'raw', mb.round(), 'gamma', round(e, 2), 'gain', L[-1][1].round(2))
    c = im[..., :3]; w = kind(c)[..., None]; r = lambda t: 255 * (np.clip(c, 0, 255) / 255) ** t[0] * t[1]; return np.concatenate([np.clip(w * r(L[0]) + (1 - w) * r(L[1]), 0, 255), im[..., 3:]], -1)


# ---- leaves and flowers
def leaves(P, D, length, width, C, droop=.3, up=(0, 0, 1.), oval=False, fold=.25, n=7, mat='leaf', tip=1.25, rib=1.2, wave=0., fall=0.):
    """Many leaves at once. P: where they start, D: where they point. droop bends them away from up, fall bends them to the ground; fold makes a hollow along the middle."""
    P, D = np.asarray(P, float).reshape(-1, 3), unit(np.asarray(D, float).reshape(-1, 3)); N = len(P)
    if not N: return
    L, W, B, A_ = (np.broadcast_to(np.asarray(q, float), N)[:, None] for q in (length, width, droop, fall)); C = np.broadcast_to(np.asarray(C, float), (N, 3)); U = np.broadcast_to(np.asarray(up, float), (N, 3)); t = np.linspace(0, 1, n)[None]; s = unit(np.cross(D, U) + 1e-6); z = unit(np.cross(s, D))
    M0 = P[:, None] + D[:, None] * (L * t)[..., None] - z[:, None] * (B * L * t ** 2)[..., None] - np.array((0, 0, 1.)) * (A_ * L * t ** 2.2)[..., None]; w = W * (np.sin(math.pi * t ** .75) ** .8 if oval else np.minimum(1, .35 + t * 5) * (1 - t ** 2.2) ** .8) * .5 + .03; q = R.uniform(0, TAU, (N, 1)); side = s[:, None] * w[..., None]; h = z[:, None] * (w * fold * 2 + wave * W * np.sin(9 * t + q))[..., None]
    V = np.stack([M0 - side + h, M0, M0 + side + h * .9], 2); k = (.62 + (tip - .62) * t)[:, :, None] * np.array([1, rib, .9]); K = C[:, None, None] * k[..., None]; b = np.arange(N)[:, None, None] * n * 3 + np.arange(n - 1)[None, :, None] * 3 + np.arange(2)[None, None]; b = b.reshape(-1)
    g.add(mat, V.reshape(-1, 3), np.stack([b, b + 1, b + 4, b + 3], -1).tolist(), np.clip(K, 0, .95).reshape(-1, 3), True, True)


def ring_of(c, N, n, r, w, col, cup=.3, droop=0., start=0., oval=True, mat='petal', gap=0., tip=1.1, fold=.2, spread=.06):      # petals around a middle that looks along N
    N = unit(np.asarray(N, float)); u = unit(np.cross(N, (.31, .9, .2))); v = np.cross(N, u); a = start + np.arange(n) / n * TAU + R.normal(0, spread, n); D = np.cos(a)[:, None] * u + np.sin(a)[:, None] * v; leaves(np.asarray(c) + D * gap, D + cup * N, r * R.uniform(.9, 1.08, n), w, np.asarray(col) * R.uniform(.86, 1.12, (n, 1)), droop, N, oval, fold, 6, mat, tip, 1.05)


def bead(c, r, col, mat='petal'): f, t = np.meshgrid(np.linspace(.05, math.pi - .05, 6), np.linspace(0, TAU, 8, endpoint=False), indexing='ij'); V = np.asarray(c) + np.stack([np.sin(f) * np.cos(t), np.sin(f) * np.sin(t), np.cos(f)], -1).reshape(-1, 3) * r; g.add(mat, V, [(i * 8 + j, (i + 1) * 8 + j, (i + 1) * 8 + (j + 1) % 8, i * 8 + (j + 1) % 8) for i in range(5) for j in range(8)], col, True, True)


def stem(p, q, r, col, bend=2., n=9, mat='leaf'):               # from the ground p to the flower q, a little bent
    p, q = np.asarray(p, float), np.asarray(q, float); t = np.linspace(0, 1, n)[:, None]; b = R.normal(0, bend, 3) * (1, 1, .2); P = p * (1 - t) + q * t + b * (4 * t * (1 - t)); g_tube(g, mat, P, np.linspace(r * 1.15, r * .8, n), col, 6); return P


def flower(c, N, r, col, kind, eye=(.60, .36, .03)):
    if kind == 'daisy': ring_of(c, N, 13, r, r * .36, col, .06, .15); ring_of(np.asarray(c) + unit(np.asarray(N, float)) * .4, N, 10, r * .72, r * .30, np.asarray(col) * 1.08, .22, .1, .2); bead(np.asarray(c) + unit(np.asarray(N, float)) * .5, r * .24, eye)
    elif kind == 'cup': ring_of(c, N, 5, r, r * .92, col, .55, .35, R.uniform(0, 6)); bead(np.asarray(c) + unit(np.asarray(N, float)) * r * .25, r * .2, eye)
    elif kind == 'ball': [ring_of(c, N, n, r * q, r * .80, col, h, .35, R.uniform(0, 6), fold=.12, tip=1.) for n, q, h in ((8, 1., .05), (7, .88, .45), (6, .72, 1.1), (4, .5, 2.4))]
    elif kind in ('umbel', 'spider'):                           # thin stalks in all directions, a small flower at the end of each
        n = 20 if kind == 'umbel' else 38; D = unit(R.normal(0, 1, (n, 3)) + np.asarray(N, float) * .75); e = np.asarray(c) + D * (r * R.uniform(.7, 1.08, n))[:, None]
        if kind == 'umbel':
            leaves(np.repeat(np.asarray(c)[None], n, 0), D, r * .75, .34, (.055, .085, .035), 0, n=3)
            for p, d in zip(e, D): ring_of(p - d * 1.2, d, 5, 2.0, 1.15, np.asarray(col) * R.uniform(.7, 1.2), .8, .5, R.uniform(0, 6))
        else: leaves(np.repeat(np.asarray(c)[None], n, 0), D, np.linalg.norm(e - np.asarray(c), axis=1), .40, col, R.uniform(-.2, .5, n), n=5, mat='petal', tip=1.2, fold=.1); [bead(p, .48, np.asarray(col) * 1.1) for p in e[::2]]


def rnd(n, up=.6, flat=1.): return unit(np.stack([R.normal(0, 1, n), -R.normal(.25, 1, n) * flat, R.normal(up, .5, n)], -1))      # directions, more of them up and to the viewer


# ---- grass and stones
def mean_colour(p, r=5.):                                       # the soft mean colour around each point
    a = (p[..., 3] > 150) * 1.; b = blur(a, r) + 1e-3; return np.stack([blur(p[..., i] * a, r) / b for i in range(3)], -1)


def grasses(p, ox, oy, m, high, per, wide=.95, fan=.5, light=1.6, blades=13):
    """Tufts of thin bent blades in the mask m. per: how many pixels for one tuft."""
    if m.sum() < 30: return
    C = linear(mean_colour(p)); X, Y = spots(m, int(m.sum() / per)); top = np.array([np.nonzero(m[:, i])[0].min() if m[:, i].any() else 0 for i in range(m.shape[1])]); low = np.array([np.nonzero(m[:, i])[0].max() if m[:, i].any() else 0 for i in range(m.shape[1])]); w = m.shape[1]
    for x, y in zip(X, Y):
        i = min(w - 1, int(x)); l = high * R.uniform(.6, 1.1); y = min(low[i] + 1., y + l * .6); l = min(l, (y - top[i]) * 1.25 + 3) * 1.22; n = int(blades * R.uniform(.6, 1.2)); side = (x / w - .5) * .7; a = R.normal(side, fan, n); k = l * R.uniform(.45, 1.1, n) * np.clip(1.15 - .35 * np.abs(a), .4, 1); room = np.where(a > 0, w - x, x); k = np.minimum(k, room / np.maximum(np.abs(np.sin(a)), .15) * .9); c = C[min(p.shape[0] - 1, int(y - l * .3)), i] * R.uniform(.55, 1.5) * light
        leaves(at(ox + x + R.normal(0, 1.3, n), oy + y + R.normal(0, .5, n), oy + y), np.stack([np.sin(a) * .8, -R.normal(.05, .35, n), np.cos(a)], -1), k * 1.1, wide * R.uniform(.7, 1.25, n), c * R.uniform(.45, 1.7, (n, 1)) * (1 + R.normal(0, .12, (n, 3))), R.uniform(-.1, .3, n), (0, -1., .3), n=9, tip=1.5, fall=R.uniform(.0, .75, n) * np.minimum(1, .3 + 1.3 * np.abs(a)))


def chunk(x, y, rx, ry, col, ox, oy, faces=11, rough=1., deep=.85, d=0., foot=.85, moss=0.):
    """A broken stone: a ball cut by many planes, with a rough skin. faces=0: a round pebble."""
    nf, nt = 46, 72; f, t = np.meshgrid(np.linspace(.03, math.pi - .03, nf), np.linspace(0, TAU, nt, endpoint=False), indexing='ij'); D = np.stack([np.sin(f) * np.cos(t), np.sin(f) * np.sin(t), np.cos(f)], -1); s = R.uniform(0, 500, 3); T = min(rx, ry)
    if faces: G = unit(R.normal(0, 1, (faces, 3)) + (0, -.35, .25)); h = R.uniform(.60, .95, faces) / np.maximum(D @ G.T, .05); h = np.minimum(h, 1.25); r = -.05 * np.log(np.exp(-h / .05).sum(-1))
    else: r = np.ones(f.shape) + .22 * (lumps(D * 1.4 + s, 1., 2) - .5)
    Q = D * np.array((rx, rx * deep, ry / .9)); a, b, e = lumps(Q + s, T * .55 + 1.2, 3) - .5, lumps(Q + s, 2.0, 4) - .5, lumps(Q + s, .9, 5) - .5; r = r * (1 + rough * (.30 * a + .09 * b)); ridge = 1 - 4 * np.abs(lumps(Q + s, T * .5 + 1.5, 6) - .5); r = r - .10 * rough * smooth(ridge, .70, 1.)
    k = np.clip((1 + 1.1 * a + .7 * b + .5 * e) * (1 - .45 * rough * smooth(ridge, .68, 1.)), .2, 2.); C = np.asarray(col) * k[..., None]; w = np.clip(moss * 2.2 * smooth(lumps(Q + s, 3.2, 7) + .25 * (moss - .5), .40, .62), 0, 1)[..., None]; C = C * (1 - w) + w * np.array((.070, .105, .026)) * k[..., None]
    P = at(ox + x, oy + y, oy + y + ry * foot, d) + Q * r[..., None]; F = [(i * nt + j, (i + 1) * nt + j, (i + 1) * nt + (j + 1) % nt, i * nt + (j + 1) % nt) for i in range(nf - 1) for j in range(nt)] + [tuple(range(nt)), tuple((nf - 1) * nt + j for j in range(nt))[::-1]]; g.add('rock', P.reshape(-1, 3), F, C.reshape(-1, 3), True, True)


# ---- a bush: leaves and flowers in the outline of the old one
def bush(p, ox, oy, blooms, leaf, green, stems=6, face=(0, .75, .8), spread=1., thin=.34, wood=(.050, .050, .022)):
    """blooms: rows of (mask, size, least distance, colour, kind). leaf: length, width, how many for one pixel. green: the mask of the leaves."""
    al = p[..., 3] > 150; h, w = al.shape; ys, xs = np.nonzero(green if green.any() else al); foot = np.percentile(ys, 98) + 1; mx = np.median(xs[ys > np.percentile(ys, 80)]); rx, ry = max(6, (np.percentile(xs, 98) - np.percentile(xs, 2)) / 2), max(6, (np.percentile(ys, 98) - ys.min()) / 2); cx, cy = xs.mean(), ys.mean(); C = palette(p, green)
    deep = lambda x, y: np.sqrt(np.clip(1.05 - ((x - cx) / rx) ** 2 - ((y - cy) / ry) ** 2, .02, 1)) * rx * .8 * spread
    def place(x, y, front): e = deep(x, y); d = e * front; f = oy + np.maximum(foot, y + 1); return at(ox + x, oy + y, f, np.maximum(d, -2 * (f - oy - y) + .5))
    n = int(green.sum() * leaf[2]); x, y = spots(green, n); f = R.uniform(-1, 1, n); P = place(x, y, f); out = np.stack([(x - cx) / rx, -f * .8, (cy - y) / ry * .7], -1); D = unit(out * .9 + rnd(n, .25) * .8); L = leaf[0] * R.uniform(.6, 1.2, n); c = np.array(C)[np.clip(((R.random(n) * .7 + .3 * (f * .5 + .5)) * len(C)).astype(int), 0, len(C) - 1)]; leaves(P - D * L[:, None] * .5, D, L, leaf[1] * R.uniform(.75, 1.2, n), c * R.uniform(.75, 1.25, (n, 1)), R.uniform(0, .5, n), unit(np.stack([0 * x, 0 * x - .5, 0 * x + 1.], -1) + R.normal(0, .35, (n, 3))), True, tip=1.35)
    T = []
    for m, r, near, col, kind in blooms:
        for x, y in peaks(m, max(.8, r * .45), near):
            c = place(np.array(x), np.array(y), R.uniform(.35, .95)); N = np.array((R.normal((x - cx) / rx * .5, .3), -face[1] + R.normal(0, .25), face[2] + R.normal(0, .25))); q = m[max(0, int(y) - 1):int(y) + 2, max(0, int(x) - 1):int(x) + 2]; flower(c, N, r * R.uniform(.85, 1.12), np.asarray(col) * R.uniform(.88, 1.08), kind, np.asarray(col) * .75 + (.06, .05, 0)); T.append(c - unit(N) * .4)
    k = R.permutation(len(P))[:stems * 3]; T += [P[i] for i in k]
    for q in T: b = at(ox + mx + (q[0] - ox - mx) * R.uniform(.15, .45), oy + foot - R.uniform(0, 2), oy + foot, R.uniform(-3, 3)); stem(b, q, thin, wood, 1.6)
    return foot


# ---- each kind of plant
def lotus():
    PINK, CREAM, G1, G2, TEAL = np.array((.80, .20, .30)), np.array((.85, .60, .55)), np.array((.055, .190, .030)), np.array((.105, .270, .030)), np.array((.018, .115, .055))
    def pad(c, r, notch, col, N=(0, 0, 1.), cup=.04, wave=.03, veins=17, open_=.16):      # a round leaf with a cut to the middle
        N = unit(np.asarray(N, float)); u = unit(np.cross(N, (0, 1., .05))); v = np.cross(N, u); nr, na = 16, 150; t = np.linspace(0, 1, nr)[:, None]; a = notch + np.linspace(open_, TAU - open_ * .7, na)[None]; q = R.uniform(0, 9); edge = 1 + .035 * np.sin(3 * a + q) + .02 * np.sin(7 * a + 2 * q); rad = r * edge * t; vein = np.exp(-((np.abs((a - notch) / TAU * veins % 1 - .5)) * TAU / veins * r * t / .42) ** 2) * smooth(t, .04, .16); fork = np.exp(-((np.abs((a - notch) / TAU * veins * 2 % 1 - .5)) * TAU / veins / 2 * r * t / .34) ** 2) * smooth(t, .55, .7)
        h = r * (cup * t ** 2.2 + wave * t ** 2 * np.sin(5 * a + q) + .5 * wave * t ** 3 * np.sin(11 * a + 2 * q)) - .10 * vein; P = np.asarray(c) + (rad * np.cos(a))[..., None] * u + (rad * np.sin(a))[..., None] * v + h[..., None] * N; b = lumps(P, r * .5 + 2, 5) - .5; f = lumps(P, 2.2, 6) - .5; k = (1 + .95 * b + .55 * f) * (1 + .20 * np.maximum(vein, .5 * fork)) * (1 + .25 * np.exp(-((1 - t) * r / .8) ** 2)) * (.80 + .2 * t)
        C = np.asarray(col) * np.clip(k, .3, 2.2)[..., None] * (1 + (b * np.array((.9, 0, -.4))[:, None, None]).transpose(1, 2, 0)); g.add('pad', P.reshape(-1, 3), [(i * na + j, i * na + j + 1, (i + 1) * na + j + 1, (i + 1) * na + j) for i in range(nr - 1) for j in range(na - 1)], C.reshape(-1, 3), True, True)
    def blossom(c, r, N, shut=0.):                              # petals in three rings around a yellow heart
        N = unit(np.asarray(N, float)); 
        for n, q, cup, w, k, bend in ((8, 1., .16, .50, .92, -.30), (8, .92, .55, .48, 1.0, -.28), (6, .72, 1.3, .42, 1.12, -.2)):
            u = unit(np.cross(N, (.3, .9, .2))); v = np.cross(N, u); a = np.arange(n) / n * TAU + R.uniform(0, 1) + R.normal(0, .07, n); D = np.cos(a)[:, None] * u + np.sin(a)[:, None] * v; leaves(np.asarray(c) + D * r * .07, D + (cup + shut) * N, r * q * R.uniform(.92, 1.05, n), r * w * 1.28, (PINK * .55 + CREAM * .45) * k, bend, N, True, .14, 9, 'petal', .95, 1.10); 
            leaves(np.asarray(c) + D * r * (.07 + q * .48) + (cup + shut) * N * r * .44 * q + N * .3, D + (cup + shut + .25) * N, r * q * .50, r * w * .55, PINK * 1.02, bend * .6, N, True, .2, 6, 'petal', 1.0, 1.05) if r > 30 else None
        bead(np.asarray(c) + N * r * .16, r * .15, (.55, .52, .10)); n = 26; D = unit(R.normal(0, 1, (n, 3)) + N * 1.4); leaves(np.repeat((np.asarray(c) + N * r * .06)[None], n, 0), D, r * .32, r * .035, (.78, .52, .10), .1, n=4, mat='petal', tip=1.4)
    # the plant with high leaves
    ox, oy = SPOT[0]; F = oy + 77.
    def high(x, y, r, col, tilt, d, foot): c = at(ox + x, oy + y, F, d); pad(c, r, R.uniform(0, 6), col, tilt, .20, .15, 15, .05); stem(at(ox + foot, F - 2, F, d * .4), c - np.array((0, 0, .6)), .55, (.060, .110, .028), 3, 12)
    for a in ((86, 13, 20, G1 * .95, (-.1, .06, 1.), -14, 91), (69, 27, 9, G2 * .8, (.1, -.2, .9), -8, 88), (19, 43, 16.5, G1 * 1.05, (-.25, -.05, .95), 3, 82), (57, 42, 14, G1, (-.1, .0, 1), 0, 88), (94, 45, 18, G1 * 1.1, (.1, -.15, 1), 4, 92), (128, 46, 17, G1, (.3, -.1, .9), 0, 97), (30, 67, 14.5, TEAL * .8, (-.4, -.7, .55), 14, 84), (43, 57, 10, TEAL, (-.2, -.5, .8), 9, 86), (118, 62, 15, G1 * 1.15, (.55, -.5, .55), 12, 96), (70, 65, 22, TEAL * 1.1, (-.12, -.62, .75), 20, 90)): high(*a)
    for x, y, r, N, shut, d in ((100, 24, 12.5, (.05, -.55, .8), .25, 8), (49.5, 25, 7.5, (-.1, -.1, 1), 2.6, 4), (57, 13, 5, (.1, 0, 1), 3.2, -4)): c = at(ox + x, oy + y, F, d); blossom(c, r, N, shut); stem(at(ox + 90, F - 2, F, 0), c, .6, (.070, .115, .035), 3, 12)
    for x, y in ((133, 23), (131, 42)): c = at(ox + x, oy + y, F, 3); skin(g, 'leaf', [(c + (0, 0, z), np.array((q, 0, 0)), np.array((0, q, 0))) for z, q in ((-4, .8), (-1, 2.6), (1.2, 3.4), (1.6, 3.2))], (.105, .150, .050), None, (24, 14)); [bead(c + (1.9 * math.cos(i * 2.4) * (i / 7) ** .5, 1.9 * math.sin(i * 2.4) * (i / 7) ** .5, 1.7), .5, (.05, .06, .02), 'leaf') for i in range(8)]; stem(at(ox + 94, F - 2, F, 0), c - (0, 0, 4), .55, (.065, .105, .032), 3, 12)
    ox, oy = SPOT[1]; blossom(at(ox + 21, oy + 18.5, oy + 26), 18.5, (.02, -.78, .62))
    # the leaves that swim
    ox, oy = SPOT[2]; BIG = ((575, 22, 38), (563, 68, 47), (640, 48, 38), (716, 64, 45), (785, 40, 36), (608, 105, 31), (765, 110, 45), (530, 152, 26), (596, 140, 37), (670, 152, 36), (597, 188, 60), (664, 211, 36), (737, 176, 47), (740, 219, 37)); SMALL = ((712, 14, 18), (750, 18, 20), (683, 32, 17), (660, 82, 22), (685, 98, 21), (704, 120, 20), (835, 52, 17), (858, 60, 18), (832, 74, 18), (800, 74, 15), (879, 75, 15), (497, 98, 18), (478, 120, 15), (520, 122, 22), (548, 117, 17), (512, 190, 12), (536, 190, 13), (806, 141, 17), (775, 152, 14), (798, 154, 11), (572, 232, 17), (612, 236, 22), (597, 253, 21), (635, 252, 16), (684, 182, 17))
    for i, (x, y, r) in enumerate(SMALL): pad(at(ox + (x - 454) / 2.2, oy + y / 2.2, oy + y / 2.2) + (0, 0, .5 + .05 * i), r / 2.2, R.uniform(0, 6), G2 * R.uniform(.85, 1.15), cup=.02, veins=11)
    for i, (x, y, r) in enumerate(BIG): pad(at(ox + (x - 454) / 2.2, oy + y / 2.2, oy + y / 2.2) + (0, 0, 2.2 + .55 * i), r / 2.2, R.uniform(-.9, .9), (TEAL * 1.25 if i > 11 else G1 * R.uniform(.9, 1.2)), (R.normal(0, .015), R.normal(0, .015), 1), .015, .012)


def reeds():
    CREAM, STALK = np.array((.80, .70, .36)), np.array((.055, .075, .026))
    for p, (ox, oy) in zip(PIX, SPOT):
        al = p[..., 3] > 150; r_, g_, b_ = p[..., 0], p[..., 1], p[..., 2]; m = al & (r_ > 118) & (g_ > 105) & (r_ > b_ + 28) & (r_ > g_ - 14); C = palette(p, al & (g_ > r_ + 8)); solid = p[..., 3] > 110
        for x, y in peaks(m, 1.5, 6.5, .20):
            q = solid & (np.abs(np.arange(p.shape[1]) - x)[None] < 9) & (np.arange(p.shape[0])[:, None] > y + 22) & (p[..., :3].sum(-1) > 60) & (g_ > b_); I = np.argwhere(q); fy, fx = (I[I[:, 0].argmax()] + .5) if len(I) else (min(p.shape[0] - 1, y + 55), x); fy = min(fy, y + 74) - R.uniform(0, 3); fx += R.normal(0, .8); F = oy + fy; top = at(ox + x, oy + y + 2, F); foot = at(ox + fx, F, F); S = stem(foot, top, .62, STALK, 2.2, 24); n = int(R.integers(9, 14)); k = np.sort(R.uniform(.12, .78, n)); P = np.array([S[int(i * 23)] for i in k]); hgt = fy - y; s = np.where(np.arange(n) % 2, 1, -1); a = s * R.uniform(.35, .85, n)
            leaves(P, np.stack([np.sin(a), -R.normal(0, .4, n), np.cos(a)], -1), hgt * R.uniform(.32, .56, n), R.uniform(.75, 1.15, n), np.array(C)[R.integers(0, 5, n)] * R.uniform(.7, 1.3, (n, 1)), R.uniform(-.1, .3, n), (0, -1., .25), n=13, tip=1.45, fall=R.uniform(.45, 1.15, n)); n = 4; a = R.normal(0, .20, n)
            leaves(foot + R.normal(0, .8, (n, 3)) * (1, 1, 0), np.stack([np.sin(a), -R.normal(0, .3, n), np.cos(a)], -1), hgt * R.uniform(.40, .68, n), R.uniform(1.1, 1.6, n), np.array(C)[R.integers(0, 4, n)] * .85, R.uniform(.05, .2, n), (0, -1., .25), n=11, tip=1.4, fall=R.uniform(.05, .45, n))
            d = np.array((R.normal(.15, .3), 0, 1.)); q = np.linspace(-3.4, 5., 8)[:, None]; g_tube(g, 'petal', top + d * q, np.array((.5, 1., 1.25, 1.3, 1.2, 1., .7, .25)), CREAM * .8, 8); n = 130; t = R.random(n) ** .85; z = top + d * ((t - .35) * 9.5)[:, None] + (np.array((.9, 0, -.6)) * np.sign(d[0])) * ((t ** 2) * 2.6)[:, None]; D = unit(np.stack([R.normal(0, .6, n) + d[0], R.normal(0, .6, n), R.uniform(.4, 1.4, n)], -1)); leaves(z, D, R.uniform(2.2, 3.8, n) * (1.2 - .6 * t), R.uniform(.8, 1.3, n), CREAM * R.uniform(.55, 1.15, (n, 1)) * (1, .96, .8), .35, n=4, mat='petal', tip=1.15)


def fallen():                                                   # dry leaves on the ground
    for p, (ox, oy) in zip(PIX, SPOT):
        al = p[..., 3] > 120; lum = p[..., :3].sum(-1)
        for x, y in peaks(al & (lum > 90), 1.2, 5.0, .17):
            q = p[max(0, int(y) - 3):int(y) + 4, max(0, int(x) - 3):int(x) + 4]; c = q[q[..., 3] > 120][:, :3]; c = linear(c[c.sum(1) >= np.median(c.sum(1))].mean(0)); a = R.uniform(0, TAU); D = np.array((math.cos(a), math.sin(a), R.uniform(-.1, .35))); l = R.uniform(6., 9.5); P = at(ox + x, oy + y, oy + y) + (0, 0, R.uniform(.6, 2.2)) - D * l * .5; up = unit(np.array((R.normal(0, .35), R.normal(-.1, .35), 1.)))
            leaves([P], [D], l, l * R.uniform(.45, .62), c * 1.25, R.uniform(-.35, .45), up, True, R.uniform(.12, .45), 10, 'leaf', 1.05, .62, .10); leaves([P + D * .4], [-D + (0, 0, .1)], l * .25, .55, c * .5, .2, n=4)


WHITE, GREY, BROWN, PEBBLE = np.array((.52, .49, .42)), np.array((.30, .30, .28)), np.array((.34, .265, .185)), np.array((.17, .125, .085)); LIME, PALE = np.array((.150, .260, .030)), np.array((.130, .185, .055))
PILE = [(43, 47, 9, 6), (60, 37, 7, 5), (68, 42, 6, 4), (57, 49, 8, 6), (73, 48, 8, 6), (80, 37, 8, 4.5), (32, 59, 8, 6), (58, 59, 9, 7), (67, 63, 8, 8), (44, 62, 7, 6), (50, 41, 6, 5), (36, 53, 6, 5)]; FOOT = [(28, 73, 8, 5.5), (40, 73, 9, 5), (50, 69, 7, 7), (74, 72, 7, 6), (61, 73, 7, 5.5), (24, 66, 5, 5)]
HERB = ([(111, 4), (132, 3), (100, 27), (136, 33)], [(105, 27, 4), (113, 12, 5), (127, 7, 4), (136, 10, 5), (125, 17, 4), (131, 18, 5), (120, 27, 6), (133, 29, 9), (127, 34, 7), (139, 35, 7), (117, 37, 6), (110, 34, 5), (134, 43, 6), (128, 49, 7), (122, 42, 6), (131, 54, 6)])
GREENERY = [(10, 67, 10), (20, 60, 9), (33, 56, 10), (25, 52, 8), (44, 44, 11), (44, 33, 9), (52, 62, 9), (47, 71, 11), (56, 48, 9), (70, 82, 11), (89, 72, 12), (109, 58, 11), (110, 67, 10), (97, 64, 8)]
ROOT_STONES = [(41, 53, 5, 5.5)]; move = lambda L, x, y: [(a + x, b + y, *c) for a, b, *c in L]
# for each frame: piled lime stones, stones with moss, other stones (their colour first), ferns (their colour first), root, herb
CORNER = {0: ([], [], (BROWN, [(75, 46, 6.5, 12), (65, 60, 9, 11), (77, 63, 8, 9)]), (PALE, GREENERY), None, None), 1: (PILE, FOOT, (GREY, [(154, 63, 5.5, 3), (122, 72, 3.5, 2.5), (131, 58, 3, 2)]), (LIME, [(80, 63, 12), (101, 61, 12), (88, 74, 9), (102, 73, 9)]), None, None),
    2: (move(PILE, -15, -17), move(FOOT, -15, -15), (np.array((.37, .33, .22)), [(82, 11, 11.5, 11), (83, 29, 12.5, 12)]), (LIME, [(72, 47, 12), (92, 45, 12), (79, 56, 9), (92, 56, 9), (97, 37, 8)]), None, None), 4: ([], [], (PEBBLE, [(31, 71, 7, 7), (22, 77.5, 5, 3), (43, 75, 4, 3), (50, 78, 5, 3.5), (32, 79, 2.6, 1.5), (39, 81.5, 4, 2)]), (PALE, [q for q in GREENERY if q[0] != 10 and q[:2] != (47, 71)] + [(66, 66, 10), (78, 62, 9)]), None, None), 5: ([], [], (GREY, []), (PALE, []), None, None),
    6: ([], [], (WHITE * 1.15, [(17, 46, 6, 6), (55, 24, 4, 4), (62, 33, 5, 4), (106, 57, 6, 4), (130, 61, 7, 5), (36, 65, 3, 2), (60, 67, 3, 3.5), (70, 72, 6, 6), (97, 71, 3, 2.5), (120, 57, 2, 2), (65, 41, 2, 2)]), (PALE, []), None, None), 7: ([], [], (WHITE * .8, [(42, 44, 5, 5), (85, 34, 5, 5), (78, 23, 3, 3), (84, 67, 4, 4), (94, 72, 6, 6.5), (130, 57, 6, 3.5), (153, 61, 6, 4), (144, 57, 3, 2), (60, 64, 3, 2)]), (np.array((.030, .055, .015)), [(66, 66, 8), (74, 67, 7)]), (40, 52), None),
    8: ([], [], (WHITE * .7, ROOT_STONES + [(60, 73, 3.5, 2.2), (84, 76, 4, 3.5), (93, 80, 6, 6), (122, 79, 3, 2), (155, 71, 4, 3), (85, 41, 4, 4), (79, 31, 3, 3), (114, 54, 4, 4)]), (LIME, [(128, 67, 11), (147, 66, 12), (148, 45, 11), (159, 47, 9), (135, 76, 9), (148, 76, 9), (155, 56, 8)]), (40, 59), HERB),
    9: ([], [], (WHITE * .6, [(93, 81, 6, 5.5), (120, 79, 3, 2), (153, 72, 4, 3)]), (LIME, [(40, 38, 12), (58, 36, 11), (83, 36, 12), (72, 47, 11), (96, 47, 12), (50, 48, 10), (111, 48, 9), (30, 57, 11), (48, 58, 11), (86, 60, 12), (106, 59, 12), (68, 57, 9), (32, 71, 11), (48, 70, 11), (64, 73, 11), (80, 71, 12), (96, 69, 10), (110, 70, 9), (128, 68, 11), (145, 66, 12), (146, 45, 11), (157, 47, 9), (38, 81, 8), (55, 81, 7), (72, 83, 9), (84, 83, 7), (132, 78, 9), (146, 77, 8)]), None, tuple(move(q, -2, 0) for q in HERB)),
    10: ([], [], (WHITE * .8, [(41, 46, 5, 5), (47, 64, 5, 5), (85, 34, 5, 5), (78, 23, 3, 3), (84, 67, 4, 4), (93, 72, 6, 6.5), (130, 57, 6, 3.5), (153, 61, 6, 4), (144, 57, 3, 2), (122, 72, 3.5, 2.2)]), (LIME, []), (40, 52), None), 11: ([(50, 42, 8, 5), (36, 50, 8, 5), (46, 53, 7, 6), (54, 66, 9, 7), (68, 44, 7, 4), (60, 53, 6, 5), (33, 62, 7, 6), (70, 57, 6, 5), (77, 64, 6, 4), (43, 65, 6, 6), (66, 70, 7, 7)], [(24, 75, 8, 5), (38, 76, 9, 4.5), (60, 77, 7, 4), (20, 66, 6, 5), (50, 76, 6, 5)], (WHITE * .9, [(111, 32, 9, 8.5), (79, 73, 6, 6), (130, 66, 4, 3), (103, 73, 3, 2)]), (LIME * .8, [(107, 62, 11), (122, 60, 11), (110, 70, 8), (122, 70, 8)]), None, None)}
CORNER[3] = CORNER[0]


def fern(x, y, r, col, ox, oy, h):                              # a crown of narrow leaves that bend down on all sides
    n = 30; a = np.arange(n) * 2.39996 + R.normal(0, .14, n); e = np.linspace(.45, 2.6, n); F = oy + min(h - 1., y + r * .5); c = at(ox + x, F, F, 0); b = np.arange(14) * 2.39996 + 1; leaves(np.repeat(c[None], 14, 0) + (0, 0, .5), np.stack([np.cos(b), np.sin(b) * 1.1, 0 * b + .35], -1), r * 1.4, 2.4, np.asarray(col) * .30, .25, n=7, tip=1.3); leaves(np.repeat(c[None], n, 0) + R.normal(0, .5, (n, 3)) * (1, 1, 0) + (0, 0, r * .25), np.stack([np.cos(a), np.sin(a) * 1.1, e], -1), r * R.uniform(1.15, 1.45, n), R.uniform(2.3, 3.0, n) * r / 11, np.asarray(col) * R.uniform(.55, 1.35, (n, 1)) * (1 + R.normal(0, .05, (n, 3))), R.uniform(.35, .7, n), n=11, tip=1.5, rib=1.5, fold=.35, fall=.35)


def classes(p):
    al = p[..., 3] > 130; r_, g_, b_ = p[..., 0], p[..., 1], p[..., 2]; hi, lo = p[..., :3].max(-1), p[..., :3].min(-1); return al, r_, g_, b_, hi, lo


def weeds():                                                    # wild corners, built from the table above
    MAT['twig'] = material('twig', .9, .2, .2, .4, dirt=.6)
    for k, (p, (ox, oy)) in enumerate(zip(PIX, SPOT)):
        pile, foot, (sc, st), (fc, fe), root, herb = CORNER[k]; al, r_, g_, b_, hi, lo = classes(p); h, w = al.shape; yy, xx = np.mgrid[0:h, 0:w] + .5; free = al.copy()
        for x, y, rx, ry in pile + foot + st: free &= ((xx - x) / (rx + 1)) ** 2 + ((yy - y) / (ry + 1)) ** 2 > 1
        for x, y, r in fe: free &= ((xx - x) / r) ** 2 + ((yy - y) / (r * .75)) ** 2 > 1
        if root: free &= xx > root[0] + 8
        if herb: free &= ~((xx > 104) & (yy < 48))
        grasses(p, ox, oy, free & (blur(free * 1., 2.) > .45), 21, 26, .95)
        if pile: q = np.array(pile + foot, float); [chunk(q[:, 0].mean() + e * np.ptp(q[:, 0]) * .22, q[:, 1].mean() + 3 - e * 5, np.ptp(q[:, 0]) * .27, np.ptp(q[:, 1]) * .40, GREY * .07, ox, oy, 12, .6, deep=.3, d=-70) for e in (-1, 0, 1)]
        for x, y, rx, ry in pile: chunk(x, y, rx * .90, ry * .96, np.array((.50, .50, .485)) * R.uniform(.35, 1.2), ox, oy, 8, 1.3, d=3)
        for x, y, rx, ry in foot: chunk(x, y, rx, ry, GREY * R.uniform(.7, 1.), ox, oy, 10, 1.1, d=6, moss=.5)
        if k == 10: x, y = 59, 61; chunk(x, y, 13, 12, BROWN * .38, ox, oy, 0, .5)
        for x, y, rx, ry in st: chunk(x, y, rx, ry, sc * R.uniform(.8, 1.1), ox, oy, 0 if k == 4 else 12, .25 if k == 4 else .9, d=2, moss=.25 if k == 2 else 0.)
        for x, y, r in fe: fern(x, y, r, fc, ox, oy, h)
        if root:                                                # a dead branch with many twigs
            x, y = root; BARK = np.array((.060, .046, .030)); b = at(ox + x + 13, oy + y + 3, oy + y + 7)
            def grow_(p0, d, l, r, deep):
                n = 12; P = [p0]; 
                for i in range(n): d = unit(d + R.normal(0, .13, 3) * (1, .6, 1) + (0, 0, -.02)); P.append(P[-1] + d * l / n)
                g_tube(g, 'twig', np.array(P), np.linspace(r, r * .45, n + 1), BARK * R.uniform(.7, 1.3), 7)
                if deep: [grow_(P[int(i)], unit(d + R.normal(0, .55, 3) * (1, .5, 1)), l * R.uniform(.45, .7), r * .55, deep - 1) for i in R.uniform(3, n, 4)]
            for d, l, r in (((-1, -.1, .10), 34, 2.1), ((-1, 0, .42), 38, 1.4), ((-.8, -1.4, .02), 34, 1.3), ((-.8, .3, .7), 26, 1.0), ((-1, .3, .2), 36, 1.1)): grow_(b + (-6 * (r < 2), 0, 1.5), np.array(d, float), l, r, 2)
        if herb:
            T, L = herb; F = oy + 58.; b = at(ox + 122, F, F)
            for x, y in T: c = at(ox + x, oy + y, F, 6); stem(b + R.normal(0, 3, 3) * (1, 1, 0), c, .45, (.050, .080, .028), 3, 14); flower(c, (R.normal(0, .3), -.7, .5), 3.3, (.34, .11, .46), 'cup')
            for x, y, r in L: c = at(ox + x, oy + y, F, R.uniform(3, 11)); s = -1 if x < 122 else 1; D = unit(np.array((s * R.uniform(.4, 1.), -.4, R.uniform(-.2, .5)))); leaves([c - D * r * .9], [D], r * 1.9, r * 1.15, np.array((.085, .165, .060)) * R.uniform(.7, 1.35), .3, (0, -.75, .7), True, .18, 12, 'leaf', 1.2, 1.35, .05); stem(b, c - D * r * .9, .38, (.045, .075, .026), 3)


def mats():                                                     # low plants that cover the ground
    for k, (p, (ox, oy)) in enumerate(zip(PIX, SPOT)):
        al, r_, g_, b_, hi, lo = classes(p); grey = al & (hi > 85) & (hi - lo < 40) & (g_ < r_ + 6); grey = grey & (blur(grey * 1., 2.5) > .55); m = al & ~grey; C = [c * 1.3 for c in palette(p, m)]; n = int(m.sum() * .55); x, y = spots(m, n); a = R.uniform(0, TAU, n); up = R.uniform(.35, 1.6, n); l = R.uniform(3.6, 6.2, n); D = unit(np.stack([np.cos(a), np.sin(a), up], -1)); leaves(at(ox + x, oy + np.minimum(y + 2, p.shape[0] - 1), oy + np.minimum(y + 2, p.shape[0] - 1), R.uniform(0, 5, n)), D, l, R.uniform(2.2, 3.4, n), np.array(C)[np.clip((R.random(n) * len(C)).astype(int), 0, len(C) - 1)] * R.uniform(.5, 1.6, (n, 1)) * np.where(R.random((n, 1)) < .13, np.array([[1.9, 1.15, 1.1]]), 1.), R.uniform(.2, .8, n), oval=True, tip=1.4)
        if k == 3: chunk(17, 11, 13.5, 11.5, BROWN * 1.15, ox, oy, 14, .7, d=1, moss=.35)


def broad():                                                    # a low plant with long leaves and small white flowers
    for p, (ox, oy) in zip(PIX, SPOT):
        al, r_, g_, b_, hi, lo = classes(p); white = al & (lo > 120); green = al & (g_ > r_ + 8) & (g_ > 55); C = palette(p, green); ys, xs = np.nonzero(green); foot = np.percentile(ys, 88); cx = np.median(xs); n = 12; a = np.linspace(0, TAU, n, endpoint=False) + R.normal(0, .15, n); w = (np.percentile(xs, 98) - np.percentile(xs, 2)) / 2; c = at(ox + cx, oy + foot, oy + foot)
        leaves(np.repeat(c[None], n, 0) + R.normal(0, .8, (n, 3)) * (1, 1, 0), np.stack([np.cos(a), np.sin(a), R.uniform(.45, 1.5, n)], -1), w * R.uniform(.85, 1.15, n), R.uniform(4.6, 6.4, n), np.array(C)[R.integers(1, 5, n)] * R.uniform(1., 1.5, (n, 1)), R.uniform(.25, .7, n), oval=True, n=11, tip=1.35, rib=1.5); n = 6; a = R.normal(0, .5, n); leaves(np.repeat(c[None], n, 0), np.stack([np.sin(a), 0 * a, np.cos(a)], -1), foot * .8, .7, (.030, .034, .018), .25, n=8)
        for x, y in peaks(white, .9, 4.5, .2): q = at(ox + x, oy + y, oy + foot, 3); flower(q, (R.normal(0, .4), -.6, .7), 2.7, (.80, .80, .72), 'cup'); stem(c, q, .35, (.05, .08, .03), 2)


def turf():
    for p, (ox, oy) in zip(PIX, SPOT):
        al = p[..., 3] > 90; m = blur(al * 1., 1.6) > .42; grasses(p, ox, oy, m, 19, 24, .85, .45, 1.7, 11)


def garden():                                                   # small garden flowers in blue white, violet and yellow
    for p, (ox, oy) in zip(PIX, SPOT):
        al, r_, g_, b_, hi, lo = classes(p); violet = al & (b_ > g_ + 35); yellow = al & (r_ > 125) & (g_ > 118) & (b_ < g_ - 55) & (r_ > g_ - 22); pale = al & (b_ > 125) & (g_ > 130) & (b_ > r_ - 5) & ~violet; pink = al & (r_ > 140) & (r_ > g_ + 35); green = al & (g_ > r_ + 12) & (g_ > b_ + 15)
        bush(p, ox, oy, [(pale, 3.4, 4.6, (.50, .64, .70), 'cup'), (violet, 3.8, 4.8, (.20, .055, .50), 'cup'), (yellow, 2.4, 3.6, (.66, .56, .06), 'cup'), (pink, 2., 4, (.62, .22, .32), 'cup')], (6.4, 3.4, .22), green, 4)


def shrub(n):
    for p, (ox, oy) in zip(PIX, SPOT):
        al, r_, g_, b_, hi, lo = classes(p); green = al & (g_ > r_ + 6) & (g_ < 150) & (lo < 95)
        if n == 1: m = al & (r_ > 105) & (r_ > g_ + 38); bush(p, ox, oy, [(m, 2.05, 2.8, (.72, .085, .022), 'cup')], (7.0, 1.9, .26), green, 7)
        else: m = al & (lo > 105); bush(p, ox, oy, [(m, 1.95, 4.0, (.68, .74, .68), 'cup')], (4.6, 1.9, 1.3), green, 5)


def clump(kind):
    """Flowers on their own stems above a tuft of leaves."""
    for p, (ox, oy) in zip(PIX, SPOT):
        al, r_, g_, b_, hi, lo = classes(p); h, w = al.shape; green = al & (g_ > r_ + 5) & (g_ > b_ + 5) & (hi < 140); C = palette(p, green) if green.sum() > 10 else [np.array((.02, .06, .015))] * 5
        m = {'daisy': al & (r_ > 140) & (g_ > 95) & (b_ < 95), 'umbel': al & (b_ > g_ + 18) & (b_ > 70), 'spider': al & (lo > 88)}[kind]; r, near = {'daisy': (5.6, 7.6), 'umbel': (4.4, 7.), 'spider': (6.4, 9.)}[kind]; T = peaks(m, r * .40, near, .16)
        if kind == 'spider':                                    # broad leaves: each spot of green is one leaf
            for x, y in peaks(green, 1.7, 7.5, .30):
                q = green & (np.hypot(np.arange(w)[None] + .5 - x, (np.arange(h)[:, None] + .5 - y) * 1.3) < 9); I = np.argwhere(q) - (y, x); e, V = np.linalg.eigh(I.T @ I / len(I) + np.eye(2) * .1); d = V[:, 1][::-1]; d = d * np.sign(d[0] * (x - w / 2) + 1e-6); l = 14.5; F = oy + min(h - 1., y + 6); D = np.array((d[0], -.35, -d[1] / .8660254 + .1)); c = at(ox + x, oy + y, F, 2); leaves([c - unit(D) * l * .5], [D], l, 4.6, C[3] * R.uniform(1.0, 1.6), .22, (0, -.6, 1), True, .22, 12, 'leaf', 1.3, 1.5)
            base = [(w * .5, h - 5.)]
        else:
            lowest = green & (np.arange(h)[:, None] > np.percentile(np.nonzero(green)[0], 45)) if green.sum() > 10 else green; base = peaks(lowest, 2., 8 if kind == 'umbel' else 11, .2) or [(w * .5, h - 4.)]
            for x, y in base:
                fy = min(h - 1., y + 5); n = 9 if kind == 'umbel' else 12; a = np.linspace(-1.25, 1.25, n) + R.normal(0, .12, n); d = R.normal(0, .5, n); c = at(ox + x, oy + fy, oy + fy)
                if kind == 'umbel': leaves(np.repeat(c[None], n, 0) + R.normal(0, .7, (n, 3)) * (1, 1, 0), np.stack([np.sin(a), -d, np.cos(a) * 1.1], -1), R.uniform(10, 15, n), R.uniform(1.6, 2.3, n), np.array(C)[R.integers(1, 5, n)] * R.uniform(1., 1.6, (n, 1)), R.uniform(.3, .7, n), (0, -1, .3), n=9, tip=1.5)
                else: leaves(np.repeat(c[None], n, 0) + R.normal(0, 1., (n, 3)) * (1, 1, 0), np.stack([np.sin(a), -d, np.cos(a) * 1.0], -1), R.uniform(9, 16, n), R.uniform(2.2, 3.4, n), np.array(C)[R.integers(1, 5, n)] * R.uniform(1., 1.5, (n, 1)), R.uniform(.2, .6, n), (0, -1, .3), True, n=9, tip=1.4, rib=1.35)
        for x, y in T:
            bx, by = min(base, key=lambda q: abs(q[0] - x) + .3 * abs(q[1] - y - 28)); F = oy + max(min(h - 1., by + 5), y + 4); c = at(ox + x, oy + y, F, 3); foot = at(ox + bx + R.normal(0, 1.5), F, F); stem(foot, c, .45 if kind != 'spider' else .38, (.050, .068, .026) if kind != 'daisy' else (.060, .075, .022), 2.4, 12)
            N = {'daisy': (R.normal((x - bx) * .03, .2), R.uniform(-.35, .1), 1.), 'umbel': (0, 0, 1.), 'spider': (0, -.3, .8)}[kind]; flower(c, N, r * R.uniform(.9, 1.1), {'daisy': (.80, .43, .012), 'umbel': (.30, .22, .74), 'spider': (.82, .82, .78)}[kind], kind, (.50, .26, .01))


def hedge():                                                    # the big bush with white flowers; its three frames are one picture
    w = sum(f[0] for f in FR); h = max(f[1] for f in FR); p = np.zeros((h, w, 4)); x = 0
    for q in PIX: p[:q.shape[0], x:x + q.shape[1]] = q; x += q.shape[1]
    ox, oy = SPOT[0]; al, r_, g_, b_, hi, lo = classes(p); al = p[..., 3] > 215; white = al & (lo > 165); white &= blur(white * 1., 1.5) > .3; m = al & (hi > 14); green = blur((al & (g_ > r_ + 6) & (g_ > 26)) * 1., 1.8) > .40; foot = 127.; C = [c * 1.15 for c in palette(p, al & (g_ > r_ + 8) & (g_ > 30))]; root = (95., 127.)
    cx, cy, rx, ry = 95., 66., 94., 72.; deep = lambda x, y: np.sqrt(np.clip(1.05 - ((x - cx) / rx) ** 2 - ((y - cy) / ry) ** 2, .03, 1)) * 34
    n = int(green.sum() * .42); x, y = spots(green, n); f = R.uniform(-.6, 1, n); F = np.maximum(foot, y + 2); P = at(ox + x, oy + y, oy + F, np.maximum(deep(x, y) * f, -2 * (F - y) + 1)); out = np.stack([(x - cx) / rx, -f * .7, (cy - y) / ry], -1); D = unit(out + rnd(n, .15) * .75); L = 9. * R.uniform(.65, 1.2, n); leaves(P - D * L[:, None] * .5, D, L, 2.9 * R.uniform(.75, 1.15, n), np.array(C)[np.clip(((R.random(n) * .65 + .35 * np.clip(f, 0, 1)) * 5).astype(int), 0, 4)] * R.uniform(.8, 1.25, (n, 1)), R.uniform(0, .5, n), unit(np.stack([0 * x, 0 * x - .5, 0 * x + 1], -1) + R.normal(0, .3, (n, 3))), True, n=8, tip=1.35, rib=1.3)
    for x, y in peaks(white, 2.4, 9, .30): flower(at(ox + x, oy + y, oy + max(foot, y + 4), float(deep(x, y)) * .9 + 6), (R.normal(0, .3), -.75, .75), 7.0, (.90, .90, .86), 'ball')
    BARK = np.array((.070, .045, .036)); B = [((95, 127), (70, 103), (38, 72), 2.0), ((95, 127), (52, 88), (14, 66), 1.7), ((96, 128), (92, 90), (80, 40), 2.0), ((98, 128), (112, 96), (120, 44), 1.9), ((102, 131), (128, 112), (158, 90), 1.9), ((104, 131), (134, 120), (166, 122), 1.6), ((96, 127), (60, 112), (30, 88), 1.2), ((100, 128), (140, 90), (172, 58), 1.6)]
    for a, b, c, r in B:
        t = np.linspace(0, 1, 26)[:, None]; Q = [at(ox + q[0], oy + q[1], oy + foot + 3, d) for q, d in ((a, 0), (b, 8), (c, 6))]; S = (1 - t) ** 2 * Q[0] + 2 * t * (1 - t) * Q[1] + t ** 2 * Q[2] + (np.stack([lumps(np.concatenate([t * 9, 0 * t + i, 0 * t + r * 7], 1), 1, 3) for i in range(3)], -1) - .5) * 5 * t; g_tube(g, 'twig', S, np.linspace(r, .5, 26), BARK, 8)
        for i in (9, 14, 18, 22): stem(S[i], S[i] + unit(R.normal(0, 1, 3) + (0, -.3, .5)) * R.uniform(12, 24), .55, BARK, 1.5, mat='twig')


DO = {'he-hua': lotus, 'lu-wei-2': reeds, 'shu-ye': fallen, 'da-ye-cong': broad, 'cao': weeds, 'cao-cong': mats, 'chui-zhi-hua-cong': garden, 'grass-1025-03': turf, 'flower-1028-01': lambda: shrub(1), 'flower-1028-04': lambda: shrub(4), 'flower-1028-02': lambda: clump('daisy'), 'flower-1028-06': lambda: clump('umbel'), 'flower-1028-12': lambda: clump('spider'), 'wu-du-zhi-wu-2': hedge}
SHADE = {'he-hua': (.52, (.22, -.55)), 'lu-wei-2': (.50, (.42, .62)), 'shu-ye': (.34, (.5, .2)), 'wu-du-zhi-wu-2': (.55, (-.12, .42)), 'flower-1028-01': (.12, (.4, .3)), 'flower-1028-04': (.10, (.4, .3)), 'flower-1028-02': (.12, (.4, .3)), 'flower-1028-06': (.10, (.4, .3)), 'flower-1028-12': (.10, (.4, .3)), 'grass-1025-03': (.30, (.4, .3))}.get(KIND, (.45, (.42, .32)))
DO[KIND](); g.out(); setup(W, H, SAMPLES); OUT[0].mkdir(parents=True, exist_ok=True); im = shot(KIND + '-' + RID, W, H, sharp=.8, grain=.015); im = tones(im); im[..., 3] = 255 * (im[..., 3] / 255) ** .85
SC.cycles.samples = max(min(2, SAMPLES), SAMPLES // 2)                       # the shadow is soft, half of the samples are enough
full = ground_shadow(KIND + '-' + RID, W, H, im, SHADE[0], LIFT, SHADE[1], fade=(1, 1)); OUT[0] = OUT[0].parent
DONE = []
for k, (f, (ox, oy)) in enumerate(zip(FR, SPOT)):
    w, h, fx, fy = f[:4]; p, a0 = cut(full, ox, oy, w, h), cut(im, ox, oy, w, h)[..., 3:]; X, Y = np.arange(w)[None, :, None], np.arange(h)[:, None, None]
    e = np.clip(Y / 5, 0, 1) * np.clip((h - 1 - Y) / 5, 0, 1); e = e * (1 if JOIN and k > 0 else np.clip(X / (18 if JOIN else 6), 0, 1)) * (1 if JOIN and k < 2 else np.clip((w - 1 - X) / 8, 0, 1)); a = a0 + (p[..., 3:] - a0) * e; p = np.concatenate([p[..., :3] * p[..., 3:] / np.maximum(a, 1e-6), a], -1)
    DONE.append(p)
total = lambda L: np.concatenate([p.reshape(-1, 4) for p in L]); mean = lambda p: (p[:, :3] * p[:, 3:]).sum(0) / p[:, 3].sum(); o, n = total(PIX), total(DONE)      # as thin on the ground and as dark as the original
thin = 1. if KIND in ('he-hua', 'cao', 'cao-cong', 'wu-du-zhi-wu-2') else float(np.clip(o[:, 3].mean() / n[:, 3].mean(), .76, 1)); gain = np.clip(mean(o) / mean(n), .82, 1.18); print('MATCH', RID, 'alpha', round(thin, 2), 'colour', gain.round(2))
for k, (f, p) in enumerate(zip(FR, DONE)): w, h, fx, fy = f[:4]; out = np.zeros((h + fy, w + fx, 4)); v = greenness(p[..., :3])[..., None] if KIND.startswith('flower') else 1; out[fy:, fx:] = np.clip(np.concatenate([p[..., :3] * (1 + (gain - 1) * v), p[..., 3:] * thin], -1), 0, 255); save(RID, k, out, *SRC['size'])
