"""Old trees for the towns, as own models. No pixel of the original art is used. From the original file come only numbers:
the place of the trunk, the size of the crown and the mean colour.
  blender -b --factory-startup --python-exit-code 1 -P shu-mu.py -- OUT_FOLDER RESOURCE_ID [samples] [frames, for example 0,1]
It writes OUT_FOLDER/<resource id>/frame_*.png, the input of "art png"."""
import runpy, sys
from pathlib import Path
sys.dont_write_bytecode = True
ART = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ART / 'lib'))
import build3d
from build3d import *

argv = sys.argv[sys.argv.index('--') + 1:]
OUT[0], RID, SAMPLES = Path(argv[0]).resolve(), argv[1], int(argv[2]) if len(argv) > 2 else 40
ONLY = [int(x) for x in argv[3].split(',')] if len(argv) > 3 else None
sys.argv = ['art', 'list']; A = runpy.run_path(str(ART / 'art'), run_name='lib')

# leaf: shape and length in pixels. cover: how many leaves lie over each other. lead: how far the trunk goes up in the crown. cell: how coarse the outline of the crown is read.
# light: the light and dark places of the crown follow the original too (blurred), and dark leaves count as crown.
KIND = {
    'xiao-ye-guo-shu-3': dict(leaf='oval', size=5.0, cover=1.5, lead=.80, cell=2, light=True),
    'xiang-shu-4': dict(leaf='maple', size=7.0, cover=2.4, pad=20),
    'da-xiang-shu': dict(leaf='oak', size=8.0, cover=1.55, lead=.80, cell=2, light=True, limb=.48),
    'xiao-ye-guo-shu': dict(leaf='lobed', size=5.0, cover=2.4, lead=.36, cell=2),
    'ju-zi-shu': dict(leaf='oval', size=5.6, cover=2.2, lead=.42, cell=2, fruit='orange'),
    'xiang-shu': dict(leaf='lobed', size=7.8, cover=2.9, lead=.96, cell=4),
    'fu-rong-shu': dict(leaf='maple', size=11.0, cover=3.1, lead=.80, cell=4, fruit='flower'),
    'pu-ti-shu': dict(leaf='oval', size=6.6, cover=2.5, lead=.93, cell=3, light=True, limb=.36),
    'feng-shu': dict(leaf='star', size=13.5, cover=3.4, red=True),
    'shan-shu': dict(size=5.6),
}
# half outlines of the leaves: (along the leaf, to the side), the leaf stalk is at 0,0
SHAPE = {
    'oak': ((0, 0), (.18, .14), (.28, .30), (.42, .18), (.56, .36), (.70, .20), (.86, .22), (1, 0)),
    'oval': ((0, 0), (.25, .20), (.55, .25), (.85, .13), (1, 0)),
    'lobed': ((0, 0), (.12, .08), (.10, .44), (.34, .13), (.44, .56), (.60, .13), (.84, .36), (.80, .10), (1, 0)),
    'maple': ((0, 0), (-.08, .32), (.14, .15), (.22, .64), (.38, .18), (.74, .48), (.62, .11), (1, 0)),
    'star': ((0, 0), (0.071, 0.268), (0.261, 0.108), (0.415, 0.543), (0.353, 0.108), (0.839, 0.421), (0.423, 0.046), (1, 0)),      # seven narrow points
}
K = KIND[next(k for k in KIND if k in RID)]


def leaf_material():
    m = bpy.data.materials.new('leaf'); m.use_nodes = True; N, L = m.node_tree.nodes, m.node_tree.links; N.clear()
    c, d, t, x, o = (N.new('ShaderNode' + k) for k in ('VertexColor', 'BsdfDiffuse', 'BsdfTranslucent', 'MixShader', 'OutputMaterial')); c.layer_name = 'c'; x.inputs[0].default_value = .30
    L.new(c.outputs[0], d.inputs[0]); L.new(c.outputs[0], t.inputs[0]); L.new(d.outputs[0], x.inputs[1]); L.new(t.outputs[0], x.inputs[2]); L.new(x.outputs[0], o.inputs[0]); return m


MAT['leaf'] = leaf_material(); MAT['bark'] = material('bark', 1, .4, .5, 1, moss=.4, dirt=.5, streak=.3)
BARK = (.066, .046, .028)


def unit(v): return v / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-9)


def limb(g, p, q, r0, r1, bend=.12, n=9, rough=.10):
    """A crooked branch in true space."""
    R = build3d.RNG; p, q = np.array(p, float), np.array(q, float); L = np.linalg.norm(q - p); t = np.linspace(0, 1, n)[:, None]; m = (p + q) / 2 + R.normal(0, bend * L, 3) * (1, 1, .5); P = (1 - t) ** 2 * p + 2 * t * (1 - t) * m + t * t * q
    P[1:-1] += R.normal(0, .02 * L, (n - 2, 3)); T = unit(np.gradient(P, axis=0)); ref = np.array([.31, .83, .46]); a = unit(np.cross(T, ref)); b = np.cross(a, T); w = np.linspace(0, TAU, 8, endpoint=False); r = (r0 + (r1 - r0) * t[:, 0] ** .8) * (1 + R.uniform(-rough, rough, n))
    V = P[:, None] + r[:, None, None] * (np.cos(w)[None, :, None] * a[:, None] + np.sin(w)[None, :, None] * b[:, None]); F = [(i * 8 + j, i * 8 + (j + 1) % 8, (i + 1) * 8 + (j + 1) % 8, (i + 1) * 8 + j) for i in range(n - 1) for j in range(8)]
    g.add('bark', V, F, BARK, True, True); return P


def roots(g, base, r):
    for k in range(5): w = k * TAU / 5 + build3d.RNG.uniform(-.4, .4); d = np.array([math.cos(w), math.sin(w), 0]); limb(g, base + d * r * .3 + (0, 0, r * 1.7), base + d * r * build3d.RNG.uniform(1.2, 1.9) - (0, 0, .8), r * .5, r * .2, .06, 6)


def blades(g, P, nn, d, size, cols):
    """Leaves with a real outline: lobed, pointed or oval, with a light rib in the middle and a small fold."""
    H = np.array(SHAPE[K['leaf']]); H = np.concatenate([H, (H[1:-1] * (1, -1))[::-1]]); m = len(H); n = len(P); s = unit(np.cross(nn, d)); d = np.cross(s, nn); k = (size * build3d.RNG.uniform(.70, 1.20, n))[:, None, None]
    V = P[:, None] + k * (H[None, :, :1] * d[:, None] + H[None, :, 1:] * s[:, None] - .60 * np.abs(H[None, :, 1:]) * nn[:, None]); mid = P[:, None] + k * (.28 if K['leaf'] == 'star' else .42) * d[:, None] + .3 * nn[:, None]; V = np.concatenate([mid, V], 1).reshape(-1, 3)
    i = (np.arange(n) * (m + 1))[:, None]; a = np.arange(m)[None]; F = np.stack([np.broadcast_to(i, (n, m)), i + 1 + a, i + 1 + (a + 1) % m], -1).reshape(-1, 3).tolist(); C = np.repeat(cols[:, None], m + 1, 1); C[:, 0] *= 1.30; C[:, 1:] *= build3d.RNG.uniform(.50, 1.30, (n, m, 1)); g.add('leaf', V, F, C.reshape(-1, 3), False, True)


def blur(a, r):
    ker = np.hanning(2 * r + 3)[1:-1]; ker /= ker.sum(); a = np.apply_along_axis(np.convolve, 0, np.pad(a, r), ker, 'same'); return np.apply_along_axis(np.convolve, 1, a, ker, 'same')[r:-r, r:-r]


def grown(g, im, solid, foot, y1, base, thick=0):
    """A tree that grows into the outline of the crown of the original frame. From the picture come only numbers: where the crown is (blurred), the width of the trunk and four colours."""
    R = build3d.RNG; c = im[..., :3]; green = solid & ((c[..., 0] > c[..., 1] + 25) if K.get('red') else (c[..., 1] > c[..., 0] + 6))
    if K.get('light'): bare = blur((solid & (c[..., 1] < c[..., 0] + 5)).astype(float), 3); dim = c.mean(-1) < 48; green |= solid & (blur(green.astype(float), 7) > .22) & ((c[..., 1] > c[..., 0] + 1) | dim); spot = blur(green.astype(float), 4); shine = blur(c.mean(-1) * green, 4) / np.maximum(spot, .05); lo, hi = np.percentile(shine[spot > .3], (5, 95))
    room = blur(green.astype(float), K['cell'])
    least = .20 if K.get('light') else .36 if K['cell'] > 3 else .30; ys, xs = np.nonzero(room > min(least, .30)); lum = c[green].mean(1); q = np.percentile(lum, (0, 30, 60, 85, 100)); pal = np.array([c[green][(lum >= a) & (lum <= b)].mean(0) for a, b in zip(q, q[1:])]); pal[0] *= .72; pal[3] *= 1.12; pal = np.clip(pal.mean(1, keepdims=True) + 1.05 * (pal - pal.mean(1, keepdims=True)), 2, 250); pal = (pal / 255) ** 2.2 * 1.5
    top, low = np.percentile(ys, .5 if not K.get('light') else .02), np.percentile(ys, 99 if not K.get('light') else 99.9); rows = [np.count_nonzero(solid[y] & ~green[y]) for y in range(int(y1) - 26, int(y1) - 9)]; r = float(np.clip(np.median(rows) / 2, 2.5, 9)) if not thick else float(np.clip(thick, 2.5, 17)); half = np.ones(len(room))
    for y in range(int(top), int(low) + 1): x = xs[np.abs(ys - y) < 5]; half[y] = max(6, (x.max() - x.min()) / 2) if len(x) else 6
    mid = np.array([xs[np.abs(ys - y) < 5].mean() if (np.abs(ys - y) < 5).any() else foot for y in range(len(room))])
    def place(x, y, back):                               # a point of the picture and its depth give a place in space
        if K.get('light'): back = np.minimum(back, 2 * (y1 - y) - 14)      # leaves that hang lower than the foot are in front of it
        return np.stack([base[0] + x - foot, base[1] + back, np.maximum((y1 - y - back / 2) / .866, 3)], -1)
    def depth(x, y): u = np.clip(np.abs(x - mid[y]) / half[y], 0, 1); return .62 * half[y] * np.sqrt(1 - u * u) + 2
    # twigs: points with a distance between them, in three layers from the back to the front
    T = []; gap = K['size'] * 1.05
    for layer in (-.85, 0, .85):
        L = []; e = int(gap) + 1; dy, dx = np.mgrid[-e:e + 1, -e:e + 1]; near = dx * dx + dy * dy <= gap * gap; taken = np.zeros((len(room) + 2 * e, room.shape[1] + 2 * e), bool)
        for i in R.permutation(len(xs))[:6000]:
            x, y = xs[i], ys[i]
            if not taken[y + e, x + e]: taken[y:y + 2 * e + 1, x:x + 2 * e + 1] |= near; L.append((x, y, -depth(x, y) * (layer + R.uniform(-.25, .25))))
        T += L
    T = np.array(T); tip = place(T[:, 0] + .5, T[:, 1] + .5, T[:, 2])
    # the trunk, then branches that start from the nearest wood below
    end = place(np.array(float(.8 * foot + .2 * mid[int(top) + 8] if K['lead'] > .75 else .7 * foot + .3 * mid[int((top + low) / 2)])), np.array(y1 - (y1 - top) * K['lead']), np.array(0.)); u = np.linspace(0, 1, 16)[:, None]; wood = base + (end - base) * np.concatenate([u ** 1.3, u, u], 1); wood[2:-1, :2] += R.normal(0, .35 if K['lead'] > .75 else .8, (13, 2)); tube(g, wood, (r * (1.02 + .35 * np.exp(-u * 26) - (.86 if K['lead'] > .75 else .5) * u ** .9))[:, 0]); roots(g, base, r * .95)
    N = [p for p in wood if p[2] > wood[-1][2] * .30]; up = [-1] * len(N); far = [0.] * len(N); order = np.argsort(np.linalg.norm(tip[:, :2] - base[:2], axis=1)); order = order[np.sort(R.permutation(len(order))[:110 if K['lead'] > .75 else 65])]; bits = []
    if K.get('light'):                                   # first one limb to each part of the crown, then the twigs
        first = []
        for i in R.permutation(len(T)):
            if all(np.hypot(T[i, 0] - T[j, 0], T[i, 1] - T[j, 1]) > 38 for j in first): first.append(int(i))
        first.sort(key=lambda i: np.hypot(T[i, 0] - foot, T[i, 1] - y1)); order = first + [i for i in order if i not in first]
    for o in order:
        e = tip[o]; A = np.array(N); dist = np.linalg.norm(A - e, axis=1) + .35 * np.array(far) + 2.2 * np.maximum(0, A[:, 2] + (4 if K['lead'] > .9 and not K.get('light') else .75 * np.hypot(*(A - e)[:, :2].T) if K.get('light') else 20) - e[2]); k = int(np.argmin(dist)); a = A[k]; L = np.linalg.norm(e - a); m = (a + e) / 2 + R.normal(0, .07 * L, 3) + (0, 0, .07 * L); was = k
        for s in np.linspace(0, 1, 5)[1:]: w = (1 - s) ** 2 * a + 2 * s * (1 - s) * m + s * s * e; N.append(w); up.append(was); far.append(far[k] + s * L); was = len(N) - 1
        if L < (999 if K['lead'] > .75 else 60): bits.append((k, was))
    load = np.zeros(len(N)); load[[b for _, b in bits]] = 1
    for i in range(len(N) - 1, -1, -1):
        if up[i] >= 0: load[up[i]] += load[i]
    thick = np.minimum(K.get('limb', .25) * np.sqrt(load) + .10, r * .42)
    for k, b in bits:
        line = [b]
        while line[-1] != k: line.append(up[line[-1]])
        line = line[::-1]
        if K.get('light'):                               # no bare twigs in the air
            q = np.array([N[i] for i in line]); a, b = q[:, 0] - base[0] + foot, y1 - q[:, 2] * .866 - (q[:, 1] - base[1]) / 2
            if solid[np.clip(b, 0, len(solid) - 1).astype(int), np.clip(a, 0, solid.shape[1] - 1).astype(int)].mean() < .5: continue
        tube(g, np.array([N[i] for i in line]), np.array([min(thick[i], thick[line[1]]) for i in line]))
    # leaves: a flat spray around each twig, kept inside the outline and away from the edge of the picture
    area = {'oval': .30, 'oak': .42, 'lobed': .46, 'maple': .48}[K['leaf']] * K['size'] ** 2 * .55; n = int(K['cover'] * len(xs) / area); w = np.arange(n * 2) % len(T); off = R.normal(0, 1, (n * 2, 2)) * K['size'] * (.62, .42); x, y = T[w, 0] + off[:, 0], T[w, 1] + off[:, 1]; X, Y = np.clip(x.astype(int), 0, room.shape[1] - 1), np.clip(y.astype(int), 0, len(room) - 1); m = K['size'] * .55; ok = np.nonzero((room[Y, X] > least) & (y > top + m * (.6 if not K.get('light') else .3)) & (y > m) & (x > m) & (x < room.shape[1] - m) & (R.random(n * 2) > (1.15 * bare[Y, X] * (T[w, 2] < 8) if K.get('light') else 0)))[0][:n]; w, x, y = w[ok], x[ok], y[ok]; n = len(ok)
    P = place(x, y, T[w, 2] + R.normal(0, 3, n)); out = unit(P - (base + (0, 0, (y1 - (top + low) / 2) / .866))); nn = unit(out * .30 + np.array((-.05, -.40, .85)) + R.normal(0, .62, (n, 3))); d = unit(unit(off[ok] @ np.array([[1., 0, 0], [0, -.35, -.7]])) + out * .5 + R.normal(0, .45, (n, 3)) - (0, 0, .25)); front = -T[w, 2] / (.62 * half[np.clip(y.astype(int), 0, len(half) - 1)] + 2)
    twig = R.uniform(-.9, .9, len(T))[w]; tone = 1.40 + .95 * front + 1.0 * twig + R.normal(0, .85, n)
    if K.get('light'): tone = .2 + 2.2 * (shine[Y[ok], X[ok]] - lo) / (hi - lo) + .3 * front + .5 * twig + R.normal(0, .75, n)
    tone = np.clip(tone, 0, 2.99); a = tone.astype(int); f = (tone - a)[:, None]; blades(g, P - d * K['size'] * .4, nn, d, K['size'], (pal[a] * (1 - f) + pal[a + 1] * f) * R.uniform(.70, 1.30, (n, 1)))
    spots = []                                           # fruit or flowers in front of the leaves, with a distance between them
    for i in R.permutation(len(T)):
        x, y = T[i, 0] + R.uniform(-2, 2), T[i, 1] + R.uniform(0, 4)
        if 'fruit' in K and len(spots) < 24 and m < x < room.shape[1] - m and top + 5 < y < low and all((x - a) ** 2 + (y - b) ** 2 > (190 if len(spots) % 4 else 40) for a, b in spots): spots.append((x, y))
    return spots


def stamp(a, x, y, seed):
    """An orange (5 pixels) or a pink flower (6 pixels). They are so small that they are drawn in the picture, with the size and tone that they have in the original."""
    R = np.random.default_rng(seed); flower = K['fruit'] == 'flower'; ripe = R.random() > .2; r = R.uniform(2.1, 3.1) if flower else R.uniform(2.2, 2.6) if ripe else 1.9; x0, y0 = int(x) - 5, int(y) - 5; v = (np.arange(44) + .5) / 4 - .5; X, Y = np.meshgrid(v + x0 - x + .5, v + y0 - y + .5); d = np.hypot(X, Y) / r; w = np.arctan2(Y, X)
    if (a[max(0, y0 + 1):y0 + 9, max(0, x0 + 1):x0 + 9, 3] > 200).mean() < .45: return   # not in the air beside the leaves
    if flower:
        pale, rose = np.array((184, 158, 164.)), np.array((168, 106, 132.)); k = np.clip(.5 + 1.6 * (np.cos(5 * w + R.uniform(0, 6)) * d + .75 * d - R.uniform(.35, 1.05)), 0, 1)[..., None]; C = pale * (1 - k) + rose * k; inside = d < .92 + .12 * np.cos(5 * w)
        if R.random() < .5: u = R.uniform(-1.2, 1.2, 2); C = np.where((np.hypot(X - u[0], Y - u[1]) < .55)[..., None], (128, 165, 72), C)
    else:
        k = np.clip(.55 * d ** 2 + .28 * (Y + X * .4) / r, 0, 1)[..., None]; C = np.array((178, 112, 68.) if ripe else (172, 164, 92.)) * (1 - k) + np.array((116, 70, 40.) if ripe else (118, 104, 52.)) * k; inside = d < 1
    al = inside.reshape(11, 4, 11, 4).mean((1, 3)); C = (C * inside[..., None]).reshape(11, 4, 11, 4, 3).sum((1, 3)) / np.maximum(inside.reshape(11, 4, 11, 4).sum((1, 3)), 1)[..., None] * R.uniform(.92, 1.04)
    for j in range(11):
        for i in range(11):
            yy, xx = y0 + j, x0 + i
            if al[j, i] > .15 and 0 <= yy < a.shape[0] and 0 <= xx < a.shape[1]: q = 1. if al[j, i] > .8 else al[j, i]; base = a[yy, xx, :3] if a[yy, xx, 3] > 120 else C[j, i] * .75; a[yy, xx, :3] = base * (1 - q) + C[j, i] * q; a[yy, xx, 3] = max(a[yy, xx, 3], 255 if q > .45 else 0)


def tube(g, P, r, col=BARK):
    T = unit(np.gradient(P, axis=0)); a = unit(np.cross(T, (.31, .83, .46))); b = np.cross(a, T); w = np.linspace(0, TAU, 6, endpoint=False); V = P[:, None] + np.asarray(r)[:, None, None] * (np.cos(w)[None, :, None] * a[:, None] + np.sin(w)[None, :, None] * b[:, None])
    g.add('bark', V, [(i * 6 + j, i * 6 + (j + 1) % 6, (i + 1) * 6 + (j + 1) % 6, (i + 1) * 6 + j) for i in range(len(P) - 1) for j in range(6)], col, True, True)


def kinds(c):
    """Leaf pixels and wood pixels, by colour."""
    return (c[..., 0] > c[..., 1] * 1.45 + 4) if K.get('red') else (c[..., 1] > c[..., 0] + 2)


def shades(c, lift=1.):
    """Four mean colours of the leaves, from dark to light, in light values."""
    lum = c.mean(1); q = np.percentile(lum, (0, 30, 60, 85, 100)); return (np.clip(np.array([c[(lum >= a) & (lum <= b)].mean(0) for a, b in zip(q, q[1:])]) * lift, 2, 250) / 255) ** 2.2 * 1.5


def pick(pal, tone):
    tone = np.clip(tone, 0, 2.99); a = tone.astype(int); f = (tone - a)[:, None]; return pal[a] * (1 - f) + pal[a + 1] * f


def stem(im, solid):
    """Where the trunk stands and how wide it is: the lowest rows with a wide run of wood. Leaves can hang lower than that."""
    wood = solid & ~kinds(im[..., :3]) if K.get('red') or K.get('light') or 'pad' in K else solid; best = []
    for y in range(len(wood) - 1, len(wood) // 2, -1):
        e = np.diff(np.concatenate([[0], wood[y].astype(int), [0]])); a, b = np.nonzero(e == 1)[0], np.nonzero(e == -1)[0]
        if len(a) and (b - a).max() >= (9 if 'pad' not in K else 3): k = np.argmax(b - a); best.append((y, (a[k] + b[k]) / 2, b[k] - a[k]))
        if len(best) == 30: break
    best = np.array(best); return float(np.median(best[4:, 1])), float(best[0, 0]), float(np.percentile(best[8:, 2], 40)) / 2


def maple(g, im, solid, foot, y1, r, base):
    """A maple with flat layers of leaves and air between them. From the picture come only numbers: where the layers are (blurred), how light they are (blurred) and four colours."""
    R = build3d.RNG; c = im[..., :3]; red = solid & kinds(c); room = blur(red.astype(float), 3); lum = blur(c.mean(-1) * red, 4) / np.maximum(blur(red.astype(float), 4), .05); ys, xs = np.nonzero(room > .42); pal = shades(c[red]); pal[0] *= .55; lo, hi = np.percentile(lum[ys, xs], (4, 96)); top = np.percentile(ys, .5)
    # depth: a crown is round, seen from the front; a layer that hangs lower than the foot of the tree must be in front of it
    mid, wide = xs.mean(), (np.percentile(xs, 98) - np.percentile(xs, 2)) / 2
    def back(x, y, u): b = u * .55 * wide * np.sqrt(np.clip(1 - ((x - mid) / wide) ** 2, .04, 1)); return np.minimum(b, 2 * (y1 - y) - 40)
    def place(x, y, b): return np.stack([base[0] + x - foot, base[1] + b, np.maximum((y1 - y - b / 2) / .866, 4)], -1)
    def spread(gap, n=9000):
        L = []
        for i in R.permutation(len(xs))[:n]:
            if all((xs[i] - a) ** 2 + (1.7 * (ys[i] - b)) ** 2 > gap * gap for a, b in L): L.append((xs[i], ys[i]))
        return np.array(L, float)
    # one depth for each layer, so that a layer stays flat
    pads = spread(K.get('pad', 44)); deep = back(pads[:, 0], pads[:, 1], R.uniform(-1, .75, len(pads))); near = lambda x, y: np.argmin((x[:, None] - pads[:, 0]) ** 2 + 3 * (y[:, None] - pads[:, 1]) ** 2, 1)
    T = spread(9.5 if 'pad' not in K else 6); w = near(T[:, 0], T[:, 1]); tb = np.minimum(deep[w] + 1.2 * (pads[w, 1] - T[:, 1]), 2 * (y1 - T[:, 1]) - 36); tip = place(T[:, 0], T[:, 1] - 2, tb)
    # wood: a crooked trunk, a limb to each layer, then twigs
    H = (y1 - top) / .866; lean = np.array([(mid - foot) * .35, 0, H * (.66 if 'pad' not in K else .95)]); u = np.linspace(0, 1, 18)[:, None]; wood = base + lean * np.concatenate([u ** 1.2, u, u], 1); wood[2:, 0] += 3.0 * np.sin(5 * u[2:, 0] + R.uniform(0, 6)) + R.normal(0, .5, 16); tube(g, wood, r * (1.05 + .22 * np.exp(-u[:, 0] * 22) - .80 * u[:, 0] ** .8)); roots(g, base, r * .80)
    N = list(wood); up = [-1] + list(range(len(wood) - 1)); far = [0.] * len(N); bits = []; load = {}
    def grow(e, bow, lift, steps=7):
        A = np.array(N); L = np.linalg.norm(A - e, axis=1); cost = L + .30 * np.array(far) + 1.6 * np.maximum(0, A[:, 2] + lift - e[2]) + 900 * (A[:, 2] < base[2] + H * (.16 if 'pad' not in K else .42)); k = int(np.argmin(cost)); a = A[k]; L = L[k]; m = (a + e) / 2 + R.normal(0, .06 * L, 3) + (0, 0, bow * L); was, line = k, [k]
        for t in np.linspace(0, 1, steps)[1:]: N.append((1 - t) ** 2 * a + 2 * t * (1 - t) * m + t * t * e + (R.normal(0, .012 * L, 3) if t < 1 else 0)); up.append(was); far.append(far[k] + t * L); was = len(N) - 1; line.append(was)
        bits.append(line)
    for i in np.argsort(np.hypot(pads[:, 0] - foot, .6 * (pads[:, 1] - y1))): grow(place(pads[i, 0], pads[i, 1] + 1, deep[i]) - (0, 0, 3), .20, 44 if 'pad' not in K else 8, 9)
    for i in R.permutation(len(T))[:150]: grow(tip[i], .05, 2)
    n = np.zeros(len(N)); n[[l[-1] for l in bits]] = 1
    for i in range(len(N) - 1, 0, -1): n[up[i]] += n[i]
    for l in bits: q = np.minimum(.42 * np.sqrt(n[l]) + .16, r * .58); q[0] = q[1]; tube(g, np.array([N[i] for i in l]), q)
    # leaves: flat in the layer, the points hang outward and down at its lower edge
    S = K['size']; m = S * .55; n = int(K['cover'] * len(xs) / (.20 * S * S)); i = R.integers(0, len(xs), n * 2); x, y = xs[i] + R.uniform(0, 1, n * 2), ys[i] + R.uniform(0, 1, n * 2); ok = np.nonzero((y > m * .7) & (x > m * .8) & (x < room.shape[1] - m * .8))[0][:n]; x, y = x[ok], y[ok]; n = len(ok); w = near(x, y); X, Y = x.astype(int), y.astype(int)
    b = np.minimum(deep[w] + 1.2 * (pads[w, 1] - y) + R.normal(0, 3, n), 2 * (y1 - y) - 30); P = place(x, y, b); side = np.sign(x - pads[w, 0]) * np.clip(np.abs(x - pads[w, 0]) / 24, 0, 1); d = unit(np.stack([side, np.full(n, -.55), np.full(n, -.45)], -1) + R.normal(0, .50, (n, 3))); nn = unit(np.array((-.10, -.24, 1.)) + R.normal(0, .22, (n, 3)))
    blades(g, P - d * S * .35, nn, d, S, pick(pal, 3.0 * (lum[Y, X] - lo) / (hi - lo) + R.normal(0, .55, n)) * R.uniform(.80, 1.20, (n, 1)))


def fir(g, im, solid, foot, y1, r, base):
    """An open fir: rings of brown branches with side twigs, thin needles, a bare foot and a bare top. From the picture come only numbers: the width at each height and four colours."""
    R = build3d.RNG; c = im[..., :3]; pal = shades(c[solid & kinds(c)]); pal = np.clip(pal.mean(1, keepdims=True) + 1.35 * (pal - pal.mean(1, keepdims=True)), .001, 1) * np.array(((.75, .75, .75), (.90, .98, .94), (.95, 1.15, 1.08), (1.25, 1.80, 1.60))); ys, xs = np.nonzero((im[..., 3] > 70) & (c.max(-1) > 26)); top = np.percentile(ys, .02); H = (y1 - top) / .866; reach = np.zeros((2, 60))
    for k in range(60):                                  # how far the branches go to the left and to the right
        x = xs[np.abs(ys - (y1 - (k + .5) / 60 * (y1 - top))) < 6] - foot; reach[:, k] = (max(3, -np.percentile(x, .6)), max(3, np.percentile(x, 99.4))) if len(x) else 3
    low = .30; TRUNK, TWIG = (.026, .015, .009), (.075, .056, .036); wide = lambda z, s: float(np.interp(z / H * 60 - .5, np.arange(60), reach[s])); u = np.linspace(0, 1, 26); wood = base + np.stack([1.2 * np.sin(4 * u + R.uniform(0, 6)) * u, 0 * u, H * u], -1); tube(g, wood, np.maximum(r * (1.0 + .22 * np.exp(-u * 30) - .97 * u ** .80), .7), TRUNK); roots(g, base, r * .90); P, D, C = [], [], []
    def needles(a, b, n, tone, full=1.):                 # needles on both sides of the twig a-b; they point forward and hang a little
        t = R.uniform(.12, 1.02, n)[:, None]; d = unit(b - a); s = unit(np.cross(d, (0, 0, 1.))); q = np.where(R.random(n) < .5, 1, -1)[:, None]; P.append(a + (b - a) * t); D.append(unit(d * .95 + s * q * R.uniform(.25, .75, (n, 1)) + np.stack([0 * t[:, 0], 0 * t[:, 0], R.uniform(-.55, .15, n)], -1))); C.append(tone + R.normal(0, .95, n) + .7 * t[:, 0])
    z = H * low
    while z < H * .94:
        f = (H - z) / (H * (1 - low)); turn = R.uniform(0, TAU); m = 7 if f > .25 else 5
        for k in range(m):
            if R.random() < .06: continue                # lost branches
            w = turn + TAU * k / m + R.uniform(-.25, .25); l = (wide(z, int(math.cos(w) > 0)) + 3); l = min(l, 6 + 225 * f ** 1.2) * R.uniform(.86, 1.10); rise = l * ((.62 if f > .13 else 1.05) * (1 - f) ** 2.2 - (.16 + .10 * max(0, -math.sin(w))) * f + R.uniform(-.06, .06)); d = np.array([math.cos(w), math.sin(w), 0.]); a = base + (0, 0, z); t = np.linspace(0, 1, 8)[:, None]; B = a + d * l * t + np.array([0, 0, 1.]) * (rise * t + l * .10 * np.sin(math.pi * t)) + R.normal(0, .010 * l, (8, 3)) * t
            tube(g, B, (.55 + r * .085 * f) * (1 - .62 * t[:, 0]), TWIG); front = -math.sin(w); at = lambda q: np.array([np.interp(q, t[:, 0], B[:, i]) for i in range(3)]); tone = 1.15 + .50 * front + R.normal(0, .45); s = np.array([-d[1], d[0], 0.])
            if f < .13: needles(at(.2), at(.95), 5, tone); continue     # the top is almost bare
            for q in np.arange(.20 + .06 * R.random(), .98, 6.4 / l):  # side twigs, long in the middle of the branch
                for e in (-1, 1):
                    if R.random() < .10: continue
                    o = at(q); v = l * (.30 * math.sin(math.pi * min(1, .25 + .75 * q)) + .06) * R.uniform(.7, 1.15); b = o + v * unit(d * .85 + s * e * .75 - np.array([0, 0, R.uniform(.12, .42)])); needles(o, b, int(v * .50) + 2, tone)
                    if v > 7: tube(g, np.stack([o, (o + b) / 2 + (0, 0, .4), b]), np.array((.40, .32, .18)), TWIG)
            needles(at(.55), at(1.), int(l * .20) + 3, tone + .3)
        z += H * .025 + 2.6 * f + R.uniform(0, 1.8)
    P, D, C = map(np.concatenate, (P, D, C)); n = len(P); l = K['size'] * R.uniform(.65, 1.25, (n, 1)); s = unit(np.cross(D, R.normal(0, 1, (n, 3)) + (0, -.6, .6))) * .42; V = np.stack([P - s * .5, P + s * .5, P + D * l * .6 + s, P + D * l, P + D * l * .6 - s], 1).reshape(-1, 3); i = np.arange(n)[:, None] * 5
    g.add('leaf', V, (i + np.arange(5)).tolist(), np.repeat(pick(pal, C) * R.uniform(.75, 1.25, (n, 1)), 5, 0), False, True)


if K.get('light'): MAT['bark'] = material('bark', 1, .5, .9, 2.2, moss=.15, dirt=.6, streak=.5)
OWN = maple if 'feng-shu' in RID or RID == 'xiang-shu-4' else fir if 'shan-shu' in RID else None
if OWN:                                                   # the foot of these trees is dark bark, without the dust of the other trees
    foot_mix = next(n for n in MAT['bark'].node_tree.nodes if n.type == 'BSDF_PRINCIPLED').inputs['Base Color'].links[0].from_node; foot_mix.inputs[7].default_value = (.020, .013, .008, 1)


def fallen(tree, w, h, foot, dark):
    """The shadow on the ground as a picture of its own: the outline of our tree, laid down to the upper right. foot: the foot of the tree in the picture."""
    s = 3; y, x = (np.mgrid[0:h * s, 0:w * s] + .5) / s; ax, ay, bx, by = .85, .30, .36, -.45; X, Y = x - 86, y - 174.5; d = ax * by - bx * ay; i, j = (foot[0] + (X * by - Y * bx) / d).astype(int), (foot[1] - (Y * ax - X * ay) / d).astype(int)
    ok = (i >= 0) & (j >= 0) & (i < tree.shape[1]) & (j < tree.shape[0]); a = np.zeros(x.shape); a[ok] = tree[j[ok], i[ok]] > 150; a = blur(a.reshape(h, s, w, s).mean((1, 3)), 2); edge = np.minimum.reduce([x, y, w - x, h - y]).reshape(h, s, w, s).mean((1, 3)); return np.concatenate([np.zeros((h, w, 3)), (a * np.clip(edge / 4, 0, 1) * dark * .9)[..., None]], -1)


def main():
    src = A['load'](A['original'](A['res'](RID))); W, H = src['size']; cx0, cy0 = src['ref']; setup(W, H, SAMPLES)
    sun = [o for o in SC.objects if o.type == 'LIGHT'][0]; sun.data.angle = math.radians(9); sun.rotation_euler = Vector((-.20, -.58, 1) if 'shan-shu' not in RID else (-.22, -.36, 1)).to_track_quat('Z', 'Y').to_euler()
    bpy.ops.mesh.primitive_plane_add(size=6000); ground = bpy.context.object; ground.is_shadow_catcher = True; ims, want, got, shade, fruit, flat = {}, [], [], [], {}, []
    for f in range(src['n']):
        w, h, ox, oy, px = src['frame'](f); ox += cx0; oy += cy0; im = np.array([p or (0, 0, 0, 0) for p in px], float).reshape(h, w, 4); solid = im[..., 3] > 200; want.append(im[solid][:, :3]); shade.append(im[..., 3][(im[..., 3] > 20) & ~solid & ((im[..., :3].max(-1) < 26) | (OWN is not fir and not K.get('light')))])
        if not solid.any(): flat.append((f, w, h, ox, oy, np.percentile(im[..., 3][im[..., 3] > 20], 75))); continue
        if ONLY and f not in ONLY: continue
        ys, xs = np.nonzero(solid); y1 = np.percentile(ys, 99.9); foot = xs[ys > y1 - 5].mean()
        build3d.RNG = np.random.default_rng([f, *RID.encode()]); ORG[:] = [0, 0]; GROUPS.clear(); g = Batch('all')
        thick = 0
        if OWN or K.get('light'): foot, y1, thick = stem(im, solid)
        base = np.array([ox + foot, -2 * (oy + y1 - 2), 0.]); spots = OWN(g, im, solid, foot, y1, thick, base) if OWN else grown(g, im, solid, foot, y1, base, thick); fruit[f] = [(ox + x, oy + y) for x, y in spots or ()]; g.out()
        a = shot(f'{RID}-{f}', W, H, sharp=.6, grain=.03); yy, xx = np.mgrid[0:H, 0:W] + .5; edge = np.minimum.reduce([(W - xx) / 40, (yy - oy) / 10, (H - yy) / 14, (xx - ox) / 14])
        dark = (a[..., :3].max(-1) < 8) & ((a[..., 3] < 250) | (not K.get('light'))); a[..., 3] = np.where(dark, np.clip(a[..., 3] - 34, 0, 255) * np.clip(edge, 0, 1) * 1, a[..., 3]); a[:oy] = 0; a[:, :ox] = 0; ims[f] = a; got.append(a[(a[..., 3] > 200) & ~dark][:, :3])
        for o in [o for o in SC.objects if o.type == 'MESH' and o is not ground]: me = o.data; bpy.data.objects.remove(o); bpy.data.meshes.remove(me)
    if sum(map(len, shade)) < .2 * sum(map(len, want)):    # the original has no shadow of its own
        for a in ims.values(): a[..., 3] = np.where((a[..., :3].max(-1) < 8) & (a[..., 3] < 254), 0, a[..., 3])
    old = np.percentile(np.concatenate(shade), 75); new = np.concatenate([a[..., 3][(a[..., 3] > 12) & (a[..., :3].max(-1) < 8)] for a in ims.values()]); new = max(1, np.percentile(new, 75)) if len(new) else 1   # the shadow gets the strength of the original
    for a in ims.values(): dark = (a[..., :3].max(-1) < 8) & (a[..., 3] < 254); a[..., 3] = np.where(dark, np.minimum(a[..., 3] * old / new, 175), a[..., 3])
    want, got = np.concatenate(want), np.concatenate(got); lw, lg = want.mean(0), got.mean(0); gam = np.clip((want.std() / want.mean()) / (got.std() / got.mean()), 1.0, 1.6)   # the same mean colour and a similar contrast
    adj = lambda x: 255 * (np.clip(x, 0, 255) / 255) ** gam
    k = lw / adj(got).mean(0); print('TONE', RID, 'old', lw.round(), 'raw', lg.round(), 'gamma', round(float(gam), 2), 'gain', k.round(2))
    if OWN or K.get('light'):                             # leaves and wood each get the mean colour and the contrast that they have in the original
        for part in (True, False):
            sel = lambda x: x[kinds(x) == part]; w0, g0 = sel(want), sel(got); gm = float(np.clip((w0.mean(1).std() / w0.mean()) / (g0.mean(1).std() / g0.mean()), .8, 1.7)); fix = lambda x: 255 * (np.clip(x, 0, 255) / 255) ** gm; kk = w0.mean(0) / fix(g0).mean(0); print('PART', 'leaf' if part else 'wood', w0.mean(0).round(), g0.mean(0).round(), round(gm, 2), kk.round(2), len(w0) / len(want), len(g0) / len(got))
            for f, a in ims.items(): m = kinds(a[..., :3]) == part; m &= a[..., :3].max(-1) >= 8; v = fix(a[..., :3][m]) * kk * (.7 if 'pad' in K and not part else 1); v = v if part or OWN is not fir else .35 * v + .65 * v.mean(1, keepdims=True) * np.array((1.08, 1.07, .85)); a[..., :3][m] = np.clip(v, 0, 255)   # the sky makes dark bark blue
        for f, a in ims.items(): save(RID, f, a, W, H)
        for f, w, h, ox, oy, dark in flat: a = np.zeros((H, W, 4)); a[oy:oy + h, ox:ox + w] = fallen(ims[max(ims)][..., 3], w, h, (cx0, cy0), dark); save(RID, f, a, W, H)
        return
    for f, a in ims.items():                              # the colour correction is for the leaves; wood gets only the brightness, a little warmer
        leaf = np.clip((a[..., 1:2] - a[..., :1]) / 22, 0, 1); a[..., :3] = np.clip(adj(a[..., :3]) * (k * leaf + k.mean() * .68 * np.array((1.06, .98, .88)) * (1 - leaf)), 0, 255)
        for n, (x, y) in enumerate(fruit[f]): stamp(a, x, y, [f, n])
        save(RID, f, a, W, H)


main()
