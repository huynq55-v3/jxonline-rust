"""Shop flags and lanterns on posts of Chu Tiên Trấn that move in the wind, as own models. No pixel of the original art is used.
From the original files come only where the parts stand on the picture, how far they swing, the size of the frames, and the mean colour and contrast.
All frames are rendered at the same place, and only the moving parts change, so the post keeps still.
  blender -b --factory-startup --python-exit-code 1 -P deng-long.py -- OUT_FOLDER RESOURCE_ID [samples]"""
import sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'lib')); sys.path.insert(0, str(Path(__file__).resolve().parent))
import build3d
from props import *

S = Sheet(); RID = S.rid; NF = len(S.fr); X0, Y0 = min(f[2] for f in S.fr), min(f[3] for f in S.fr); W, H = max(f[2] + f[0] for f in S.fr) - X0, max(f[3] + f[1] for f in S.fr) - Y0; PAD = 16; rgb = lambda *c: np.array(c, float); circle = np.linspace(0, TAU, 33)
MAT.update(silk=material('silk', .5, .12, .10, .1, dirt=.45)); RED, DARKW, MOSS, ROPE = rgb(.36, .040, .044), rgb(.060, .034, .020), rgb(.140, .134, .108), rgb(.36, .17, .05); FOOT = H - 6.
f = lambda x, y, d=0.: at(PAD + np.asarray(x, float), PAD + np.asarray(y, float), (FOOT - np.asarray(y, float)) / .8660254 + d)      # a point of the picture above the foot of the post; d: nearer to the viewer
post = lambda g, a, b, r, col, **q: bar(g, f(*a), f(*b), r, col, **{**dict(bend=.06), **q, 'grain': .45 * q.get('grain', 1.3)})


def glyph(ch):                                          # a character as flat triangles, 1 high, around (0, 0)
    p = next((p for p in ('/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc', '/System/Library/Fonts/Supplemental/Songti.ttc', 'C:/Windows/Fonts/simkai.ttf') if Path(p).exists()), None); c = bpy.data.curves.new('t', 'FONT'); c.body, c.size, c.offset, c.fill_mode = ch, 1., 0., 'FRONT'
    if p: c.font = bpy.data.fonts.load(p, check_existing=True)
    o = bpy.data.objects.new('t', c); SC.collection.objects.link(o); bpy.context.view_layer.update(); me = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); V = np.array([v.co[:2] for v in me.vertices]); F = [tuple(q.vertices) for q in me.polygons]; bpy.data.objects.remove(o); V -= (V.max(0) + V.min(0)) / 2; return V / (V[:, 1].max() - V[:, 1].min()), F


GL = {}


def write(g, ch, put, col, mat='cloth'):                        # put(x, y): from the square of the character to the world
    V, F = GL.setdefault(ch, None) or GL.update({ch: glyph(ch)}) or GL[ch]; g.add(mat, np.array([put(x, y) for x, y in V]), F, col, False, True)


def flag(g, TL, TR, BR, BL, paint, holes=None, wind=1.6, ph=0., n=(90, 110), mat='silk'):
    """A hanging cloth between four corners on the picture. paint(u, v) gives the colour, holes(u, v) is true where there is no cloth. Gives the function (u, v) -> world."""
    TL, TR, BR, BL = (np.asarray(q, float) for q in (TL, TR, BR, BL))
    def P(u, v, d=0.):
        u, v = np.asarray(u, float), np.asarray(v, float); q = (TL * (1 - u)[..., None] + TR * u[..., None]) * (1 - v)[..., None] + (BL * (1 - u)[..., None] + BR * u[..., None]) * v[..., None]; w = np.sin(u * 7.5 + v * 3 - ph) * .8 + .5 * np.sin(u * 15 - v * 2 - ph + 1); return f(q[..., 0] + .25 * wind * v * np.sin(v * 5 - ph), q[..., 1] + .12 * wind * v * w, 6 + .45 * wind * (.3 + .9 * v) * w + d)
    u, v = np.meshgrid(np.linspace(0, 1, n[0]), np.linspace(0, 1, n[1])); k = lumps(np.stack([u * 7, v * 7, 0 * u + 3], -1), 1, 41); t = lumps(np.stack([u * 60, v * 3, 0 * u], -1), 1, 42); C = paint(u, v) * (.55 + .55 * k + .35 * t)[..., None]; keep = np.ones(u.shape, bool) if holes is None else ~holes(u, v); m = n[0]
    F = [(i * m + j, (i + 1) * m + j, (i + 1) * m + j + 1, i * m + j + 1) for i in range(n[1] - 1) for j in range(m - 1) if keep[i, j] and keep[i + 1, j + 1]]; X = P(u, v); g.add(mat, np.concatenate([X.reshape(-1, 3), P(u, v, -.8).reshape(-1, 3)]), F + [tuple(q + m * n[1] for q in s[::-1]) for s in F], np.concatenate([C.reshape(-1, 3)] * 2), True, True); return P


mixc = lambda a, b, k: a * (1 - np.asarray(k, float)[..., None]) + b * np.asarray(k, float)[..., None]


def lantern(g, x, y, rx, ry, col=RED, rib=rgb(.55, .36, .22), turn=0., tilt=0., gold=False):       # a round lantern of silk on ribs
    c = f(x, y); hz = math.sqrt(ry * ry - rx * rx / 4) / .866; T = unit(rgb(math.sin(tilt), 0, math.cos(tilt))); a = unit(rgb(math.cos(tilt), 0, -math.sin(tilt))); b = rgb(0, 1., 0); t = np.linspace(-1, 1, 44); prof = np.sqrt(np.clip(1 - np.abs(t) ** 2.3 * .93, 0, 1)); K = [(c + T * hz * q, a * rx * r, b * rx * r) for q, r in zip(t, prof)]
    def rel(u, v, P): i = u * 10 + turn; e = np.minimum(i % 1, 1 - i % 1); k = lumps(np.stack([np.cos(u * TAU) * 3, np.sin(u * TAU) * 3, v * 5 + x], -1), 1, 5); return .30 * smooth(e, 0, .4) + .12 * (k - .5), (.75 + .5 * k) * (.88 + .12 * smooth(e, 0, .2)) * (.8 + .35 * np.sin(v * math.pi))
    skin(g, 'silk', K, col, rel, (112, 60))
    for i in range(10):                                         # the ribs
        A = (i - turn) / 10 * TAU; Q = [k0 + (k1 * math.cos(A) + k2 * math.sin(A)) * 1.004 for k0, k1, k2 in K[2:-2]]; g_tube(g, 'cord', np.array(Q), .34 if not gold else .42, rib * (1 if i % 2 else .8), 5)
    for s in (-1, 1): q = c + T * hz * s * .97; pot(g, q - rgb(0, 0, 1.2), [(rx * .33, 0), (rx * .36, 1.2), (rx * .34, 2.4), (rx * .2, 2.7), (.1, 2.7)], rgb(.15, .075, .04), 'timber', None, (30, 14))


def tassel(g, x, y0, x1, y1, col=rgb(.46, .30, .03), r=1.):     # threads that hang down
    A = f(x, y0); B = f(x1, y1); hull(g, A, (r * 1.4, r * 1.4, r * 1.5), rgb(.06, .04, .03), 'cord'); m = 26; a = R_.uniform(0, TAU, m); w = np.stack([np.cos(a), np.sin(a), 0 * a], -1) * r; blades(g, A + w * .4, B + w - A, np.linalg.norm(B - A) * R_.uniform(.8, 1.05, m), .7, col * R_.uniform(.6, 1.4, (m, 1)), 0, mat='cord', n=4)


def hook(g, x, y0, y1): line(g, [f(x, y0), f(x, y1)], .55, rgb(.035, .05, .055), 'iron', 6, 5); hull(g, f(x, y0), (1.5, 1.2, 1.5), rgb(.035, .05, .055), 'iron', (14, 10))
def ties(g, x, y, r, col=ROPE, T=(0, 0, 1), n=4): tie(g, f(x, y), T, r + .4, col, n, .55)
def board(g, a, b, c, d, col, count=1, thick=1.6, way=0, dz=0.):      # planks over four corners of the picture; a-b is the upper edge
    P = [np.asarray(f(q[0], q[1], (q[2] if len(q) > 2 else 0) + dz)) for q in (a, b, c, d)]; g_ = lambda s, t: P[0] * (1 - s) * (1 - t) + P[1] * s * (1 - t) + P[2] * s * t + P[3] * (1 - s) * t; L = np.linalg.norm(P[1] - P[0]) if way == 0 else np.linalg.norm(P[3] - P[0]); n = unit(np.cross(P[1] - P[0], P[3] - P[0]))
    for i in range(count): t = (i + .5) / count; q = (g_(t, 0), g_(t, 1)) if way == 0 else (g_(0, t), g_(1, t)); bar(g, *q, (L / count / 2 * 1.08, thick / 2), col[i % len(col)] * R_.uniform(.8, 1.2), pw=.25, bend=.12, grain=1.5, ref=n if abs(n[2]) > .1 else (0, 1, .3))
def stone_foot(g, x, y, w, tall, col, top=.8): bar(g, f(x, y), f(x, y - tall), (w, w), col, pw=.3, bend=.12, taper=top, grain=2.2, ref=(1, 1, 0), nu=44, step=.8)


SWING = lambda k, A, lag=0.: -A * math.sin(TAU * k / NF - lag)


def lanterns_on_post(k, g, x, ys, A, rx, ry, tail, top):
    dx = [SWING(k, a, .15 * i) for i, a in enumerate(A)]; X = [x + d for d in dx]; prev = (x, top)
    for i, y in enumerate(ys): hook(g, (prev[0] + X[i]) / 2, prev[1], y - ry); lantern(g, X[i], y, rx, ry, RED * (1 + .08 * (i - 1)), rgb(.52, .27, .22), .3 + i * .37 + .10 * math.sin(TAU * k / NF), (X[i] - prev[0]) * -.02); prev = (X[i], y + ry)
    x1 = x + SWING(k, A[-1] * 1.5, .5); tassel(g, X[-1], ys[-1] + ry + 1.5, x1, tail)


def scene(k, g, still):
    """Draws the still parts (k is None) or the moving parts of frame k."""
    s = (lambda A, lag=0.: SWING(k, A, lag)) if k is not None else None; ph = TAU * (k or 0) / NF
    if RID == 'city-moc-017':
        if not still: return lanterns_on_post(k, g, 24.4, (50.5, 80, 109.5), (.5, 1.1, 1.9), 10.4, 11.6, 136, 31)
        post(g, (41.5, 215), (41.5, 16), 1.9, DARKW); post(g, (14, 34), (47, 18), 1.7, DARKW * 1.2); post(g, (27, 21), (48, 43.5), 1.6, DARKW * 1.1); post(g, (27, 4), (55, 19), 1.4, MOSS * .9); post(g, (39, 18), (56, 28.5), 1.4, MOSS * .9)
        a, b = np.meshgrid(np.linspace(0, 1, 60), np.linspace(0, 1, 26)); X = 1 + 44 * a + 14.5 * b; Y = 13 - 12 * a + 7.5 * b + 5.5 * np.sin(a * math.pi) * 1. - 0 * b; w = lumps(np.stack([a * 2, b * 14, 0 * a], -1), 1, 5); P = f(X, Y, 14.) ; C = rgb(.105, .046, .020) * (.4 + 1.1 * w)[..., None]; F = [(i * 60 + j, (i + 1) * 60 + j, (i + 1) * 60 + j + 1, i * 60 + j + 1) for i in range(25) for j in range(59)]; g.add('timber', (P + rgb(0, 0, 1) * (w - .5)[..., None]).reshape(-1, 3), F, C.reshape(-1, 3), True, True)
        line(g, [f(X[-1, j], Y[-1, j] + .4, 14) for j in range(0, 60, 6)] + [f(X[-1, -1], Y[-1, -1] + .4, 14)], .95, rgb(.15, .062, .026), 'timber', 7, 40); line(g, [f(1, 13, 14), f(15.5, 20.5, 14)], .8, rgb(.17, .07, .03), 'timber', 7)
        for y in (45, 114): ties(g, 41.5, y, 2)
        for a, b in (((25, 166), (59.5, 183)), ((25, 192), (59.5, 209))): post(g, a, b, 1.4, MOSS * 1.0)
        post(g, (32.5, 211), (32.5, 156), 2.2, MOSS * .75, grain=2.); post(g, (51.5, 220), (51.5, 165), 2.2, MOSS * .75, grain=2.); [ties(g, 41.3, y, 2.3, rgb(.34, .21, .07), (.5, .4, 1), 3) or ties(g, 41.3, y, 2.3, ROPE, (-.6, .4, 1), 2) for y in (174, 200)]
    elif RID == 'city-moc-018':
        if not still: return lanterns_on_post(k, g, 36.8, (56, 84.5, 113), (.9, 2.5, 4.4), 13.2, 12.3, 141, 38)
        post(g, (19, 231), (19, 17), 1.9, DARKW); post(g, (4, 30), (24, 20), 1.6, MOSS); post(g, (12, 47), (38, 28), 1.8, rgb(.115, .10, .095)); post(g, (6, 27), (36, 42), 1.3, MOSS * 1.1); post(g, (10, 22), (34, 34), 1.2, MOSS)
        board(g, (16, 13), (43, 1), (59, 32), (38, 42), [rgb(.075, .080, .058), rgb(.040, .040, .034), rgb(.155, .125, .135), rgb(.050, .050, .038), rgb(.160, .130, .135), rgb(.060, .062, .045)], 6, 1.8, 0, 20); post(g, (14, 14), (44, 1), 1.5, rgb(.055, .055, .042), pw=.4); board(g, (20, 14), (22, 17), (4, 29), (1, 26), [rgb(.21, .068, .024)], 1, 1.4, 1, 14); board(g, (19, 15), (24, 13.5), (42, 42), (37, 45), [rgb(.21, .068, .024)], 1, 1.6, 0, 26)
        for y in (50, 84, 121): ties(g, 19, y, 2)
        for a, b in (((2, 203), (38, 184)), ((2, 225), (38, 206))): post(g, a, b, 1.4, rgb(.14, .115, .105))
        for x, y in ((8, 238), (29.5, 228)): stone_foot(g, x, y - 3, 4.2, 47, rgb(.155, .115, .115), .98); hull(g, f(x, y - 50.5, 4), (3.6, 3.6, 1.6), rgb(.46, .32, .29), 'rock', rough=.6)
        for x, y in ((4, 201), (4, 223), (26.5, 190), (26.5, 212)): post(g, (x - 2, y + 1), (x + 2, y - 1), 1.5, rgb(.03, .035, .10))
        for y in (194, 217): ties(g, 19, y, 2.4, ROPE, (.3, .2, 1), 4)
    elif RID == 'city-moc-021':
        if not still: return lanterns_on_post(k, g, 23.4, (57, 83.5, 110), (.45, .85, 1.7), 12.6, 11.8, 137, 41)
        post(g, (41.5, 221), (41.5, 18), 2.1, DARKW); post(g, (28, 43), (59, 27), 1.7, DARKW * 1.1); post(g, (38, 18), (48, 46), 1.8, DARKW); post(g, (30, 38), (52, 22), 1.3, MOSS * .7)
        board(g, (15, 7), (42, 18), (25, 43), (0, 32), [rgb(.20, .165, .125), rgb(.135, .110, .082), rgb(.24, .20, .155)], 11, 1.6, 0, 18); board(g, (42, 14), (46, 13), (62, 27), (58, 29), [rgb(.07, .06, .045)], 1, 1.6, 0, 12); board(g, (19.5, .5), (46, 13), (41, 19), (14, 7), [rgb(.27, .115, .055)], 1, 1.8, 1, 24)
        for y in (48, 83, 119): ties(g, 41.5, y, 2.2)
        for a, b in (((23, 174), (60, 192)), ((23, 197), (60, 215))): post(g, a, b, 1.4, MOSS * .9)
        for x, y in ((31, 218), (52.5, 228)): stone_foot(g, x, y - 3, 4.2, 46, rgb(.105, .125, .090), .98); hull(g, f(x, y - 49.5, 4), (3.4, 3.4, 1.4), rgb(.20, .22, .14), 'rock', rough=.6)
        for y in (183, 206): ties(g, 41.5, y, 2.6, ROPE, (.3, .2, 1), 4)
    elif RID == 'city-moc-019':
        if still: return
        for x, y, A, B in ((18.6, 108.7, 1.7, .1), (109.8, 64.6, .25, .7), (199.9, 20.8, 1.2, .1)): X = x + s(A); Y = y + s(B); hook(g, x, Y - 21, Y - 13); lantern(g, X, Y, 16.2, 14.2, RED, rgb(.44, .30, .14), .5, -(X - x) * .02, True); tassel(g, X, Y + 16.5, x + s(A * 1.4, .4), Y + 31, rgb(.40, .19, .05))
    elif RID == 'city-moc-015':
        if still:
            post(g, (22.5, 147), (22.5, 0), 1.9, rgb(.062, .046, .040), grain=2.6); post(g, (11, 12), (35, 1), 1.5, rgb(.06, .046, .038), grain=2); post(g, (11, 1), (35, 13), 1.5, rgb(.06, .046, .038), grain=2); ties(g, 22.7, 105, 2.1, ROPE * .7, n=5); bar(g, f(22.5, 152), f(22.5, 146.5), (9.4, 9.4), rgb(.16, .16, .155), pw=.22, bend=.05, taper=.92, grain=2.4, ref=(1, 1, 0), nu=60, step=.5); return
        t = 4.4 * math.cos(ph + .5) ; q = .9 * math.sin(ph); post(g, (.5 + 1 + q * .5, 21), (46 + q * .5, 20.6), 1.2, rgb(.012, .045, .018)); [line(g, [f(22.5, 9.5, 3), f(x, 20.5, 2)], .3, rgb(.04, .22, .20)) for x in (4.5, 40)]
        TL, TR, BR, BL = (7.0 + q, 25.5), (40 + q, 25.5), (36.8 - t, 63), (9.5 - t, 61); body = lambda v: v < .87
        def paint(u, v):
            e = np.minimum(np.minimum(u, 1 - u) * 32, np.minimum(v, np.abs(.87 - v)) * 36); C = mixc(rgb(.40, .375, .33), rgb(.050, .036, .062), smooth(e, 3.4, 2.2)); dots = smooth(np.sin(u * 60) * np.sin(v * 70), .1, .6) * smooth(e, 3.4, 2.4); C = mixc(C, rgb(.36, .15, .06), dots * .7); corner = smooth(np.maximum(np.abs(u - .5) * 2, np.abs(v - .44) / .44), .72, .8) * smooth(np.sin(u * 45 + 1) * np.sin(v * 50), .3, .7) * smooth(e, 2.4, 3.6); C = mixc(C, rgb(.33, .17, .08), corner * .6); return mixc(mixc(C, rgb(.33, .045, .035), smooth(np.abs(v - .845), .035, .02)), rgb(.105, .078, .125), smooth(v, .87, .88))
        P = flag(g, TL, TR, BR, BL, paint, None, 1.5, ph); write(g, '酒', lambda x, y: P(.50 + x * .56, .44 - y * .50, .5), rgb(.010, .009, .010))
        for i in range(5):
            u = .04 + i * .235; a = P(u, .99); x0 = 9.5 - t + 27.3 * u; sw = 2.5 * math.sin(ph - .8 - .3 * i); Q = [(x0 + .3, 60.7 + 2 * u), (x0 + 4.2, 60.9 + 2 * u), (x0 + 3.6 - sw, 70.2), (x0 - .4 - sw, 69.7)]; flag(g, *Q, lambda u_, v_: rgb(.105, .078, .125) * np.ones(u_.shape + (3,)), None, .7, ph - 1 - i, (8, 22))
        for x in (6.5, 17.5, 28, 38.5): board(g, (x + q, 19.6), (x + 3 + q, 19.6), (x + 3 + q, 26.5), (x + q, 26.5), [rgb(.24, .125, .060)], 1, .8, 0, 9)
        post(g, (7 + q, 25), (40 + q, 25), .7, rgb(.40, .20, .09))
    elif RID == 'city-moc-048-1':
        BARK = rgb(.165, .162, .148); trunk = [(66, 249), (68, 226), (70.5, 200), (74, 176), (79, 150), (82.5, 125), (84, 100), (81.5, 72), (75, 46), (62, 23), (49, 10), (43, 1)]; rad = [7.4, 6.2, 5.4, 4.8, 4.2, 3.7, 3.4, 2.9, 2.4, 1.7, 1.1, .5]
        if still:
            def limb(Q, r, n=60, s=0):
                t = np.linspace(0, 1, n); P = curve(np.array([f(*q) for q in Q]), t); L = np.linalg.norm(P[-1] - P[0]); rr = np.interp(t, np.linspace(0, 1, len(r)), r)
                def rel(u, v, P_): c = np.stack([np.cos(u * TAU) * 2.2, np.sin(u * TAU) * 2.2, v * L / 7 + s], -1); k = lumps(c, 1, 3); b = lumps(np.stack([np.cos(u * TAU) * 1.5, np.sin(u * TAU) * 1.5, v * L / 3.2 + s], -1), 1, 4); ring = smooth(b, .52, .36); return (.35 * (k - .5) - .22 * ring) * np.interp(v, t, rr), (.45 + .9 * k) * (1 - .55 * ring)
                rope(g, 'timber', P, rr, BARK, rel, (40, int(L * .9) + 20))
            limb(trunk, rad, 90); limb([(75, 40), (66, 39.5), (56, 37.5), (42, 32), (22, 30), (1, 33)], [1.9, 1.9, 1.6, 1.2, .8, .3], s=9); limb([(83, 110), (89, 104), (94, 98), (98, 91)], [3.2, 2.4, 1.4, .4], 24, 20); limb([(71, 199), (82, 198.5), (90, 197), (98, 190)], [5, 3.6, 2.2, .5], 30, 30)
            limb([(65, 239), (58, 247), (49, 251.5), (37, 256.5)], [5, 3.8, 2.4, .5], 30, 40); limb([(68, 240), (78, 248), (87, 252), (97, 257)], [5, 3.8, 2.4, .5], 30, 50); limb([(66, 242), (65, 251), (63, 257.5)], [4.6, 3.2, 1.2], 24, 60)
        else:
            q = -.35 * math.sin(ph); GOURD = rgb(.36, .255, .175); c1, c2 = f(69.3 + q, 102.5, 16), f(51.8 + q * 1.5, 89, 14); hull(g, c1, (15.6, 14, 16.6), GOURD, 'clay', (70, 50)); hull(g, c2, (10.2, 9.5, 10.8), GOURD * 1.05, 'clay', (56, 40)); hull(g, (c1 + c2) / 2 + (0, 0, .5), (6, 5, 6), GOURD * .8, 'clay'); line(g, [f(45.5 + q, 84, 14), f(44 + q, 80, 14), f(43.5 + q, 76.5, 14)], np.linspace(1.8, .5, 8), GOURD * .9, 'clay', 8, 8)
            CORDR = rgb(.26, .012, .016); line(g, [f(66, 36, 6), f(65 + q * .5, 60, 12), f(64.5 + q, 85, 24)], .8, CORDR, n=14); line(g, [f(68.5, 37, 6), f(68 + q * .5, 60, 12), f(66.5 + q, 84, 24)], .8, CORDR, n=14); line(g, [f(64, 37.5, 5), f(66, 35.5, 6), f(69.5, 37.5, 5)], 1.1, CORDR, n=10); line(g, [f(66.5 + q, 84, 25), f(62 + q, 90, 31), f(57.5 + q, 97, 31), f(53 + q, 102, 27)], 1.7, CORDR * 1.2, n=16)
            z = 1.4 * math.sin(ph); line(g, [f(54 + q, 101, 27), f(47, 112, 24), f(45.5 + z * .3, 121, 20), f(47.5 + z * .6, 134, 18), f(46 + z, 146, 17), f(47 - z * .4, 158, 16)], .85, CORDR, n=40); line(g, [f(54 + q, 101, 27), f(51, 112, 24), f(52.5 + z * .3, 124, 20), f(51 + z * .5, 136, 18), f(47.8 + z, 148, 17), f(46 - z * .5, 165, 16)], .85, CORDR, n=40)
            r = math.radians(50); view = lambda x, y: (x * math.cos(r) - y * math.sin(r), -x * math.sin(r) - y * math.cos(r))      # the paper with the word for medicine, turned like the gourd
            def ball(x, y, d=.35): X, Y = view(x, y); X += 1.8; Y += .2; hgt = math.sqrt(max(.02, 1 - (X / 15.6) ** 2 - (Y / 15.6) ** 2)); return f(69.3 + q + X, 102.5 + Y, 16 + (15.8 * hgt + d) / 2)
            n = 24; XY = np.array([ball(x, y) for y in np.linspace(-7.6, 7.6, n) for x in np.linspace(-10.8, 10.8, n)]); g.add('paper', XY, [(i * n + j, i * n + j + 1, (i + 1) * n + j + 1, (i + 1) * n + j) for i in range(n - 1) for j in range(n - 1)], rgb(.36, .37, .345), True, True); write(g, '藥', lambda x, y: ball(x * 19.5, y * 13.8, 1.0), rgb(.016, .016, .018))
    elif RID == 'city-moc-049-1':
        if still:
            Q = [(41.5 + .7 * math.sin(y * .11), y) for y in np.linspace(244, 1, 24)]; t = np.linspace(0, 1, 150); P = curve(np.array([f(*q) for q in Q]), t); L = 275
            def rel(u, v, P_): c = np.stack([np.cos(u * TAU) * 1.4, np.sin(u * TAU) * 1.4, v * L / 8], -1); k = lumps(c, 1, 3); b = lumps(c * (2.4, 2.4, 2.0), 1, 4); return 2.2 * (k - .5) + .8 * (b - .5), np.clip(.15 + 1.0 * k + .7 * b, .2, 1.8)
            rope(g, 'timber', P, [4.7] * 150, rgb(.165, .172, .160), rel, (60, 230)); post(g, (11, 6), (71, 36), 2.2, rgb(.085, .080, .058), pw=.6); ties(g, 16, 8.6, 2.6, GREY, (1, -1, 0), 4); ties(g, 32, 16.5, 2.8, GREY, (1, -1, 0), 4); [line(g, [f(*a, 4), f(*b, 6)], .28, rgb(.09, .10, .095)) for a, b in (((16, 9), (7, 21.5)), ((21, 12), (26, 32)))]; return
        t = 2.6 * math.sin(ph + .3); post(g, (1, 19.5), (33, 35), .8, rgb(.11, .12, .115))
        def paint(u, v): band = smooth(v, .885, .90); sw = np.sin((u * 4 % 1 - .5) * 9) * np.cos((v - .95) * 90); C = mixc(rgb(.36, .325, .265) * np.ones(u.shape + (3,)), rgb(.42, .12, .095), band); return mixc(C, rgb(.48, .36, .31), band * smooth(sw, .35, .7) * .8)
        P = flag(g, (3.5, 21), (31.5, 34.5), (30 + t * .8, 88.5 - abs(t) * .4), (5.0 + t, 75.5 - abs(t) * .3), paint, None, 1.5, ph); write(g, '雜', lambda x, y: P(.50 + x * .66, .47 - y * .52, .5), rgb(.085, .012, .012))
    elif RID == 'city-moc-052-7':
        W1 = rgb(.105, .088, .070)
        if still:
            post(g, (41, 181), (41, 1), (2.6, 2.6), W1, pw=.5, grain=1.8); post(g, (3, 37), (48, 16.5), (2.4, 2.4), W1 * .95, pw=.4, grain=1.7); post(g, (29, 27), (39, 37.5), 1.7, W1 * .9, pw=.5); ties(g, 41.5, 19, 3.2, CORD * .4, (1, 1, .5), 5); ties(g, 16, 31, 2.8, CORD * .5, (1, 1, 0), 4)
            bar(g, f(41, 186.5), f(41, 178.5), (11.5, 11.5), rgb(.175, .150, .118), pw=.2, bend=.05, taper=.72, grain=2.2, ref=(1, 1, 0), nu=70, step=.4); [line(g, [f(*a, 3), f(*b, 6)], .28, rgb(.10, .085, .06)) for a, b in (((16, 33), (9, 47)), ((16, 33), (27, 37.5)))]; return
        t = 2.6 * (1 - math.cos(ph)); post(g, (.8, 49), (29, 36), .6, rgb(.10, .11, .10))
        def paint(u, v): e = np.minimum(u, 1 - u) * 27; C = mixc(rgb(.105, .140, .120) * np.ones(u.shape + (3,)), rgb(.012, .014, .013), smooth(e, 2.2, 1.2)); C = mixc(C, rgb(.012, .014, .013), smooth(v, .955, .975)); return mixc(C, rgb(.47, .46, .43), smooth(np.hypot((u - .43) / .29, (v - .36) / .265), 1.03, .97))
        slits = lambda u, v: ((np.abs(u - .24) < .035) & (v > .70)) | ((np.abs(u - .50) < .035) & (v > .68)) | ((np.abs(u - .76) < .035) & (v > .70)); P = flag(g, (4, 48.5), (28.5, 37), (29.8 + t * .2, 86.5), (5 + t * .55, 96.5 - t * .2), paint, slits, 1.5, ph); write(g, '鐵', lambda x, y: P(.43 + x * .42, .365 - y * .33, .5), rgb(.008, .008, .010))
    elif RID == 'city-moc-055-1':
        W2 = rgb(.215, .130, .088); x = 3
        if still:
            post(g, (41.5 + x, 180), (40 + x, 2), (2.7, 2.7), W2 * .8, pw=.6, grain=1.7); post(g, (5 + x, 3), (48 + x, 23), (2.2, 2.2), W2 * 1.35, pw=.4, grain=1.5); post(g, (31 + x, 19), (39 + x, 42), 1.5, W2 * 1.1, pw=.5); ties(g, 14 + x, 7, 2.6, ROPE * .6, (1, -1, 0), 5)
            bar(g, f(42 + x, 188), f(42 + x, 176), (6.8, 6.8), rgb(.185, .150, .118), pw=.2, bend=.05, taper=.80, grain=2.2, ref=(1, 1, 0), nu=60, step=.5); line(g, [f(42 + x, 13, 3), f(47 + x, 20, 3), f(54 + x, 26, 2)], .5, ROPE); line(g, [f(54 + x, 25, 2), f(53.5 + x, 60, 2), f(52 + x, 95, 2), f(46 + x, 128, 4), f(43 + x, 146, 5)], .55, ROPE * 1.1, n=40); hull(g, f(54 + x, 26.5, 2), (1.6, 1.3, 1.5), rgb(.05, .04, .035), 'iron'); tie(g, f(42 + x, 148), (.25, .1, 1), 3.4, rgb(.17, .095, .03), 7, .9); line(g, [f(39 + x, 146, 5), f(37.6 + x, 139, 5), f(40 + x, 135, 5), f(42 + x, 141, 6)], .7, rgb(.17, .095, .03), n=16); [line(g, [f(14 + x, 9, 3), f(*b, 6)], .28, rgb(.30, .12, .04)) for b in ((3 + x, 13.5), (24 + x, 22))]; return
        t = 1.7 * (1 - math.cos(ph)); post(g, (.5 + x, 11.5), (28 + x, 24.5), .7, rgb(.32, .13, .035)); O = rgb(.52, .235, .030)
        def paint(u, v): e = np.minimum(np.minimum(u, 1 - u) * 23, v * 48); C = mixc(rgb(.44, .39, .36) * np.ones(u.shape + (3,)), O, smooth(e, 2.6, 1.6)); C = mixc(C, O, np.maximum(smooth(np.hypot((u - .53) / .37, (v - .41) / .275), 1.03, .97), smooth(v, .95, .965))); return mixc(C, O, np.maximum(smooth(np.abs(np.abs(u - .36) - .08), .035, .015), smooth(np.abs(np.abs(u - .70) - .06), .035, .015)) * smooth(v, .66, .70))
        slits = lambda u, v: ((np.abs(u - .36) < .055) & (v > .69)) | ((np.abs(u - .70) < .035) & (v > .72)); P = flag(g, (3.2 + x, 13), (27 + x, 24), (22.8 + x - t, 76.5), (1.0 + x - t * .6, 63.5), paint, slits, 1.5, ph); write(g, '棧', lambda a, b: P(.53 + a * .56, .41 - b * .40, .5), rgb(.012, .009, .008))
    elif RID == 'city-moc-058-7':
        W3 = rgb(.130, .078, .046)
        if still: post(g, (42, 146.5), (42, 1), 2.6, W3, grain=1.8); post(g, (7, 32.5), (49.5, 11.5), (2.4, 2.4), W3 * .8, pw=.4, grain=1.6); post(g, (30, 23), (40.5, 36), 1.9, W3 * .75, pw=.5); ties(g, 43, 15, 3, ROPE * .6, (1, 1, .6), 4); ties(g, 18, 28, 2.8, ROPE * .5, (1, 1, 0), 3); return
        q = .955 + .045 * math.cos(ph); c = 16.7; D = lambda x, y, d=8.: f(c + x * q, 64.8 + y, d); A = [(0, -18.5), (16.2, -5.8), (.8, 18.8), (-16.0, 6.2)]; line(g, [f(c + .5, 29), f(c + .3, 38, 4), D(0, -17)], .8, W3 * .9, n=12); line(g, [f(c, 82, 8), f(c, 87, 8)], .4, W3); line(g, [f(c, 95, 8), f(c, 98, 8)], .4, W3)
        for i in range(4): bar(g, D(*A[i]), D(*A[(i + 1) % 4]), (1.7, 1.3), rgb(.27, .165, .065) * (.45 if i == 0 else 1.05), pw=.4, bend=.05, ref=(0, -.5, .87))
        r = math.radians(-14); put = lambda x, y: D((x * math.cos(r) - y * .10) * 19.5, (-y + x * math.sin(r) * .55) * 22, 9)      # the word 當, made of wooden strips
        for x0, y0, x1, y1 in ((0, .5, 0, .31), (-.30, .47, -.17, .33), (.30, .47, .17, .33), (-.44, .28, .44, .28), (-.44, .28, -.47, .15), (.44, .28, .42, .15), (-.21, .165, .21, .165), (-.21, .165, -.21, .02), (.21, .165, .21, .02), (-.21, .02, .21, .02), (-.33, -.10, .33, -.10), (-.33, -.50, .33, -.50), (-.33, -.10, -.33, -.50), (.33, -.10, .33, -.50), (0, -.10, 0, -.50), (-.33, -.30, .33, -.30)): bar(g, put(x0, y0), put(x1, y1), (1.05, 1.0), rgb(.33, .205, .090), pw=.5, bend=.05, nu=12)
        for i in range(4): B = [(0, -5), (5.3, -.8), (.2, 4.8), (-5.2, .8)]; bar(g, D(B[i][0], B[i][1] + 26.6), D(B[(i + 1) % 4][0], B[(i + 1) % 4][1] + 26.6), .75, rgb(.24, .15, .09), bend=.05)
        post(g, (c - 3 * q, 91.4), (c + 3 * q, 91.4), .6, rgb(.24, .15, .09)); hull(g, f(c, 98, 8), (2.0, 1.6, 1.4), rgb(.46, .30, .02), 'cord'); tassel(g, c, 98.6, c + .4 * math.sin(ph), 104.5, rgb(.42, .29, .03), .8)
    elif RID in ('city-moc-060-1', 'city-moc-060-7'):
        one = RID.endswith('-1'); W4 = rgb(.185, .150, .115); m = (lambda x: x) if one else (lambda x: 67.5 - x); px = m(33.5)
        if still:
            post(g, (px, 178), (px, 1.5), 2.5, W4, pw=.7); post(g, (m(8), 9), (m(57), 34), (2.6, 2.8), W4 * 1.05, pw=.3, grain=1.5); post(g, (m(24), 18), (m(32), 33), 1.7, W4 * .8, pw=.5); post(g, (m(45), 29), (m(35), 36), 1.7, W4 * .85, pw=.5); ties(g, px, 21, 3.2, rgb(.42, .27, .20), (.6, .5, 1), 4)
            for x, y0, y1 in ((m(23.5), 134, 175.5), (m(45), 145, 187)): post(g, (x, y1), (x, y0), 1.9, W4 * .85); hull(g, f(x, y0 - .4, 2), (1.8, 1.8, .8), rgb(.40, .28, .21), 'timber')
            post(g, (m(18.5), 140.5), (m(49), 155), 1.4, rgb(.34, .19, .045)); ties(g, px, 147.5, 3.2, rgb(.42, .27, .20), (.6 if one else -.6, .4, 1), 4); bar(g, f(px, 181), f(px, 175.5), (8.4, 8.4), rgb(.30, .245, .195), pw=.25, bend=.08, taper=.9, grain=2.8, ref=(1, 1, 0), nu=60, step=.4); return
        for x, y, lag in ((m(15.5) + (.3 if one else 1.9), 41.2, 0.), (m(51.5) + (0 if one else -.8), 60, .5)):
            X = x + .35 * math.sin(ph - lag); yb = 9 + (x - m(8)) * (.51 if one else -.51); line(g, [f(X, y - 17.5, 8), f(x, 12 if y < 50 else 31, 3)], .3, rgb(.10, .09, .08)); sides = 8; rows = [(-17.0, .56), (-15.2, .60), (-11.8, .78), (-4.6, .985), (3, 1.0), (10, .86), (14.6, .60), (17, .36), (17.6, .1)]; RX = 14.8; a = (np.arange(sides) + .5) / sides * TAU + .1 * math.sin(ph - lag); c0 = lambda dy, r: f(X, y + dy * .93, 10) + np.stack([np.cos(a) * r * RX, np.sin(a) * r * RX, 0 * a], -1); L = [c0(*q) for q in rows]; RD = rgb(.52, .022, .020)
            for i in range(len(L) - 1):
                for j in range(sides):
                    q = np.array([L[i][j], L[i][(j + 1) % sides], L[i + 1][(j + 1) % sides], L[i + 1][j]]); n = 7; u, v = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n)); P = (q[0] * ((1 - u) * (1 - v))[..., None] + q[1] * (u * (1 - v))[..., None] + q[2] * (u * v)[..., None] + q[3] * ((1 - u) * v)[..., None]); k = lumps(P, 3, 7); g.add('silk', P.reshape(-1, 3), [(r_ * n + s_, r_ * n + s_ + 1, (r_ + 1) * n + s_ + 1, (r_ + 1) * n + s_) for r_ in range(n - 1) for s_ in range(n - 1)], ((rgb(.40, .22, .18) if i == 0 else RD if i < 6 else rgb(.05, .012, .012)) * (.65 + .7 * k)[..., None]).reshape(-1, 3), True, True)
            for i, r in ((0, .9), (1, .7), (2, .75), (3, .7), (5, .55)): g_tube(g, 'timber', np.concatenate([L[i], L[i][:1]]), r, rgb(.42, .26, .21), 6)
            for j in range(sides): g_tube(g, 'timber', np.array([L[i][j] for i in range(1, 7)]), .55, rgb(.36, .20, .165), 6)
            hull(g, f(X, y - 15.4, 10), (6, 6, .8), rgb(.10, .012, .010), 'silk')
            q = lambda s_, t_, d=0.: f(X + math.sin(s_ * 1.02) * (14.5 + d), y + 5.2 + t_ * 5.4 + 1.5 * math.cos(s_ * 1.0) * .5, 10 + 15.4 * math.cos(s_ * 1.02) + d + 1.2); n = 26; g.add('paper', np.array([q(s_ * (1 - .16 * max(0, t_) ** 2), t_) for t_ in np.linspace(-1, 1, 12) for s_ in np.linspace(-.80, .80, n)]), [(i * n + j, (i + 1) * n + j, (i + 1) * n + j + 1, i * n + j + 1) for i in range(11) for j in range(n - 1)], rgb(.50, .47, .43), True, True)
            for ch, s0 in (('酒', -.36), ('家', .36)): write(g, ch, lambda x_, y_: q(s0 + x_ * .62, -y_ * 1.65, .5), rgb(.010, .010, .012))
            for i, dx in enumerate((-4.6, .2, 4.8)): tassel(g, X + dx, y + 17.2, X + dx + .5 * math.sin(ph - lag - .6), y + (27 if i != 1 else 32), rgb(.50, .36, .02), 1.)
    elif RID == 'city-moc-061-1':
        W5 = rgb(.085, .062, .036)
        if still:
            post(g, (31.5, 129), (30, 1.5), 2.6, W5, grain=2.4, bend=.7); post(g, (9, 8), (36.5, 22), 1.9, W5 * 1.2, pw=.6); ties(g, 30.5, 18.5, 3, rgb(.17, .10, .09), (.6, .5, 1), 4); pot(g, f(31.3, 96), [(3, 0), (3.5, 4), (3.3, 14), (3.6, 26), (3.0, 29)], rgb(.17, .105, .100), 'cloth', lambda u, v, P: (.5 * np.sin(v * 40 + 2 * np.sin(u * TAU)), .5 + lumps(P, 2.5, 3)), (40, 60))
            bar(g, f(32.4, 143), f(32.4, 128), (7.6, 7.6), rgb(.150, .135, .115), pw=.22, bend=.08, taper=.90, grain=2.6, ref=(1, 1, 0), nu=60, step=.5); return
        q = .35 * math.sin(ph); X = 12.8 + q; line(g, [f(13.2, 10, 3), f(X, 21, 8)], .8, rgb(.03, .025, .02), 'cord'); T_ = .5 * math.sin(ph)
        def rel(u, v, P): i = (u * 26 + T_ * .06); w = np.sin(i * TAU) * .5 + .5; rows = np.sin(v * TAU * 7) * .5 + .5; k = lumps(np.stack([np.floor(u * 26) * 3., np.floor(v * 7) * 5., 0 * v], -1), 1, 3); mark = smooth(w * rows + .5 * (k - .5), .38, .55); return .3 * mark, .45 + 3.6 * mark * k
        H_ = 31 / .866; pot(g, f(X, 56, 8), [(10.2, 0), (10.6, 4), (10.4, H_ / 2), (10.6, H_ - 4), (10.2, H_)], rgb(.040, .042, .026), 'clay', rel, (200, 90))
        for z in (0, H_): pot(g, f(X, 56, 8) + rgb(0, 0, z - 1.2), [(10, 0), (11.8, .4), (11.9, 2), (10.4, 2.5), (.2, 2.6)], rgb(.27, .195, .125), 'timber', lambda u, v, P: (.2 * (lumps(P, 1.6, 4) - .5), .35 + 1.1 * lumps(P, 1.8, 4)), (90, 24))
        for i, (r, c) in enumerate(((8.4, rgb(.10, .085, .10)), (6.6, rgb(.42, .40, .42)), (4.8, rgb(.085, .075, .10)), (3.2, rgb(.42, .40, .42)), (1.6, rgb(.05, .045, .05)))): pot(g, f(X, 56, 8) + rgb(0, 0, H_ + 1.2 + i * .35), [(r, 0), (r * .98, .5), (.1, .55)], c, 'paper', None, (50, 10))
        line(g, [f(X, 58, 8), f(X, 75, 8)], .55, rgb(.03, .025, .02), 'cord'); hull(g, f(X + q * .4, 80.5, 8), (2.3, 2.1, 6.2), rgb(.20, .045, .070), 'clay')


seed = zlib.crc32(RID.encode()); R_ = np.random.default_rng(seed); still = Batch('all'); scene(None, still, True); still.out()
for k in range(NF): R_ = np.random.default_rng(seed + 1); rng = np.random.default_rng(seed + 2); build3d.RNG = rng; props_ = sys.modules['props']; props_.RNG = rng; sys.modules['sculpt'].RNG = rng; b = Batch(f'f{k}'); scene(k, b, False); b.out()
S.out.mkdir(parents=True, exist_ok=True); setup(W + 2 * PAD, H + 2 * PAD, S.samples); OUT[0] = S.out / 'raw'; OUT[0].mkdir(parents=True, exist_ok=True); IM = []
for k in range(NF):
    for q, L in GROUPS.items():
        for o in L: o.hide_render = q not in ('all', f'f{k}'); o.visible_shadow = q == 'all'      # what swings throws no shadow on the post
    build3d.RNG = np.random.default_rng(seed + 3); IM.append(shot(f'{RID}-{k}', W + 2 * PAD, H + 2 * PAD, show=('all', f'f{k}'), sharp=.8, grain=.015))
im = tone(np.concatenate(IM, 0), S.fr, RID, .75, 1.4); OUT[0] = S.out; cx, cy = S.src['ref']; h0 = H + 2 * PAD
for k in range(NF): w, h, fx, fy = S.fr[k][:4]; p = cut(im[k * h0:(k + 1) * h0], PAD + fx - X0, PAD + fy - Y0, w, h); out = np.zeros((h + fy + cy, w + fx + cx, 4)); out[fy + cy:, fx + cx:] = np.clip(p, 0, 255); save(RID, k, out, *S.src['size'])
