"""For small things on the map: all frames of a resource stand in one picture, and old wood, straw, cane, cord and stone parts.
Works on top of lib/build3d.py and sculpt.py. Points are given on the picture: (x, y, z) is the pixel (x, y), z above the ground."""
import runpy, sys, zlib
from pathlib import Path
from build3d import *
from sculpt import *

ART = Path(__file__).resolve().parents[2]; LIFT = 60            # the built-in materials put mud on what lies at height 0
linear = lambda c: (np.asarray(c, float) / 255) ** 2.2
unit = lambda v: np.asarray(v, float) / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-9)
MAT.update(timber=material('timber', .85, .22, .30, .7, dirt=.65), cane=material('cane', .8, .25, .3, .5, dirt=.55), straw=material('straw', .9, .2, .25, .3, dirt=.75), cord=material('cord', 1, .3, .4, .5, dirt=.5), rock=material('rock', .95, .22, .30, .5, dirt=.75), glaze=material('glaze', .22, .14, .12, .08, dirt=.55), clay=material('clay', .75, .2, .25, .3, dirt=.6),
           iron=material('iron', .38, .2, .25, .3, dirt=.5, metal=.75), cloth=material('cloth', .95, .16, .14, .35, dirt=.5), leaf=material('leaf', .65, .2, .15, .1, dirt=.6), paper=material('paper', .6, .10, .08, .1, dirt=.35))
WOOD, GREY, TAN, CORD, STRAW, ROCK = (np.array(c) for c in ((.095, .060, .040), (.150, .128, .108), (.330, .235, .135), (.36, .31, .21), (.250, .170, .080), (.17, .175, .17)))


def at(x, y, z=0.): x, y, z = np.broadcast_arrays(np.asarray(x, float), y, z); return np.stack([x, -2 * (y + .8660254 * (z + LIFT)), z + LIFT], -1)
def up(x, y, z=0.): return at(x, np.asarray(y, float) - .8660254 * np.asarray(z, float), z)             # z above the ground point (x, y)


class Sheet:
    """groups: frames that are parts of one picture, side by side."""
    def __init__(s, seed=0):
        argv = sys.argv[sys.argv.index('--') + 1:]; s.out, s.rid, s.samples = Path(argv[0]).resolve(), argv[1], int(argv[2]) if len(argv) > 2 else 48
        sys.argv = ['art', 'list']; A = runpy.run_path(str(ART / 'art'), run_name='lib'); s.src = A['load'](A['original'](A['res'](s.rid))); s.fr = [s.src['frame'](k) for k in range(s.src['n'])]; s.R = np.random.default_rng(zlib.crc32(s.rid.encode()) + seed); s.g = Batch(); s.done = {}

    def lay(s, groups=None, cols=4, gap=56, left=20, top=24):
        s.groups = groups or [[k] for k in range(len(s.fr))]; wide = [sum(s.fr[k][0] for k in q) for q in s.groups]; cw, ch = max(wide) + gap, max(f[1] for f in s.fr) + 44; cols = min(cols, len(wide))
        s.W, s.H = cw * cols, ch * -(-len(wide) // cols); s.spot = [((i % cols) * cw + left, (i // cols) * ch + top) for i in range(len(wide))]; s.pix = []
        for q in s.groups:
            p = np.zeros((max(s.fr[k][1] for k in q), sum(s.fr[k][0] for k in q), 4)); x = 0
            for k in q: w, h = s.fr[k][:2]; p[:h, x:x + w] = np.array([c if c else (0, 0, 0, 0) for c in s.fr[k][4]], float).reshape(h, w, 4); x += w
            s.pix.append(p)
        return s

    def each(s): return zip(range(len(s.groups)), s.pix, s.spot)

    def finish(s, strong=.45, to=(.42, .32), soft=14, sharp=.8, hard=(.75, 1.4), gain=None, change=None):
        """Renders, gives the picture the mean colour of the original, adds the shadow, and cuts it into the frames. gain: colour of the picture, when the original is no guide."""
        s.g.out(); setup(s.W, s.H, s.samples); OUT[0] = s.out / 'raw'; OUT[0].mkdir(parents=True, exist_ok=True); im = shot(s.rid, s.W, s.H, sharp=sharp, grain=.015); im = tone(im, [s.fr[k] for q in s.groups for k in q], s.rid, *hard) if gain is None else np.concatenate([np.clip(im[..., :3] * gain, 0, 255), im[..., 3:]], -1)
        SC.cycles.samples = max(min(2, s.samples), s.samples // 2); full = ground_shadow(s.rid, s.W, s.H, im, strong, LIFT, to, soft, (1, 1)) if strong else im; OUT[0] = s.out; cx, cy = s.src['ref']
        for q, (ox, oy) in zip(s.groups, s.spot):
            for k in q:
                w, h, fx, fy = s.fr[k][:4]; fx, fy = fx + cx, fy + cy; p, a0 = cut(full, ox, oy, w, h), cut(im, ox, oy, w, h)[..., 3:]; X, Y = np.arange(w)[None, :, None], np.arange(h)[:, None, None]
                e = np.clip(Y / 5, 0, 1) * np.clip((h - 1 - Y) / 5, 0, 1) * (np.clip(X / 6, 0, 1) if k == q[0] else 1) * (np.clip((w - 1 - X) / 9, 0, 1) if k == q[-1] else 1); a = a0 + (p[..., 3:] - a0) * e; p = np.concatenate([p[..., :3] * p[..., 3:] / np.maximum(a, 1e-6), a], -1); p = change(k, p) if change else p
                out = np.zeros((h + fy, w + fx, 4)); out[fy:, fx:] = np.clip(p, 0, 255); s.done[k] = out; save(s.rid, k, out, *s.src['size']); ox += w


# ---- parts
def bar(g, p, q, r, col, mat='timber', bend=.4, pw=1., grain=1., taper=1., cut=None, ref=(0, 0, 1.), nu=18, step=2.2):
    """A pole or a beam between two points of the world. r: half thickness, one number or two (across, high). pw: 1 is round, .2 is square."""
    p, q = np.asarray(p, float), np.asarray(q, float); L = np.linalg.norm(q - p); T = (q - p) / (L + 1e-9); ref = np.array(ref, float) if abs(T @ np.array(ref, float)) < .93 else np.array((.7, -.7, 0)); a = unit(np.cross(T, ref)); b = np.cross(a, T); r = np.broadcast_to(r, 2); n = max(5, int(L / step)); s = RNG.uniform(0, 900); t = np.linspace(0, 1, n)
    W = [lumps(np.stack([t * L / 22 + s, 0 * t + i, 0 * t], -1), 1, 3) - .5 for i in range(4)]; K = [(p + (q - p) * t[i] + (a * W[0][i] + b * W[1][i]) * 5 * bend * math.sin(math.pi * t[i]) ** .5, a * r[0] * (1 + (taper - 1) * t[i]) * (1 + .22 * bend * W[2][i]), b * r[1] * (1 + (taper - 1) * t[i]) * (1 + .22 * bend * W[3][i])) for i in range(n)]; m = r.mean()

    def relief(u, v, P):
        c = np.stack([np.cos(u * TAU) * m * 1.5, np.sin(u * TAU) * m * 1.5, v * L / 9 + s], -1); k = lumps(c, 1., 4); big = lumps(np.stack([np.cos(u * TAU), np.sin(u * TAU), v * L / 14 + s], -1), 1, 5); return grain * .30 * min(m, 3) * (k - .5), np.clip(.42 + .75 * k + .45 * (big - .2), .2, 1.9)
    skin(g, mat, K, col, relief, (nu, n), pw, cut)


def line(g, Q, r, col, mat='cord', m=6, n=None, sag=0.):         # a cord or a thin stick through points of the world
    Q = np.asarray(Q, float); n = n or max(6, 5 * len(Q)); P = curve(Q, np.linspace(0, 1, n)); P[:, 2] -= sag * 4 * np.linspace(0, 1, n) * np.linspace(1, 0, n); g_tube(g, mat, P, r, col, m)


def tie(g, p, T, r, col=CORD, n=3, thick=.75, mat='cord'):       # cord around a pole at p; T is the direction of the pole
    T = unit(np.asarray(T, float)); a = unit(np.cross(T, (.31, .52, .8))); b = np.cross(a, T); t = np.linspace(0, TAU, 17)
    for i in range(n): s = RNG.normal(0, .5); g_tube(g, mat, np.asarray(p) + (np.cos(t)[:, None] * a + np.sin(t)[:, None] * b) * r + T * ((i - (n - 1) / 2) * thick * 1.7 + s * np.sin(t))[:, None], thick, np.asarray(col) * RNG.uniform(.6, 1.2), 5)


def blades(g, P, D, length, width, C, fall=.0, up=(0, -.6, .8), mat='straw', n=5, tip=1.3):   # many thin flat stalks at once
    P, D = np.asarray(P, float).reshape(-1, 3), unit(np.asarray(D, float).reshape(-1, 3)); N = len(P); L, W, A = (np.broadcast_to(np.asarray(q, float), N)[:, None] for q in (length, width, fall)); C = np.broadcast_to(np.asarray(C, float), (N, 3)); t = np.linspace(0, 1, n)[None]; s = unit(np.cross(D, np.broadcast_to(np.asarray(up, float), (N, 3))) + 1e-6)
    X = P[:, None] + D[:, None] * (L * t)[..., None] - np.array((0, 0, 1.)) * (A * L * t ** 2)[..., None]; w = W * (1 - .55 * t ** 2) * .5; V = np.stack([X - s[:, None] * w[..., None], X + s[:, None] * w[..., None]], 2); K = C[:, None, None] * ((.7 + (tip - .7) * t)[:, :, None] * np.array([1, .85]))[..., None]; b = (np.arange(N)[:, None] * n * 2 + np.arange(n - 1)[None] * 2).reshape(-1); g.add(mat, V.reshape(-1, 3), np.stack([b, b + 1, b + 3, b + 2], -1).tolist(), np.clip(K, 0, .95).reshape(-1, 3), True, True)


def pot(g, p, prof, col, mat='glaze', relief=None, n=(48, 44), lean=(0, 0)):       # a turned vessel; prof has rows of (radius, height)
    p = np.asarray(p, float); Q = np.array(prof, float); k = np.linspace(0, 1, n[1]); r, h = curve(np.concatenate([Q, 0 * Q[:, :1]], 1), k).T[:2]; A = unit(np.array((*lean, 1.))); a = unit(np.cross((0, 1, 0), A)); b = np.cross(A, a); skin(g, mat, [(p + A * z, a * max(x, .05), b * max(x, .05)) for x, z in zip(r, h)], col, relief, n)


def stone(g, p, r, col, faces=11, rough=1., n=(60, 38), seed=None):    # a broken stone: a ball cut by many planes. r: three half sizes
    s = RNG.uniform(0, 500, 3); f, t = np.meshgrid(np.linspace(.03, math.pi - .03, n[1]), np.linspace(0, TAU, n[0], endpoint=False), indexing='ij'); D = np.stack([np.sin(f) * np.cos(t), np.sin(f) * np.sin(t), np.cos(f)], -1); G = unit(RNG.normal(0, 1, (faces, 3)) + (0, -.3, .3)); h = np.minimum(RNG.uniform(.62, .95, faces) / np.maximum(D @ G.T, .05), 1.25); r_ = -.05 * np.log(np.exp(-h / .05).sum(-1)); r = np.broadcast_to(np.asarray(r, float), 3)
    Q = D * r; T = r.min(); a, b, e = lumps(Q + s, T * .55 + 1.2, 3) - .5, lumps(Q + s, 2., 4) - .5, lumps(Q + s, .9, 5) - .5; r_ = r_ * (1 + rough * (.3 * a + .1 * b)); C = np.asarray(col) * np.clip(1 + 1.1 * a + .8 * b + .6 * e, .2, 2)[..., None]; m = n[0]; F = [(i * m + j, (i + 1) * m + j, (i + 1) * m + (j + 1) % m, i * m + (j + 1) % m) for i in range(n[1] - 1) for j in range(m)]; g.add('rock', (np.asarray(p) + Q * r_[..., None]).reshape(-1, 3), F, C.reshape(-1, 3), True, True)


def pebbles(P, size, n=None):     # small stones set in mortar on the points P: how far each point stands out, and its brightness
    Q = P.reshape(-1, 3); n = n or max(20, int(len(Q) * .06)); C = Q[RNG.choice(len(Q), min(n, len(Q)), replace=False)]; keep = []
    for c in C:
        if all(((c - k) ** 2).sum() > (size * .75) ** 2 for k in keep): keep.append(c)
    C = np.array(keep); B = RNG.uniform(.35, 1.75, len(C)); h, k = np.zeros(len(Q)), np.zeros(len(Q))
    for i in range(0, len(Q), 4000): d = np.linalg.norm(Q[i:i + 4000, None] - C[None], axis=-1); j = d.argmin(1); e = np.sort(d, 1)[:, :2]; gap = np.clip((e[:, 1] - e[:, 0]) / (size * .5), 0, 1); h[i:i + 4000] = np.sqrt(gap); k[i:i + 4000] = B[j] * (.12 + .88 * smooth(gap, .05, .5))
    return h.reshape(P.shape[:-1]), k.reshape(P.shape[:-1])


def weave(g, f, n, m, r, col, mat='cane', out=.55, var=(.55, 1.35), hole=0.):      # cane over and under: f(s, t, d) gives a point, d above the surface; s and t run from 0 to 1
    for a, b, way in ((n, m, 0), (m, n, 1)):
        for i in range(a):
            if RNG.random() < hole: continue
            s = (i + .5) / a; T = np.linspace(0, 1, b * 2 + 1); Q = [f(*((s, t) if way == 0 else (t, s)), out * math.sin((t * b + i + way) * math.pi)) for t in T]; g_tube(g, mat, np.array(Q), r, np.asarray(col) * RNG.uniform(*var), 5)


def tray(g, C, A, B, rim, col, net, n=20, up=None, sag=.0):    # a round woven tray: its middle and the ends of its two half axes, in the world
    C, A, B = (np.asarray(q, float) for q in (C, A, B)); a, b = A - C, B - C; N = unit(np.cross(a, b)); N *= np.sign(N @ np.array((0, -.866, .5))) or 1.; r_ = np.linalg.norm(a); f = lambda s, t, d=0.: C + a * s + b * t + N * (d - sag * r_ * (1 - s * s - t * t)); T = np.linspace(0, TAU, 49)
    for r, d, q, k in ((1, rim * .6, rim, 1.), (.93, 0, rim * .7, .6)): g_tube(g, 'cane', np.array([f(r * math.cos(t), r * math.sin(t), d) for t in T]), q, np.asarray(col) * k, 8)
    g.add('cane', np.array([f(r * math.cos(t), r * math.sin(t), -.5) for r in (0, .35, .7, .97) for t in T[:-1]]), [(i * 48 + j, i * 48 + (j + 1) % 48, (i + 1) * 48 + (j + 1) % 48, (i + 1) * 48 + j) for i in range(3) for j in range(48)], np.asarray(net) * .8, True, True)
    for way in (0, 1):
        for i in range(n):
            s = (i + .5) / n * 2 - 1; e = math.sqrt(1 - s * s) * .95; m = max(5, int(n * e) * 2 + 1); g_tube(g, 'cane', np.array([f(*((s, v) if way else (v, s)), .3 * (1 if (j + i + way) % 2 else -1)) for j, v in enumerate(np.linspace(-e, e, m))]), .45, np.asarray(net) * RNG.uniform(.6, 1.35), 5)
    return f


def plate(g, pts, spine, thick, col, mat='iron'):              # a blade: its outline and its ridge, in the world, seen from the front
    P = np.asarray(pts, float); a, b = (np.asarray(q, float) for q in spine); L = b - a; t = np.clip(((P - a) @ L) / (L @ L + 1e-9), 0, 1); Q = a + t[:, None] * L + np.array((0, -.5, .866)) * thick; n = len(P); g.add(mat, np.concatenate([P, Q]), [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], np.concatenate([np.tile(np.asarray(col) * 1.5, (n, 1)), np.tile(np.asarray(col) * .8, (n, 1))]), False, True)


def hull(g, c, r, col, mat='glaze', n=(26, 18), rough=.0):      # a ball with three half sizes
    f, t = np.meshgrid(np.linspace(.02, math.pi - .02, n[1]), np.linspace(0, TAU, n[0], endpoint=False), indexing='ij'); D = np.stack([np.sin(f) * np.cos(t), np.sin(f) * np.sin(t), np.cos(f)], -1); k = lumps(D * 3 + RNG.uniform(0, 99), 1, 3); m = n[0]; g.add(mat, (np.asarray(c, float) + D * np.broadcast_to(r, 3) * (1 + rough * (k - .5))[..., None]).reshape(-1, 3), [(i * m + j, (i + 1) * m + j, (i + 1) * m + (j + 1) % m, i * m + (j + 1) % m) for i in range(n[1] - 1) for j in range(m)], (np.asarray(col) * (.6 + .8 * k)[..., None]).reshape(-1, 3), True, True)
