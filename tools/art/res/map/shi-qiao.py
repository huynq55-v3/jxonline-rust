"""The stone bridge of Chu Tiên Trấn with its railing and end towers, worn and dark, as own models. No pixel of the original
art is used. From the original files come only the footprint, the cut into pieces, and the mean colour and contrast.
  blender -b --factory-startup --python-exit-code 1 -P shi-qiao.py -- OUT_FOLDER RESOURCE_ID [samples]
It writes OUT_FOLDER/<resource id>/frame_*.png, the input of "art png"."""
import runpy, sys
from pathlib import Path
sys.dont_write_bytecode = True
ART = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ART / 'lib'))
from build3d import *

argv = sys.argv[sys.argv.index('--') + 1:]
OUT[0], WHAT, SAMPLES = Path(argv[0]).resolve() / 'raw', argv[1], int(argv[2]) if len(argv) > 2 else 32
sys.argv = ['art', 'list']; A = runpy.run_path(str(ART / 'art'), run_name='lib')
MAT.update(flag=material('flag', .85, .20, .26, .7, moss=.10, crack=.45, dirt=.55), brick=material('brick', .9, .30, .36, .9, moss=.22, streak=.30, dirt=.7), curb=material('curb', .95, .22, .50, .9, moss=.22, crack=.3, dirt=.5),
           carved=material('carved', .85, .30, .38, .8, moss=.12, streak=.30, dirt=.95), rail=material('rail', .85, .22, .34, .6, streak=.25, dirt=.8))
FLAG, BRICK, RING, CURB, DARK = (.196, .202, .236), (.118, .118, .114), (.235, .185, .132), (.100, .094, .082), (.012, .013, .015)
BROWN, GREY, PALE = (.205, .150, .120), (.130, .138, .124), (.330, .345, .310)


def tone(ims, soft=.75, hard=1.35):
    """The mean colour of the original and a similar contrast, over the solid pixels. Black shadows stay black."""
    s = A['load'](A['original'](A['res'](WHAT))); n = len(ims); o = np.concatenate([[p for p in s['frame'](k)[4] if p and p[3] > 200] for k in range(n)]).astype(float)[:, :3]
    x = np.concatenate([i[(i[..., 3] > 200) & (i[..., :3].max(-1) > 2)][:, :3] for i in ims]); g = float(np.clip((o.std() / o.mean()) / (x.std() / x.mean()), soft, hard)); f = lambda v: 255 * (np.clip(v, 0, 255) / 255) ** g; k = o.mean(0) / f(x).mean(0)
    print('TONE', WHAT, 'old', o.mean(0).round(), 'raw', x.mean(0).round(), 'gamma', round(g, 2), 'gain', k.round(2)); return [np.concatenate([np.clip(f(i[..., :3]) * k, 0, 255), i[..., 3:]], -1) for i in ims]


def hexa(g, mat, P, col, j=.25, bent=.3, hue=.03):       # a stone from its 8 corners: four in front, four behind
    g.add(mat, np.array(P, float) + RNG.uniform(-bent, bent, (8, 3)), [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], np.array(col) * RNG.uniform(1 - j, 1 + j) * RNG.uniform(1 - hue, 1 + hue, 3))


def rows(lo, hi, size):
    x = lo
    while x < hi - .5:
        w = min(RNG.uniform(*size), hi - x); w = hi - x if hi - x - w < size[0] * .45 else w; yield x, x + w; x += w


def bridge():
    """The water is at z = 0 and the road at z = 204. The front of the bridge is a = 0, its foot starts at b = 0."""
    W, H, L, B, T = 570, 374, 433, 122, 204; ORG[:] = [122.5, 277 + T * math.sqrt(.75)]; g = Batch(); C, RI, RO, SPRING = (78.5, 215.5, 352.5), 45, 54, 107
    RISE = 1.07                                             # the arches are a little higher than half a circle

    def half(z, r):                                         # half the width of an arch at the height z
        return r if z <= SPRING else r * math.sqrt(max(0, 1 - ((z - SPRING) / (r * RISE)) ** 2))

    def path(c, r, n=60):                                    # one side of the arch, over the top, and down the other side
        t = np.linspace(math.pi, 0, n); return np.array([(c - r, 0)] + [(c + r * math.cos(x), SPRING + r * RISE * math.sin(x)) for x in t] + [(c + r, 0)])

    def along(P, s):                                         # the point at the length s, and the direction to the outside
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(P, axis=0).T))]; p = np.array([np.interp(s, d, P[:, k]) for k in (0, 1)]); q = np.array([np.interp(min(s + .5, d[-1]), d, P[:, k]) - np.interp(max(s - .5, 0), d, P[:, k]) for k in (0, 1)]); q /= np.hypot(*q) + 1e-9
        return p, np.array([-q[1], q[0]]), d[-1]

    # the road: long flags across the bridge, worn in the middle
    g.box('dark', (-B, 0), (-1, L), (T - 12, T - 2.9), (.050, .051, .056))
    for b0, b1 in rows(-1, L, (8, 11.5)):
        for a0, a1 in rows(-B + 7 - RNG.uniform(0, 12), -6, (14, 29)):
            a0 = max(a0, -B + 6.5)
            if a1 - a0 < 3: continue
            m = (a0 + a1) / 2 / B + .5; worn = (1.06 - .9 * m * m) * (1 + .13 * math.sin(a0 / 19 + b0 / 31) * math.sin(b0 / 23 - a0 / 41 + 1)); c = np.array(FLAG) * worn; up = T - 2.2 + RNG.uniform(-.35, .3); e = .35
            P = [(a0 + e, b0 + e), (a1 - e, b0 + e), (a1 - e, b1 - e), (a0 + e, b1 - e)]; q = RNG.uniform(-1.15, 1.15, (4, 2)); P = [(x + u, y + v + 1.7 * math.sin(x / 11 + 2.2 * math.sin(y / 37)) * min(1, (y + 1) / 12, (L - y) / 12)) for (x, y), (u, v) in zip(P, q)]; mid = np.mean(P, 0)
            top = [((x - mid[0]) * .90 + mid[0], (y - mid[1]) * .82 + mid[1], up + RNG.uniform(-.25, .25)) for x, y in P]
            hexa(g, 'flag', top + [(x, y, up - 1.5) for x, y in P], c, .15, .12, .012)
    for a0, a1, f in ((-B, -B + 7.5, 0), (-7.5, 1.8, 1)):   # the edge stones that carry the railing
        for b0, b1 in rows(-1, L, (48, 66)): g.box('curb', (a0, a1), (b0 + .3, b1 - .3), (T - (9 if f else 4), T + RNG.uniform(-.4, .3)), CURB, .12, .35)

    # the front wall: a dark back with three holes, and bricks before it
    low = lambda b: max([0] + [SPRING + RI * RISE * math.sqrt(1 - ((b - c) / RI) ** 2) for c in C if abs(b - c) < RI - .01])
    X = np.unique(np.r_[np.arange(0, L + .1, 1.5), [c + s * (RI + e) for c in C for s in (-1, 1) for e in (-.02, .02)]])
    for x0, x1 in zip(X, X[1:]): g.add('dark', [(-1, x0, low(x0)), (-1, x1, low(x1)), (-1, x1, T - 8), (-1, x0, T - 8)], [(0, 1, 2, 3)], (.028, .028, .028))
    z = 0
    while z < T - 9:
        dz = min(RNG.uniform(8.2, 11), T - 8.5 - z); zm = z + dz / 2; h = half(zm, RO - 3); free, x = [], 0
        for c in C:
            if h > 0 and zm < SPRING + (RO - 3) * RISE: free.append((x, c - h)); x = c + h
        for u0, u1 in free + [(x, L)]:
            if u1 - u0 < 2: continue
            for b0, b1 in rows(u0, u1, (13, 30)): g.box('brick', (-3, .3 + RNG.uniform(-.7, .8)), (b0 + .45, b1 - .45), (z + .4, z + dz - .4), np.array(BRICK) * RNG.choice((.7, .95, 1.1, 1.35)), .15, .4)
        z += dz

    for c in C:
        P, _, n = path(c, RI), 0, 0; n = along(P, 0)[2]; k = round(n / 13)
        for j in range(k):                                  # the ring of wedge stones
            q = [along(P, n * (j + e) / k) for e in (.02, .98)]; r = RO - RI + RNG.uniform(-.5, .8); f = 2.6 + RNG.uniform(-.4, .5)
            F = [(*q[0][0],), (*q[1][0],), (*(q[1][0] + q[1][1] * r),), (*(q[0][0] + q[0][1] * r),)]; hexa(g, 'curb', [(f, *p) for p in F] + [(-4, *p) for p in F], RING, .16, .2)
        S = np.linspace(0, n, 70); V = [(a, *(along(P, s)[0] + along(P, s)[1] * 1.6)) for s in S for a in (-1, -B)]; g.add('dark', V, [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(69)], DARK)
        for j, (s0, s1) in enumerate(rows(0, n, (9, 12))):   # the bricks of the vault
            for a0, a1 in rows(-B, -3, (17, 28)):
                p, q = along(P, s0 + .35), along(P, s1 - .35); d = RNG.uniform(-.3, .8); depth = .40 - .20 * min(1, -a1 / 60)
                In = [p[0] - p[1] * d, q[0] - q[1] * d]; Ou = [p[0] + p[1] * 2, q[0] + q[1] * 2]
                hexa(g, 'brick', [(a0 + .4, *In[0]), (a1 - .4, *In[0]), (a1 - .4, *In[1]), (a0 + .4, *In[1]), (a0 + .4, *Ou[0]), (a1 - .4, *Ou[0]), (a1 - .4, *Ou[1]), (a0 + .4, *Ou[1])], np.array(BRICK) * depth, .3, .2)

    for c in (10, 147, 284, 421):                            # the piers: two steps in the water, a block, and a post with a cap
        for r, f, z0, z1 in ((26, 8.5, -6, 8), (22.5, 5.5, 8, 16.5)):
            for b0, b1 in rows(c - r, c + r, (13, 20)): g.box('brick', (-9, f), (b0 + .25, b1 - .25), (z0, z1 + RNG.uniform(-.5, .3)), np.array(RING) * .9, .2, .4)
            for sd in (-1, 1):
                for a0, a1 in rows(-B - 2, -9, (16, 26)): g.box('brick', (a0 + .25, a1 - .25), tuple(sorted((c + sd * r, c + sd * (r - 9)))), (z0, z1 + RNG.uniform(-.5, .3)), np.array(RING) * .55, .2, .4)
        for z0, z1 in ((16.5, 30), (30, 44)):
            for b0, b1 in rows(c - 14, c + 14, (11, 17)): g.box('brick', (-2, 3.4 + RNG.uniform(-.3, .4)), (b0 + .3, b1 - .3), (z0 + .3, z1 - .3), np.array(BRICK) * .95, .2, .35)
        for z0, z1 in ((44, 77), (77, 116), (116, 152)): g.box('curb', (-2, 6), (c - 4.6, c + 4.6), (z0 + .3, z1 - .2), RING, .12, .35)
        g.box('curb', (-2, 7.4), (c - 6.2, c + 6.2), (152, 155), RING, 0, .3); g.box('curb', (-2, 9.6), (c - 8, c + 8), (155, 162), np.array(RING) * 1.12, 0, .5)
    g.out(); setup(W, H, SAMPLES); im = shot('body', W, H, sharp=.75, grain=.045); im = tone([im], .7, 1.5)[0]
    yy, xx = np.mgrid[0:H, 0:W] + .5; a = ((xx - ORG[0]) + 2 * (yy - ORG[1])) / 2; b = (xx - ORG[0]) - a          # the place on the water
    dark = 178 * (yy > ORG[1] - (xx - ORG[0]) / 2 - T * math.sqrt(.75)) * np.clip(-a / 27, 0, 1) * np.clip((L + 4 - b) / 12, 0, 1); al = im[..., 3] / 255; out = al * 255 + dark * (1 - al); im[..., :3] *= (al * 255 / np.maximum(out, 1e-6))[..., None]; im[..., 3] = out
    OUT[0] = OUT[0].parent; im[..., 3] *= np.clip(216.6 + xx / 2 - yy, 0, 1); save(WHAT, 0, im, W, H)          # the bank of the canal covers the rest


def small(w, h, make, strong, split=None):
    """One small thing and its soft shadow on the road."""
    g = Batch(); make(g); g.out(); setup(w, h, SAMPLES); im = shot(WHAT, w, h, sharp=.6, grain=.035)
    bpy.ops.mesh.primitive_plane_add(size=5000); p = bpy.context.object; p.is_shadow_catcher = True; sun = [o for o in SC.objects if o.type == 'LIGHT'][0]; sun.data.angle = math.radians(30); s = shot(WHAT + '-shadow', w, h, sharp=0, grain=0)
    ims = [im] if not split else split(im); al = [i[..., 3:] / 255 for i in ims]; sh = [s] if not split else split(s); ims = tone(ims); full = []
    X, Y = np.arange(w)[None, :, None], np.arange(h)[:, None, None]; end = np.clip((w - 3 - X) / 24, 0, 1) * np.clip((h - 1 - Y) / 6, 0, 1); end = [end] if not split else split(np.repeat(end, 4, 2))
    for i, k, q, e in zip(ims, al, sh, end):
        d = np.clip(q[..., 3:] - 255 * k, 0, 255) * strong * e[..., :1]; out = 255 * k + d * (1 - k); full.append(np.concatenate([i[..., :3] * 255 * k / np.maximum(out, 1e-6), out], -1))
    return full


def post(g):
    ORG[:] = [17, 44.3]; g.box('rail', (-4.3, 4.3), (-4.3, 4.3), (0, 4), BROWN, 0, .15); g.box('carved', (-3.9, 3.9), (-3.9, 3.9), (4, 6.5), np.array(PALE) * .5, 0, .1); g.box('carved', (-3.1, 3.1), (-3.1, 3.1), (6, 40), np.array(GREY) * 1.25)
    for x in (-1, 1):
        for y in (-1, 1): g.box('rail', tuple(sorted((x * 3.6, x * 2.2))), tuple(sorted((y * 3.6, y * 2.2))), (6, 40), BROWN, .1, .1)
    for z in (6.5, 21.5, 37.5): g.box('rail', (-3.5, 3.5), (-3.5, 3.5), (z, z + 2), BROWN, .1, .1)
    for ax in (0, 1):
        for z in (15, 30): g.turn('carved', ((3.1, 0, z), (0, -3.1, z))[ax], [(1.5, 0), (1.1, .7), (.3, .9)] if ax == 0 else [(.3, -.9), (1.1, -.7), (1.5, 0)], np.array(GREY) * 1.5, 10, 'ab'[ax])
    g.box('rail', (-3.0, 3.0), (-3.0, 3.0), (40, 41.5), np.array(BROWN) * .5); V = []; prof = ((3.3, 41.5), (3.8, 42.4), (3.8, 44), (3.5, 45.8), (2.8, 47.4), (1.7, 48.6))
    for r, z in prof: V += [(-r, -r, z), (r, -r, z), (r, r, z), (-r, r, z)]
    g.add('carved', V, [(4 * i + j, 4 * i + (j + 1) % 4, 4 * i + 4 + (j + 1) % 4, 4 * i + 4 + j) for i in range(5) for j in range(4)] + [(20, 21, 22, 23)], PALE)


def plate(g, mat, b, z, t, col, solid, step=.45):        # an upright plate with holes: solid(b, z) tells where the stone is
    zs = np.arange(z[0], z[1] + 1e-6, step)
    for x in np.arange(b[0], b[1], step):
        on = [solid(x + step / 2, q + step / 2) for q in zs[:-1]]; k = 0
        while k < len(on):
            if on[k]:
                e = k
                while e < len(on) and on[e]: e += 1
                g.box(mat, (-t, t), (x, x + step + .01), (zs[k], zs[e] if e < len(zs) else z[1]), col); k = e
            else: k += 1


def panel(g):
    ORG[:] = [9, 53.6]; N = 43
    for b in (3, 19, 35): g.box('carved', (-2.6, 2.6), (b, b + 5.5), (0, 4.6), np.array(GREY) * .9, .1, .2)
    def cloud(x, z):                                       # three lobes, wide at the foot
        for c in (9.2, 21.8, 34.4):
            for u, v, r in ((-2.1, -2.0, 2.4), (2.1, -2.0, 2.4), (0, 1.7, 2.4)):
                if (x - c - u) ** 2 + (z - 16 - v) ** 2 < r * r: return False
        return True
    plate(g, 'carved', (.6, N - .6), (8, 23), .8, np.array(GREY) * 1.15, cloud)
    for c in (9.2, 21.8, 34.4):                           # a raised rim around each hole, and a thin line between them
        t = np.linspace(.0, TAU, 26); r = 4.3 + .6 * np.cos(3 * (t - math.pi / 2)); g.tube('carved', np.stack([np.full(26, 1.2), c + np.cos(t) * r, 16 + np.sin(t) * r], -1), .42, np.array(GREY) * 1.5, 5)
    for b in (.3, N - 1.7): g.box('rail', (-1.2, 1.2), (b, b + 1.4), (8, 23), np.array(BROWN) * .85, .08, .1)
    g.box('rail', (-1.7, 1.7), (0, N), (4.4, 8.4), BROWN, 0, .15); g.box('rail', (-1.1, 1.1), (0, N), (22.6, 25), BROWN, 0, .15)
    for b in (5.4, 14, 22.6, 31.2, 38.6): g.turn('rail', (0, b, 25), [(1.2, 0), (.8, 1.6), (1.2, 4), (.8, 5.6), (1.2, 7)], np.array(GREY) * 1.3, 8)
    g.box('rail', (-1.4, 1.4), (-.6, N + .6), (31.8, 34.6), np.array(BROWN) * 1.1, 0, .15)


def fence(g):
    ORG[:] = [6.8, 50]; N = 43
    def moons(x, z): return not any((x - c) ** 2 + (z - 29) ** 2 < 5.2 ** 2 and z < 29 for c in (8, 21.5, 35))
    plate(g, 'carved', (0, N), (21.5, 31), .9, np.array(PALE) * .8, moons); g.box('carved', (-1.2, 1.2), (-.4, N + .4), (29.6, 31.6), np.array(PALE) * 1.1, 0, .15)
    g.box('rail', (-1.6, 1.6), (0, N), (18.6, 21.6), BROWN, 0, .15); g.box('rail', (-1.7, 1.7), (0, N), (0, 3.4), BROWN, 0, .15)
    for b in (0, N - 3.2): g.box('rail', (-1.7, 1.7), (b, b + 3.2), (0, 19), np.array(BROWN) * 1.05, 0, .1)
    for k, (p, q) in enumerate((((5, 3), (13, 18.5)), ((13.4, 18.5), (21, 3)), ((21.8, 3), (29.6, 18.5)), ((30, 18.5), (38.4, 3)))): g.tube('rail', [(.2 if k % 2 == 0 else -.6, *p), (.2 if k % 2 == 0 else -.6, *q)], 2.1, np.array(BROWN) * (1.15 if k % 2 == 0 else .6), 6)


def tower(g):
    ORG[:] = [27, 71]; D = (.150, .118, .098)
    def ring(r, z, col, mat='carved', j=.05): g.box(mat, (-r, r), (-r, r), z, col, j, .12)
    for z0, z1, o in ((0, 5, 11), (5, 8, 10.3)):           # a foot of grey blocks
        ring(o - .4, (z0, z1), DARK, 'dark')
        for ax in (0, 1):
            for u0, u1 in rows(-o, o, (5, 9)): v = ((o - 1, o), (-o, 1 - o))[ax]; g.box('brick', *((v, (u0 + .12, u1 - .12)) if ax == 0 else ((u0 + .12, u1 - .12), v)), (z0 + .1, z1 - .1), np.array(BRICK) * 1.7, .25, .12)
    ring(10.1, (8, 9.4), np.array(BRICK) * 1.7, 'brick'); ring(8.7, (9, 30), np.array(D) * .6)
    for ax in (0, 1):                                      # carved flowers between corner posts
        at = lambda u, z, f=0: (8.9 + f, u, z) if ax == 0 else (u, -8.9 - f, z)
        for u in (-8.7, 8.7): g.tube('rail', [at(u, 9), at(u, 30)], .85, np.array(BROWN) * 1.15, 6)
        for z in (10, 29.2): g.tube('rail', [at(-8.7, z), at(8.7, z)], .75, np.array(BROWN) * 1.2, 6)
        for cu, cz, sg in ((-4, 15, 1), (4, 15, -1), (-4, 24, -1), (4, 24, 1)):
            t = np.linspace(0, 1.75 * math.pi, 18); r = 3.4 * (1 - t / 8); g.tube('carved', [at(cu + sg * math.cos(x) * k, cz + math.sin(x) * k * 1.1) for x, k in zip(t, r)], np.linspace(.75, .45, 18), np.array(BROWN) * 1.5, 5)
        for k in range(8): x = k * TAU / 8; g.tube('carved', [at(0, 19.5), at(math.cos(x) * 2.5, 19.5 + math.sin(x) * 2.8)], (.45, .85), np.array(BROWN) * 1.7, 5)
        g.turn('carved', at(0, 19.5), [(1.1, 0), (.6, .9)] if ax == 0 else [(.6, -.9), (1.1, 0)], PALE, 9, 'ab'[ax])
    for r, z, c in ((9.7, (30, 31.6), 1.5), (9.0, (31.6, 33), .7), (10.1, (33, 34.8), 1.7), (9.2, (34.8, 36.2), .7), (9.8, (36.2, 37.8), 1.4), (8.6, (37.8, 46), .85)): ring(r, z, np.array(D) * c)
    def roof(r0, r1, z0, z1, n):                           # four slopes with ribs, corners turned up
        lift = lambda u: 1.3 * abs(u) ** 4
        for ax, sd in ((0, 1), (1, -1), (0, -1), (1, 1)):
            f = lambda u, t: ((sd * (r0 + (r1 - r0) * t), u * (r0 + (r1 - r0) * t), z0 + (z1 - z0) * t ** 1.25 + lift(u) * (1 - t)) if ax == 0 else (u * (r0 + (r1 - r0) * t), sd * (r0 + (r1 - r0) * t), z0 + (z1 - z0) * t ** 1.25 + lift(u) * (1 - t)))
            U = np.linspace(-1, 1, 9); Q = np.linspace(0, 1, 5); g.add('dark', [np.array(f(u, t)) - (0, 0, .3) for u in U for t in Q], [(i * 5 + j, i * 5 + j + 1, i * 5 + j + 6, i * 5 + j + 5) for i in range(8) for j in range(4)], np.array(D) * .75)
            for k in range(n): u = -1 + 2 * (k + .5) / n; g.tube('slate', [f(u, t) for t in Q], .62, np.array(D) * RNG.uniform(.8, 1.1), 5, .08)
            g.tube('carved', [np.array(f(u, 0)) - (0, 0, .4) for u in U], .55, np.array(D) * 1.6, 5)
        for x in (-1, 1):
            for y in (-1, 1): g.tube('carved', [(x * (r0 + (r1 - r0) * t), y * (r0 + (r1 - r0) * t), z0 + (z1 - z0) * t ** 1.25 + 1.3 * (1 - t) + .4) for t in np.linspace(0, 1, 6)], .7, np.array(D) * 1.7, 6)
    for ax in (0, 1):                                      # small brackets below the eaves
        for k in range(5): u = -6.6 + k * 3.3; g.box('carved', *(((8.4, 9.6), (u - .6, u + .6)) if ax == 0 else ((u - .6, u + .6), (-9.6, -8.4))), (40, 45), np.array(D) * 1.25, .2)
    roof(11, 6, 46, 53, 11); ring(6, (51, 57), np.array(D) * 1.1)
    for ax in (0, 1):
        for k in range(3): u = -3.4 + k * 3.4; g.box('carved', *(((5.8, 6.4), (u - .9, u + .9)) if ax == 0 else ((u - .9, u + .9), (-6.4, -5.8))), (53, 56), np.array(D) * 1.7, .2)
    roof(8, 4, 57, 62.5, 8); ring(4, (61.5, 66.5), np.array(D) * 1.4); ring(4.5, (66, 67.4), np.array(D) * 1.9); ring(2.9, (67.4, 69.5), np.array(D) * 1.4)
    g.turn('carved', (0, 0, 69), [(3, 0), (3.3, 1.2), (2.2, 2.4), (1.6, 3), (2.5, 4.2), (2.0, 5.6), (1.0, 6.4), (1.4, 7.4), (.9, 8.6), (.65, 10), (.45, 12.6)], np.array(PALE) * .72, 14)


def halves(im): r = np.zeros_like(im); r[:, :im.shape[1] - 27] = im[:, 27:]; return [np.where((np.arange(im.shape[1]) < 27)[None, :, None], im, 0), r]     # the left half, and the right half with the shadow


OUT[0].mkdir(parents=True, exist_ok=True)
if WHAT == 'qiao-053-a1': bridge()
else:
    w, h, make, strong = {'qiao-053-a2': (36, 49, post, .28), 'qiao-053-a3': (74, 71, fence, .34), 'qiao-053-b3': (65, 60, panel, .30), 'qiao-045-d': (87, 82, tower, .55)}[WHAT]
    ims = small(w, h, make, strong, halves if make is tower else None); OUT[0] = OUT[0].parent
    if make is tower:                                      # the third frame is the whole thing in black, six pixels to the right
        l, r = ims; k = np.zeros_like(l); k[:, 6:33] = l[:, :27]; k[:, 33:] = r[:, :54]; k[..., :3] = 0; ims.append(k)
    for k, im in enumerate(ims): save(WHAT, k, im, w, h)
