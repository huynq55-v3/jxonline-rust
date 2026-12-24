"""Tree stumps and logs, as own models. No pixel of the original art is used. From the original file come only numbers: the ends and the thickness of each log, and the mean colours.
  blender -b --factory-startup --python-exit-code 1 -P shu-zhuang.py -- OUT_FOLDER RESOURCE_ID [samples]
It writes OUT_FOLDER/<resource id>/frame_*.png, the input of "art png"."""
import runpy, sys
from pathlib import Path
sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent; ART = HERE.parents[1]
sys.path[:0] = [str(ART / 'lib'), str(HERE)]
import build3d
from build3d import *
from sculpt import lumps, curve, rope

argv = sys.argv[sys.argv.index('--') + 1:]
OUT[0], RID, SAMPLES = Path(argv[0]).resolve(), argv[1], int(argv[2]) if len(argv) > 2 else 48
sys.argv = ['art', 'list']; A = runpy.run_path(str(ART / 'art'), run_name='lib')
R = np.random.default_rng([*RID.encode()]); build3d.RNG = R; PAD = 30
BARK, CUT = np.array((.105, .088, .060)), np.array((.190, .150, .080))


def at(x, y, z=0.): return np.array([x + PAD, -2 * (y + PAD + .8660254 * z), z])        # the place at height z that covers the pixel (x, y)
def unit(v): return v / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-9)


def bark(s, L, r, moss):
    """Deep furrows along the wood, plates between them, and moss in some places."""
    def rel(u, v, P):
        a = np.stack([np.cos(u * TAU) * r / 1.9, np.sin(u * TAU) * r / 1.9, v * L / 8 + s], -1); k = lumps(a, 1, 4); fine = lumps(a * (2.6, 2.6, 2.4), 1, 5); warp = lumps(np.stack([v * L / 14 + s, u * 0 + 3, u * 0], -1), 1, 3); f = np.abs(np.sin((u * round(r * 1.5) + 1.0 * k + .7 * warp) * math.pi)); crack = np.clip(1 - f / .55, 0, 1) * np.clip(lumps(a * (1, 1, 1.7), 1, 8) * 2.6 - .5, 0, 1)
        return .11 * r ** .8 * (k - .5) - .13 * r ** .8 * crack + .25 * (fine - .5), np.clip((.30 + .95 * k + .7 * (fine - .3)) * (1 - .78 * crack), .06, 2.2)
    return rel


def log(g, line, radii, ends=(1, 1), moss=0., tint=1., seed=0.):
    """line: places in the world. ends: 1 is a sawn end with rings, 0 is hidden or broken."""
    t = np.linspace(0, 1, 90); K_ = np.array(line, float); P = curve(K_, t); L = np.linalg.norm(np.diff(P, axis=0), axis=1).sum(); rr = np.interp(t, np.linspace(0, 1, len(radii)), radii) * (1 + .05 * np.sin(t * 9 + seed)); green = np.array((.80, 1.0, .58)); rope(g, 'timber', P, rr, BARK * tint * (green * moss + (1 - moss)), bark(seed, L, float(np.mean(radii)), moss), (150, int(L * 1.3) + 40), cap=(False, False))
    for side in (0, 1):
        i = -side; c = P[i]; n = unit(P[i] - P[i + (1 if side == 0 else -1) * 3]); sawn(g, c, n, rr[i], ends[side], seed + side * 5)


def sawn(g, c, n, r, clean, seed):
    a = unit(np.cross(n, (0, 0, 1.) if abs(n[2]) < .9 else (0, 1., 0))); b = np.cross(n, a); m, k = 72, 34; w = np.linspace(0, TAU, m, endpoint=False); q = np.linspace(0, 1, k); W, Q = np.meshgrid(w, q); edge = 1 + .05 * np.sin(3 * W + seed) + .03 * np.sin(7 * W + 2 * seed)
    off = Q * r * .97 * edge; ring = np.sin((Q * edge * r * 1.15 + .25 * np.sin(2 * W + seed)) * TAU * .62); crack = np.max([np.clip(1 - np.abs((W - t + math.pi) % TAU - math.pi) * Q * r / .55, 0, 1) * (Q < l) for t, l in zip(R.uniform(0, TAU, 5), R.uniform(.55, .98, 5))], 0)
    V = c + a * (off * np.cos(W))[..., None] + b * (off * np.sin(W))[..., None] + n * ((.35 + .12 * ring - 1.1 * crack) * (1 - .25 * Q))[..., None]; old = lumps(np.stack([off * np.cos(W) / 3 + seed, off * np.sin(W) / 3, 0 * W], -1), 1, 6)
    C = CUT * ((.55 + .30 * ring + .75 * (old - .3)) * (1 - .8 * crack) * (1 - .45 * np.clip((Q - .86) / .14, 0, 1)) * (1 if clean else .35))[..., None] * np.where((Q < .30)[..., None], (1.15, .95, .72), 1.); g.add('timber', V.reshape(-1, 3), [(i * m + j, i * m + (j + 1) % m, (i + 1) * m + (j + 1) % m, (i + 1) * m + j) for i in range(k - 1) for j in range(m)], np.maximum(C, .004).reshape(-1, 3), True, True)


def knob(g, p, d, l, r, seed): log(g, [p, p + unit(np.array(d, float)) * l * .55, p + unit(np.array(d, float) + R.normal(0, .15, 3)) * l], [r, r * .8, r * .6], (1, 1), 0, 1., seed)


def lying(g, a, b, ra, rb, lift=0., bow=(0, 0), knots=(), **k):
    """A log on the ground. a and b: the middles of its two ends in the picture. knots: how far along it a cut branch stands, its length and its thickness."""
    z0, z1 = ra * .9 + lift, rb * .9 + lift; p, q = at(*a, z0), at(*b, z1); m = (p + q) / 2 + (bow[0], bow[1], 0); log(g, [p, (p + m) / 2 + (0, 0, .3), m, (q + m) / 2, q], [ra, (3 * ra + rb) / 4, (ra + rb) / 2, (ra + 3 * rb) / 4, rb], **k)
    for i, (f, l, t) in enumerate(knots): e = np.interp(f, (0, .5, 1), (0, 1, 0)); knob(g, p + (q - p) * f + (m - (p + q) / 2) * e + (0, 0, (ra + (rb - ra) * f) * .85), (.1, .1, 1), l, t, 7. + i)


def stump(g, w, h):
    base = at(26, 43); H = 38.; t = np.linspace(0, 1, 60); P = base + np.stack([1.2 * t, 0 * t, H * t], -1); rel0 = bark(3., H, 12., 0)
    def rel(u, v, P_): d, c = rel0(u, v, P_); foot = np.exp(-v * 5.5); lobes = np.clip(np.cos((u * 6 + .25) * TAU) * .5 + .5, 0, 1) ** 1.5; return d + foot * 7.5 * (lobes - .25), c * (1 - .35 * foot * (1 - lobes))
    rope(g, 'timber', P, 12.0 + 3.0 * np.exp(-t * 6) - .6 * t, BARK * 1.05, rel, (170, 100), cap=(False, False)); sawn(g, P[-1], np.array((.05, -.05, 1.)), 11.8, 1, 2.)
    for k in range(6): w_ = (k + .25 * 0) / 6 * TAU + .55 + R.uniform(-.15, .15); d = np.array([math.cos(w_), math.sin(w_), 0]); l = R.uniform(6, 10); log(g, [base + d * 11 + (0, 0, 6), base + d * (13 + l * .4) + (0, 0, 2.6), base + d * (14 + l) + R.normal(0, 1.5, 3) * (1, 1, 0) + (0, 0, .4)], [4.2, 2.8, 1.0], (0, 0), .1, 1., k * 3.)


def pile(g):
    M = dict(moss=.25)
    lying(g, (13, 41), (68, 79), 9.6, 8.2, moss=.55, tint=.95, seed=1.); knob(g, at(16, 38, 12), (-.2, 0, 1), 9, 1.8, 11.); knob(g, at(9, 47, 10), (-1, .1, .35), 8, 1.8, 12.); knob(g, at(20, 36, 14), (.3, 0, 1), 6, 1.4, 13.)
    lying(g, (37, 49), (131, 92), 9.0, 9.8, moss=.45, tint=1.0, seed=2.); lying(g, (40, 32), (139, 77), 7.8, 9.1, 12, moss=.2, seed=3.); lying(g, (62, 22), (160, 66), 7.8, 8.9, 10, tint=1.05, seed=4., **M); lying(g, (40, 14), (150, 62), 7.2, 8.5, 2, tint=.8, seed=5.); lying(g, (63, 27), (143, 60), 7.8, 8.9, 25, tint=1.05, seed=6.); lying(g, (75, 19), (143, 42), 8.5, 9.3, 36, tint=1.1, seed=7.); lying(g, (60, 5), (150, 47), 6.3, 7.5, 14, tint=.75, seed=8.)


def main():
    src = A['load'](A['original'](A['res'](RID))); fr = [src['frame'](f) for f in range(src['n'])]; cx, cy = src['ref']; wide = sum(f[0] for f in fr); high = max(f[1] for f in fr); W, H = wide + 2 * PAD, high + 2 * PAD
    setup(W, H, SAMPLES); MAT['timber'] = material('timber', .95, .30, .5, 1.3, moss=.18, dirt=.45); bpy.ops.mesh.primitive_plane_add(size=6000); ground = bpy.context.object; ground.is_shadow_catcher = True
    sun = [o for o in SC.objects if o.type == 'LIGHT'][0]; sun.data.angle = math.radians(8); g = Batch('all')
    if RID == 'shu-zhuang-2': stump(g, wide, high)
    elif RID == 'shu-zhuang-4': pile(g)
    elif RID == 'shu-zhuang-6': lying(g, (11, 67), (113, 17), 10.0, 14.0, bow=(-4, 10), moss=.35, seed=4., knots=((.60, 6, 2.2), (.36, 3.5, 1.8)))
    elif RID == 'shu-zhuang-7': lying(g, (4, 7), (62, 31), 6.2, 9.0, bow=(4, 6), moss=.15, seed=6., knots=((.74, 5, 1.2), (.32, 3.5, 1.6)))
    else: lying(g, (9, 9), (59, 55), 7.8, 12.0, bow=(4, 4), moss=.2, seed=9., knots=((.72, 5.5, 1.4), (.34, 4, 2.0)))
    g.out(); a = shot(RID, W, H, sharp=.7, grain=.03); x = 0; full = np.concatenate([np.array([p or (0, 0, 0, 0) for p in f[4]], float).reshape(f[1], f[0], 4) if f[1] == high else np.zeros((high, f[0], 4)) for f in fr], 1)
    solid = full[..., 3] > 200; want = full[solid][:, :3]; want = want[want.max(1) > 12]; b = a[PAD:PAD + high, PAD:PAD + wide]; dark = (b[..., :3].max(-1) < 8) & (b[..., 3] < 250); ink = (b[..., 3] > 200) & ~dark; got = b[ink][:, :3]; gam = float(np.clip((want.std() / want.mean()) / (got.std() / got.mean()), .8, 1.8)); fix = lambda v: 255 * (np.clip(v, 0, 255) / 255) ** gam; k = want.mean(0) / fix(got).mean(0); print('PART', RID, want.mean(0).round(), got.mean(0).round(), round(gam, 2), k.round(2))
    soft = full[..., 3][(full[..., 3] > 20) & ~solid]; old = np.percentile(soft, 75) if len(soft) > 40 else 90; new = b[..., 3][dark & (b[..., 3] > 12)]; new = max(1, np.percentile(new, 75)) if len(new) else 1; lit = b[..., :3].copy(); b = b.copy(); b[..., :3] = np.clip(fix(lit) * k, 0, 255); yy, xx = np.mgrid[0:high, 0:wide] + .5; edge = np.clip(np.minimum.reduce([xx, wide - xx, yy, high - yy]) / 7, 0, 1)
    b[..., 3] = np.where(dark, np.clip(b[..., 3] - 20, 0, 255) * edge * min(1., old / new), b[..., 3])
    for f, (w, h, ox, oy, _) in enumerate(fr): out = np.zeros((src['size'][1], src['size'][0], 4)); out[oy + cy:oy + cy + h, ox + cx:ox + cx + w] = b[:h, x:x + w]; x += w; save(RID, f, out, src['size'][0], src['size'][1])


main()
