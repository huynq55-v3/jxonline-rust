"""The old field-stone walls and the square stone huts of Chu Tiên Trấn, as own models. No pixel of the original art is used.
From the original files come only the outline of the top, the cut into pieces, and the mean colour and contrast.
  blender -b --factory-startup --python-exit-code 1 -P shi-qiang.py -- OUT_FOLDER RESOURCE_ID [samples]
It writes OUT_FOLDER/<resource id>/frame_*.png, the input of "art png"."""
import runpy, sys, zlib
from pathlib import Path
sys.dont_write_bytecode = True
ART = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ART / 'lib'))
from build3d import *

argv = sys.argv[sys.argv.index('--') + 1:]
OUT[0], RID, SAMPLES = Path(argv[0]).resolve(), argv[1], int(argv[2]) if len(argv) > 2 else 32
sys.argv = ['art', 'list']; A = runpy.run_path(str(ART / 'art'), run_name='lib'); SRC = A['load'](A['original'](A['res'](RID))); FR = [SRC['frame'](k) for k in range(SRC['n'])]
R = np.random.default_rng(zlib.crc32(RID.encode())); W, H = 210, 250
OLD = '024' in RID                                          # the older wall: flat stones in rows, with moss. The other one: grey rubble
MAT.update(rock=material('rock', .95, .45, .72, 2.2, moss=.42 if OLD else .10, dirt=.92, streak=.15), lump=material('lump', .95, .45, .78, 2.6, crack=.4, moss=.55 if OLD else .12, dirt=.85))
GREY = (.200, .200, .165) if OLD else (.215, .212, .200); TINTS = ((1, 1, 1), (1.08, 1.0, .86), (.88, .96, 1.06), (.66, .68, .68), (1.42, 1.38, 1.22)) if OLD else ((1, 1, 1), (1.10, 1.0, .88), (.90, .96, 1.06), (.66, .67, .70), (1.45, 1.42, 1.34))
colour = lambda k=1.: np.array(GREY) * TINTS[R.choice(5, p=(.36, .18, .18, .16, .12))] * R.uniform(.78, 1.2) * k


class Side:
    """A wall along b (45, we see +a) or along a (135, we see -b). u goes along the wall from the near corner, v into the wall, z up."""
    def __init__(s, x, y, along): ORG[:] = [x, y]; s.at = (lambda u, v, z: (-v, u, z)) if along == 'b' else (lambda u, v, z: (-u, v, z)); s.sg = 1 if along == 'b' else -1
    def front(s, q, z, d): return s.at(q, -d, z)           # d is the way out of the wall
    def end(s, q, z, d): return s.at(-d, q, z)


def stone(g, P, poly, d, col, mat='rock'):
    """One stone of a wall: its outline (n, 2) on the face P, rounded and uneven, d high."""
    Q = np.array(poly, float); c = Q.mean(0)
    for _ in range(2): N = np.roll(Q, -1, 0); Q = np.stack([Q * .78 + N * .22, Q * .22 + N * .78], 1).reshape(-1, 2)      # round the corners
    far = np.linalg.norm(Q - c, axis=1, keepdims=True); Q = Q + R.normal(0, .34, Q.shape); n = len(Q); tilt = R.uniform(-.14, .14, 2); V = []
    for shrink, h in ((.1, -3.), (.35, d * .45), (.95, d * .86), (2.1, d)):
        for q, r in zip(Q, far): x = c + (q - c) * max(0, 1 - shrink / r[0]); V.append(P(*x, h + (x - c) @ tilt * (h > 0) + R.normal(0, .14 if h < 0 else .42)))
    V.append(P(*c, d * 1.04)); g.add(mat, V, [(k * n + i, k * n + (i + 1) % n, k * n + n + (i + 1) % n, k * n + n + i) for k in range(3) for i in range(n)] + [(3 * n + i, 3 * n + (i + 1) % n, 4 * n) for i in range(n)], col)


def cells(q0, q1, z0, z1, sq, sz, wild):
    """A dry stone wall as cells around points in shifted rows. wild = 0 gives bricks, 1 gives rubble."""
    pts, z, k = [], z0 + sz * .5, 0
    while z < z1 + sz:
        q = q0 - R.uniform(0, sq)
        while q < q1 + sq: pts.append((q + R.uniform(-.3, .3) * sq * wild, z + R.uniform(-.42, .42) * sz * wild)); q += sq * R.uniform(.7, 1.35)
        z += sz * R.uniform(.85, 1.15)
    p = np.array(pts) / (sq, sz); box = np.array([(q0, z0), (q1, z0), (q1, z1), (q0, z1)]) / (sq, sz)
    for i, c in enumerate(p):
        poly = [np.array(x) for x in box]; near = np.argsort(((p - c) ** 2).sum(1))[1:16]
        for j in near:
            n = p[j] - c; m = (p[j] + c) / 2; o = []
            for a, b in zip(poly, poly[1:] + poly[:1]):
                da, db = (a - m) @ n, (b - m) @ n
                if da <= 0: o.append(a)
                if da * db < 0: o.append(a + (b - a) * da / (da - db))
            poly = o
            if len(poly) < 3: break
        if len(poly) < 3: continue
        Q = np.array(poly) * (sq, sz); x, y = Q.T; area = abs(x @ np.roll(y, -1) - y @ np.roll(x, -1)) / 2; ext = Q.max(0) - Q.min(0)
        if area > sq * sz * .10 and ext.min() > 2: yield Q


def masonry(g, P, q0, q1, z0, z1, small=False, k=1., d=(1.0, 3.8), big=False):
    if small: s = (10, 5.2, .35) if OLD else (15, 9, .75)
    else: s = ((25, 10.5, .6) if big else (15, 7, .75)) if OLD else (14, 11, 1.)
    for Q in cells(q0, q1, z0, z1, *s): stone(g, P, Q, R.uniform(*d), colour(k))


def lump(g, w, c, r, k=1., mat='lump'):
    """A field stone: a ball cut by planes. c is (u, v, z), r the half sizes."""
    f, t = np.meshgrid(np.linspace(.02, math.pi - .02, 13), np.linspace(0, TAU, 20, endpoint=False), indexing='ij'); p = np.stack([np.sin(f) * np.cos(t), np.sin(f) * np.sin(t), np.cos(f)], -1).reshape(-1, 3)
    n = np.concatenate([np.eye(3), -np.eye(3), R.normal(size=(9, 3))]); n[:6] += R.normal(0, .22, (6, 3)); n /= np.linalg.norm(n, axis=1, keepdims=True); h = np.r_[R.uniform(.84, 1.0, 6), R.uniform(.86, 1.25, 9)]
    q = p * np.min(h / np.maximum(p @ n.T, 1e-3), 1).clip(0, 1.6)[:, None] * (1 + R.normal(0, .026, (len(p), 1))); V = np.array([w.at(*(np.array(c) + x * r)) for x in q]); m = 20
    g.add(mat, V, [(i * m + j, i * m + (j + 1) % m, i * m + m + (j + 1) % m, i * m + m + j) for i in range(12) for j in range(m)], colour(k * (.80 if mat == 'lump' else 1)))


def top_of(w, L, T, frames):
    """The height of the original outline at the place u along the wall: only the outline, no pixel."""
    top = np.full(W + 60, np.nan)
    for k, dx, dy in frames:
        fw, fh, _, _, px = FR[k]; a = np.array([p[3] if p else 0 for p in px]).reshape(fh, fw) > 128
        for x in range(fw):
            if a[:, x].any(): top[x + dx] = a[:, x].argmax() + dy
    x = np.arange(len(top)); ok = ~np.isnan(top); f = lambda u: (ORG[1] - T / 2 - u / 2 - np.interp(ORG[0] + w.sg * (u - T), x[ok], top[ok])) / math.sqrt(.75); return lambda u: float(f(np.clip(u, 3, L + T - 6)))


def crown(g, w, L, T, body, high):
    """Flat stones that close the wall, and loose smaller ones on them, up to the old outline."""
    n = 1 if T < 18 else 2; e = T / n
    for r in range(n)[::-1]:
        u = -1.5 - R.uniform(0, 3)
        while u < L:
            l = min(R.uniform(12, 30), L + 1 - u); l = L + 1 - u if L + 1 - u - l < 8 else l; h = np.median([high(q) for q in np.linspace(u + 2, u + l - 2, 5)]) - body; up = min(max(h, 4), R.uniform(6, 11))
            lump(g, w, (u + l / 2, (r + .5) * e, body + up / 2 - 2.5), (l / 2 + 1, e / 2 + R.uniform(.6, 2), up / 2 + 2.5), R.uniform(.95, 1.2), 'rock'); u += l
    u = 0.
    while u < L - 4:
        l = R.uniform(8, 19); h = np.median([high(q) for q in np.linspace(u + 1, min(u + l, L) - 1, 5)]) - body - 6
        if h > 3:
            z = body + 6
            while h > 3: s = min(h, R.uniform(8, 13)); lump(g, w, (min(u + l / 2 + R.uniform(-2, 2), L - l / 2), T / 2 + R.uniform(-.16, .2) * T, z + s / 2 - .5), (l / 2 + R.uniform(.5, 2), min(T / 2, 10) * R.uniform(.7, 1.0), s / 2 + 1.3), R.uniform(.9, 1.2)); z += s; h -= s; l *= .85
        u += l + R.uniform(-1, 3)


def foot(g, w, q, z, out, size, k=.8):
    u = q[0]
    while u < q[1]: l = R.uniform(*size); l = min(l, q[1] - u + 4); lump(g, w, (u + l / 2, out + R.uniform(-1, 1), z + R.uniform(-1, 1.5)), (l / 2 + 1.5, R.uniform(6, 8), R.uniform(7, 10.5)), k); u += l


def quoins(g, w, z0, z1, T):
    z, k = z0, 0
    while z < z1 - 3: h = min(R.uniform(8, 15), z1 - z); a, b = ((R.uniform(9, 13), 5.5) if k % 2 else (6, T * R.uniform(.4, .55))); o = R.uniform(1.8, 3.2); lump(g, w, (a - o, b - o, z + h / 2), (a, b, h / 2 + .6), .95, 'rock'); z += h; k += 1


def tufts(g, w, L, z1, n, door=(0, 0)):
    for _ in range(n):
        u, z = R.uniform(4, L - 4), R.uniform(8, z1)
        if door[0] - 4 < u < door[1] + 4: continue
        for _ in range(R.integers(6, 11)): e = R.normal(0, 1.3); q = u + R.uniform(-1.5, 1.5); g.tube('wood', [w.at(q, -2, z), w.at(q + e * .4, -4.2, z + 3), w.at(q + e * 1.1, -4.8, z + R.uniform(4, 8))], (.5, .42, .12), np.array((.21, .215, .02)) * R.uniform(.6, 1.5), 4)


def tone(ims, group=None):
    """The mean colour of the original and a similar contrast, over the solid pixels."""
    o = np.concatenate([[p for p in FR[k][4] if p and p[3] > 200] for k in group or range(len(ims))]).astype(float)[:, :3]; n = np.concatenate([i[i[..., 3] > 200][:, :3] for i in ims]); gam = float(np.clip((o.std() / o.mean()) / (n.std() / n.mean()), .75, 1.35)); f = lambda x: 255 * (np.clip(x, 0, 255) / 255) ** gam; k = o.mean(0) / f(n).mean(0)
    print('TONE', RID, 'old', o.mean(0).round(), 'raw', n.mean(0).round(), 'gamma', round(gam, 2), 'gain', k.round(2)); return [np.concatenate([np.clip(f(i[..., :3]) * k, 0, 255), i[..., 3:]], -1) for i in ims]


def piece(im, k, dx=0, dy=0):                               # what the frame k shows of the whole picture, inside its old box
    w, h = FR[k][:2]; p = np.pad(im, ((4, 4), (0, 0), (0, 0)))[4 + dy:4 + dy + h, dx:dx + w]; o = np.zeros((SRC['size'][1], SRC['size'][0], 4)); o[:p.shape[0], :p.shape[1]] = p; return o


def draw(name, make): GROUPS.clear(); [bpy.data.objects.remove(o) for o in [o for o in SC.objects if o.type == 'MESH']]; g = Batch(); make(g); g.out(); return shot(f'{RID}-{name}', W, H, sharp=.95, grain=.05)


def wall():
    along = 'a' if RID.endswith('135') else 'b'; ims = []; T, body = 16, 92
    for k, (x, y, L) in enumerate(((18, 170, 123), (20, 166, 126))):
        w = Side(x if along == 'b' else FR[k][0] - x, y, along); high = top_of(w, L, T, [(k, 0, 0)])
        def make(g):
            g.box('dark', *(((-T + 1, .3), (.8, L - 2)) if along == 'b' else ((-L + 2, -.8), (-.3, T - 1))), (0, body), (.030, .030, .027))
            masonry(g, w.front, 0, L, 0, body); masonry(g, w.end, 0, T, 0, body); quoins(g, w, 6, body, T); crown(g, w, L, T, body, high)
            foot(g, w, (-3, L - 6), 5, -3.5, (15, 30)); lump(g, w, (-2, 9, 5), (7, 8, 9), .8); [lump(g, w, (L - 1, 5, z + R.uniform(-4, 4)), (R.uniform(2.5, 4.5), 7, R.uniform(5, 7)), 1, 'rock') for z in (16, 33, 50, 67, 84)]
            if OLD: tufts(g, w, L, body, 22)
        ims.append(piece(draw(k, make), k))
    return tone(ims)


def gate():
    left = RID.endswith('zuo'); along = 'b' if left else 'a'
    x, y, L, T, u0, u1, zl, body, cut0, dy = {(True, True): (27, 238, 170, 20, 65, 107, 100, 147, 30, 0), (True, False): (175, 227, 170, 20, 63, 103, 100, 147, 174, -1), (False, True): (33, 181, 95, 28, 25, 75, 110, 122, 33, 0), (False, False): (106, 182, 102, 28, 22, 69, 110, 122, 105, 0)}[OLD, left]
    w = Side(x, y, along); high = top_of(w, L, T, [(0, 0, 0), (1, cut0, dy)]); beam = 9 if OLD else 13; depth = 11 if OLD else 4

    def slab(g, q, v, z, c=(.026, .026, .025)): v = tuple(sorted(v)); g.box('dark', *(((-v[1], -v[0]), q) if along == 'b' else ((-q[1], -q[0]), v)), z, c)

    def make(g):
        for q in ((.8, u0 - .8), (u1 + .8, L - 1.5)): slab(g, q, (0, T - 1 if q[0] < 9 else depth), (0, body))
        slab(g, (u0 - 2, u1 + 2), (0, depth), (zl + 1, body))
        near, far = (10, 11) if OLD else (0, 0)
        if OLD:                                              # flat rough stones, and small ones around the door
            masonry(g, w.front, 0, u0 - near, 0, body, big=True, d=(1.5, 5)); masonry(g, w.front, u1 + far, L, 0, body, big=True, d=(1.5, 5)); masonry(g, w.front, u0 - near, u0, 0, zl, True); masonry(g, w.front, u1, u1 + far, 0, zl, True); masonry(g, w.front, u0 - near, u1 + far, zl + beam, body, True, .85, (.6, 1.8))
            c, z, r0, r1 = (u0 + u1) / 2 + 1, 104, 42, 61; n = 17
            for i in range(n):                               # the stones of the arch
                t = np.radians(-60 + 120 * (np.array((i + .04, i + .96)) / n)); r = r1 + R.uniform(-2, 3); stone(g, w.front, [(c + math.sin(t[0]) * r0, z + math.cos(t[0]) * r0), (c + math.sin(t[1]) * r0, z + math.cos(t[1]) * r0), (c + math.sin(t[1]) * r, z + math.cos(t[1]) * r), (c + math.sin(t[0]) * r, z + math.cos(t[0]) * r)], R.uniform(3, 4.6), colour(1.1))
        else: masonry(g, w.front, 0, u0, 0, body, True); masonry(g, w.front, u1, L, 0, body, True)
        b0, b1 = u0 - (9 if OLD else 4), u1 + (9 if OLD else 4); m = b0 + (b1 - b0) * R.uniform(.45, .6)       # the stone beam over the door
        for a, b in (((b0, b1),) if OLD else ((b0, m), (m, b1))): s = np.linspace(a, b, 9); stone(g, w.front, [(x, zl + R.uniform(-.4, .4)) for x in s] + [(x, zl + beam + R.uniform(-.8, .8)) for x in s[::-1]], 3.6, colour(1.0))
        masonry(g, w.end, 0, T, 0, body); quoins(g, w, 0, body, T); masonry(g, lambda q, z, d: w.at(u1 - d, q, z), 0, depth, 0, zl, True, .8, (.6, 1.4))
        crown(g, w, L, T, body, high); foot(g, w, (0, u0 - 6), 4, .5, (11, 19), .9); foot(g, w, (u1 + 3, L - 6), 4, .5, (11, 19), .9)
        for z in np.arange(12, body - 10, 21): lump(g, w, (L - 1, 6, z + R.uniform(-5, 5)), (3.5, 6, R.uniform(6, 9)), 1, 'rock')
        if OLD: tufts(g, w, L, body, 16, (u0, u1))
    im = draw('gate', make); ims = tone([piece(im, 0), piece(im, 1, cut0, dy)])
    # the shade that the hut puts on the ground: top and bottom of the area at each x
    X, lo, hi = {(True, True): ((6, 14, 24, 34, 44, 54, 64, 74, 84, 94, 104, 114, 134, 154, 168, 174), (150, 109, 86, 76, 68, 61, 53, 46, 38, 31, 23, 16, 9, 5, 5, 30), (156, 163, 170, 177, 185, 183, 173, 118, 103, 79, 85, 93, 109, 132, 125, 60)),
                 (True, False): ((6, 14, 24, 34, 54, 74, 84, 94, 104, 124, 134, 144, 151), (50, 23, 11, 5, 7, 10, 12, 17, 22, 32, 44, 57, 78), (62, 70, 76, 82, 88, 78, 81, 106, 111, 121, 121, 104, 84)),
                 (False, True): ((7, 14, 24, 34, 44, 54, 64, 74, 84, 94, 104, 114, 119), (146, 129, 109, 93, 77, 49, 37, 25, 14, 7, 9, 32, 60), (150, 155, 162, 167, 157, 142, 127, 125, 126, 128, 130, 126, 100)),
                 (False, False): ((7, 14, 24, 34, 44, 54, 64, 74, 84, 94, 104, 114, 124, 129), (60, 44, 25, 16, 9, 7, 8, 10, 15, 19, 26, 37, 50, 60), (66, 69, 74, 79, 80, 72, 58, 61, 110, 111, 97, 82, 68, 64))}[OLD, left]
    w2, h2 = FR[2][:2]; xx, yy = np.arange(w2), np.arange(h2)[:, None]; s = ((xx >= X[0]) & (xx <= X[-1]) & (yy >= np.interp(xx, X, lo)) & (yy <= np.interp(xx, X, hi))).astype(float); ker = np.exp(-np.arange(-5, 6) ** 2 / 9.); ker /= ker.sum()
    for ax in (0, 1): s = np.apply_along_axis(lambda v: np.convolve(v, ker, 'same'), ax, s)
    o = np.zeros((SRC['size'][1], SRC['size'][0], 4)); o[:h2, :w2, 3] = s * (128 if OLD else 138); return ims + [o]


def inside():
    """What one sees through a door of the grey hut: two sides of the wall behind, cut by the beam, and two sills on the ground."""
    ims = []; yy, xx = np.mgrid[0:H, 0:W] + .5
    for k in range(4):
        if k in (0, 2):
            w = Side(1, 94, 'b') if k == 0 else Side(35, 99, 'a'); L = 30 if k == 0 else 33
            def make(g): g.box('dark', *(((-9, -.3), (0, L - 2)) if k == 0 else ((2 - L, 0), (.3, 9))), (0, 115), (.03, .03, .03)); masonry(g, w.front, 0, L, 0, 118, True)
            im = draw(k, make); high = 1 + .46 * xx if k == 0 else 1 + .5 * np.abs(35 - xx); im[..., 3] *= np.clip(yy - high, 0, 1); im[..., :3] *= np.interp(yy - high, (0, 30, 80), (.45, .8, 1.25))[..., None]
        else:
            w = Side(58, 38, 'a') if k == 1 else Side(5, 37, 'b')
            def make(g):
                u = 0
                while u < 52: l = min(R.uniform(14, 24), 53 - u); l = 53 - u if 53 - u - l < 7 else l; v = (0, 5.5) if k == 1 else (-5.5, 0); g.box('rock', *(((-u - l + .3, -u - .3), v) if k == 1 else (v, (u + .3, u + l - .3))), (0, 7.5 + R.uniform(-.7, .7)), colour(), 0, .7); u += l
            if k == 1: ORG[:] = [54, 37]
            im = draw(k, make)
        ims += tone([piece(im, k)], [k])
    return ims


setup(W, H, SAMPLES); OUT[0].mkdir(parents=True, exist_ok=True)
for k, im in enumerate(wall() if 'qiang' in RID else inside() if RID == 'shi-men-025' else gate()): save(RID, k, im, *SRC['size'])
