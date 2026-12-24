"""The fences of Chu Tiên Trấn, as own models: the fence of bamboo stakes and the fence of woven branches. No pixel of the original art is used.
From the original files come only the outline, where the thick posts stand, the size of the frames, and the mean colour and contrast.
  blender -b --factory-startup --python-exit-code 1 -P li-ba.py -- OUT_FOLDER RESOURCE_ID [samples]"""
import sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'lib')); sys.path.insert(0, str(Path(__file__).resolve().parent))
from props import *

S = Sheet().lay(cols=2); g, R = S.g, S.R; RIGHT = S.rid.endswith('-45'); FRONT = unit((1., -1., 0)) if RIGHT else unit((-1., -1., 0)); ALONG = unit((1., 1., 0)) if RIGHT else unit((1., -1., 0))


def edge(p, low=.0):                                            # the first and the last line of the picture in each column
    m = p[..., 3] > 150; t = np.array([np.nonzero(c)[0].min() if c.any() else -1 for c in m.T]); b = np.array([np.nonzero(c)[0].max() + 1 if c.any() else -1 for c in m.T]); return t, b


def bamboo():
    for k, p, (ox, oy) in S.each():
        h, w = p.shape[:2]; t, b = edge(p); x0, x1 = (1, w - 11) if RIGHT else (8, w - 4); n = round((x1 - x0) / 4.7); X = np.linspace(x0 + 2, x1 - 1, n); X = np.concatenate([[X[0] - 4.7], X]) if RIGHT else X; c = np.array([(x, b[int(x)]) for x in X if x >= 0 and b[int(x)] > 0]); slope = np.polyfit(c[:, 0], c[:, 1], 1); foot = lambda x: np.polyval(slope, x)
        for i, x in enumerate(X):
            q = slice(max(0, int(x) - 2), max(0, int(x)) + 3); y1 = float(np.clip(np.median(b[q]), foot(x) - 3, foot(x) + 3)); y0 = float(t[q].min()) + .6; z = (y1 - y0) / .8660254; r = R.uniform(2.2, 2.9); mix = R.random(); col = (TAN * mix + GREY * 1.7 * (1 - mix)) * R.uniform(.5, 1.05); lean = R.normal(0, .8); a, e = up(ox + x, oy + y1), up(ox + x + lean, oy + y1, z)
            P = np.linspace(a, e, max(8, int(z / 1.6))); v = np.linspace(0, z, len(P)); s = R.uniform(0, 99); D_ = R.uniform(12, 18); knot = np.exp(-(((v + s) % D_ - 6) / .8) ** 2); part = np.floor((v + s - 6) / D_).astype(int); shade = R.uniform(.62, 1.3, 20)[part % 20]; moss = R.uniform(0, 1, 20)[part % 20] ** 2 * np.clip(1.15 - v / z, 0, 1); rad = r * (1.06 - .14 * v / z) * (1 + .14 * knot)
            K = [(P[j] + FRONT * (lumps(np.array([[v[j] / 14 + s, 0, 0]]), 1, 2)[0] - .5) * 2, ALONG * rad[j], FRONT * rad[j]) for j in range(len(P))]
            def relief(u, vv, P_, s=s, z=z, knot=knot, shade=shade): c = np.stack([np.cos(u * TAU) * 3.2, np.sin(u * TAU) * 3.2, vv * z / 12 + s], -1); l = lumps(c, 1, 4); d = lumps(np.stack([np.cos(u * TAU), np.sin(u * TAU), vv * z / 9 + s], -1), 1, 6); split = smooth(l, .30, .22) * smooth(vv, .55, .95); return .30 * (l - .5) - .7 * split, np.clip(.45 + .8 * l + .5 * (d - .3), .2, 1.8) * (1 - .6 * split) * (1 - .45 * knot[:, None]) * (.72 + .38 * vv) * shade[:, None]
            side = unit(FRONT * R.uniform(-.1, .5) + ALONG * R.choice((-1, 1)) + (0, 0, R.uniform(.28, .5))); green = 1 - np.array((.42, .18, .55)) * moss.mean() * 2; skin(g, 'cane', K, col * green, relief, (18, len(P)), cut=(e - (0, 0, R.uniform(3.5, 5.5)), side, R.uniform(.4, 1.), TAN * R.uniform(.12, .32)))
            if i < n - 1: line(g, [a - FRONT * 3.4 + ALONG * 2.3, e - FRONT * 3.4 + ALONG * 2.3 - (0, 0, R.uniform(5, 16))], 2.3, TAN * R.uniform(.12, .3), 'cane', 7, 5)
            if R.random() < .5: q = np.arange(5); blades(g, a + FRONT * 2.6 + ALONG * R.normal(0, 2, (5, 1)), np.stack([R.normal(0, .5, 5), R.normal(-.2, .3, 5), 0 * q + 1], -1), R.uniform(4, 11, 5), .9, np.array((.075, .100, .022)) * R.uniform(.6, 1.5, (5, 1)), .3, mat='leaf')
        lo, hi = (1, w) if RIGHT else (0, w - 1)
        for zr in (24., 59.):                                   # two rails in front, bound to the stakes
            A, B = (up(ox + x, oy + foot(x), zr + R.normal(0, 1)) + FRONT * 4.6 for x in (lo, hi)); bar(g, A, B, 1.8, GREY * 1.25 * (1.03, 1, .84), bend=.35, grain=1.6, taper=R.uniform(.85, 1.1), nu=14); T = B - A
            for f in (.05, *np.arange(.30, .8, .30) + R.normal(0, .03), .95) if w > 60 else (.1, .9): q = A + T * f; tie(g, q - FRONT * .6, T + (0, 0, R.normal(0, 40)), 3.0, np.array((.115, .095, .040)), 5, .75); tie(g, q - FRONT * 2.2, (0, 0, 1), 4.4, np.array((.095, .080, .034)), 3, .7)


# posts and strong branches: (x, y at the top, x, y at the foot, thickness); rails: points; ground: branches that lie on the earth
W45 = [([(72, 15, 56, 76, 3.0)], [[(8, 60), (58, 38), (106, 9)], [(5, 77), (55, 50), (105, 25)], [(7, 88), (60, 66), (106, 41)]], [(38, 40, 37, 88), (90, 12, 95, 56), (70, 36, 82, 64)], []), ([(13, 40, 11, 96, 2.9), (46, 23, 51, 77, 3.0)], [[(1, 60), (50, 36), (103, 10)], [(4, 80), (50, 55), (103, 25)], [(5, 87), (60, 62), (103, 38)]], [(40, 38, 35, 84), (82, 30, 83, 62)], []),
       ([(93, 21, 108, 66, 3.1), (110, 18, 100, 40, 1.7)], [[(57, 53), (90, 38), (145, 2)], [(52, 79), (90, 47), (146, 10)], [(54, 80), (100, 58), (147, 33)]], [(75, 36, 71, 80), (130, 10, 135, 51), (118, 40, 121, 58)], [(52, 78, 30, 101), (0, 104, 15, 101), (10, 98, 27, 95), (19, 93, 30, 99), (54, 80, 71, 93), (48, 95, 64, 94), (23, 110, 35, 109), (40, 91, 46, 99), (75, 89, 79, 98)]),
       ([(31, 23, 33, 66, 2.9), (37, 30, 39, 69, 2.2)], [[(15, 41), (50, 22), (92, 2)], [(9, 59), (55, 38), (100, 12)], [(5, 72), (45, 58), (78, 42)]], [(44, 15, 53, 51), (70, 20, 66, 50)], [(80, 31, 112, 27), (84, 41, 116, 40), (98, 20, 116, 43), (88, 53, 115, 47), (124, 33, 137, 39), (135, 27, 129, 33), (92, 24, 108, 33), (72, 34, 104, 22), (91, 48, 92, 56)])]
W135 = [([(6, 2, 7, 58, 2.9), (39, 18, 46, 77, 3.0), (70, 42, 70, 91, 1.8)], [[(2, 14), (45, 30), (101, 63)], [(1, 30), (55, 57), (101, 80)], [(4, 46), (50, 70), (100, 91)]], [(38, 28, 26, 67), (90, 55, 107, 101)], []), ([(62, 27, 47, 71, 3.1)], [[(3, 12), (50, 28), (102, 56)], [(4, 27), (50, 47), (101, 72)], [(2, 38), (50, 62), (102, 89)]], [(30, 30, 20, 62), (60, 50, 69, 83), (85, 50, 83, 87)], []),
        ([(64, 10, 81, 71, 2.8)], [[(30, 28), (62, 34), (124, 54)], [(34, 8), (70, 20), (118, 46)], [(33, 38), (75, 56), (122, 80)]], [(97, 50, 90, 74), (105, 45, 104, 81)], [(2, 28, 31, 36), (9, 38, 35, 41), (0, 14, 4, 21), (18, 24, 11, 28), (18, 53, 30, 50), (29, 33, 21, 51), (14, 32, 34, 30)]),
        ([], [[(2, 14), (42, 28), (86, 52)], [(4, 28), (50, 48), (104, 90)], [(1, 38), (55, 68), (106, 95)]], [(21, 10, 24, 61), (45, 55, 33, 65), (40, 18, 43, 45), (62, 55, 64, 79)], [(41, 78, 56, 77), (52, 88, 74, 89), (60, 88, 70, 101), (80, 101, 119, 96), (100, 90, 106, 99), (90, 109, 108, 108), (80, 105, 100, 103), (66, 78, 82, 91), (104, 92, 118, 100)])]
TWIG = np.array((.155, .112, .088))


def wattle():
    for k, p, (ox, oy) in S.each():
        posts, rails, stakes, ground = (W45 if RIGHT else W135)[k]; h, w = p.shape[:2]; m = p[..., 3] > 110; d = m.copy() * 1.; q = np.pad(d, 5); d = sum(q[5 + y:h + 5 + y, 5 + x:w + 5 + x] for y in range(-4, 5) for x in range(-4, 5)) / 81; body = d > .40; cols = [x for x in range(w) if body[:, x].sum() > 12]; top = np.array([np.nonzero(c)[0].min() if c.any() else 0 for c in body.T]); low = np.array([np.nonzero(c)[0].max() if c.any() else 0 for c in body.T])
        foot = np.polyfit(cols, low[cols] + 2., 1); F = lambda x: np.polyval(foot, x); P = lambda x, y, d=0.: at(ox + x, oy + y, max(0., (F(x) - y) / .8660254) + d)      # a point of the fence
        for x in np.arange(cols[0], cols[-1] + 1, 1.45):      # upright twigs, before and behind the rails
            x += R.normal(0, .8); i = int(np.clip(x, 0, w - 1)); a, b = top[i] - R.uniform(-3, 3.5), low[i] + R.uniform(-3, 3)
            if b - a < 9: continue
            if R.random() < .3: a += (b - a) * R.uniform(0, .45)
            s = R.normal(0, .15) * (b - a); side = R.uniform(1.4, 2.6) * (1 if R.random() < .5 else -1); n = 7; u = np.linspace(0, 1, n); Q = np.array([P(x + s * (.5 - t), b + (a - b) * t, side * (1 if j % 2 else -.5)) for j, t in enumerate(u)]); Q[1:] += R.normal(0, .34, (n - 1, 3)); g_tube(g, 'timber', Q, np.linspace(1.15, .65, n) * R.uniform(.7, 1.3), TWIG * R.uniform(.35, 1.9) * (1, R.uniform(.9, 1.08), R.uniform(.8, 1.1)), 6)
            if R.random() < .3: j = R.integers(2, 6); line(g, [Q[j], Q[j] + (R.normal(0, 4), R.normal(0, 2), R.uniform(2, 7))], .5, TWIG * R.uniform(.5, 1.5), 'timber', 5, 4)
        for i, L in enumerate(rails):
            for j in range(1): Q = [P(x + R.normal(0, .5), y + R.normal(0, .8), 1.8) for x, y in L]; line(g, Q, np.linspace(1.6, 1.1, 15) * (1 - .35 * j), TWIG * ((.75, .85, .35) if i == 1 - RIGHT and not j else (1, .95, .9)) * R.uniform(.5, .95), 'timber', 7, 15)
        for x0, y0, x1, y1 in stakes: line(g, [P(x1, y1, 2.6), P((x0 + x1) / 2 + R.normal(0, 1), (y0 + y1) / 2, 2.2), P(x0, y0, 2.6)], 1.35, np.array((.115, .100, .034)) * R.uniform(.7, 1.2), 'timber', 7, 12)
        for x0, y0, x1, y1, r in posts:
            A, B = P(x1, y1, 3.6), P(x0, y0, 3.6); bar(g, A, B, r, WOOD * R.uniform(1.3, 1.9), bend=.7, grain=1.6, taper=.92, cut=(B - (0, 0, 1.5), unit(B - A + R.normal(0, 14, 3)), .8, TAN * .3))
            for f in (.14, .50, .84) if r > 2.5 else (.5,): q = A + (B - A) * f; tie(g, q, B - A, r + .35, np.array((.17, .115, .055)), 4, .45)
        for x0, y0, x1, y1 in ground: c = np.linspace(0, 1, 6)[:, None]; Q = at(ox + x0, oy + y0, .8) * (1 - c) + at(ox + x1, oy + y1, .8) * c; Q[1:-1] += R.normal(0, .35, (4, 3)) * (1, 1.2, .5); g_tube(g, 'timber', Q, np.linspace(1., .6, 6) * R.uniform(.7, 1.1), TWIG * R.uniform(.3, .8), 6)


(bamboo if S.rid.startswith('zhu') else wattle)(); S.finish(.26 if S.rid.startswith('mu') else .0, (.30, .22))
