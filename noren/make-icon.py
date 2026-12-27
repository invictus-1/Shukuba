"""Draws Noren's logo, a shop curtain with four tiles, once in red and once in each theme's colours. Shapes and colours: the drawing that was chosen on
27 December 2026 (`Open work/Logo ideas 2026-12-27`). Red is the program's own and never changes. Writes noren.ico, assets/icon.png and assets/logo/*.ico.
At 16, 20 and 24 points the edges are laid exactly on the points of the screen, with larger tiles and without the rim: made smaller only, it gets muddy."""
import pathlib, sys
from PIL import Image, ImageDraw, ImageChops
H = pathlib.Path(__file__).parent; SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256); gold = ('#ffe9a8', '#e39c3c')
# ground, left cloth, right cloth, pole, tiles, each above and below; whether the ground is light
LOGOS = {'Red': (('#54202a', '#22090f'), ('#ff7d62', '#dd3341'), ('#f5604c', '#c32638'), gold, ('#fff3d9', '#fff3d9'), 0),
    'Pine': (('#1c4a48', '#0a1a1e'), ('#8df0d2', '#2fae92'), ('#74e0c2', '#22937b'), gold, ('#fffdf2', '#fff0cc'), 0),
    'Dusk': (('#43306b', '#150f26'), ('#cdb2ff', '#8557e0'), ('#b797f8', '#7044c8'), ('#ffd9a8', '#ff9f7a'), ('#fff6ea', '#ffe6cf'), 0),
    'Snow': (('#ffffff', '#dfe8ee'), ('#2fa79a', '#0e665f'), ('#22958a', '#0b5650'), ('#d9a35c', '#a86a22'), ('#ffffff', '#eef9f7'), 1),
    'Sakura': (('#fffafb', '#fadbe4'), ('#f58bb0', '#c43c70'), ('#ea749d', '#b02f61'), ('#d99a7a', '#a05a3c'), ('#ffffff', '#fff0f5'), 1),
    'Umi': (('#17406a', '#081626'), ('#93d8ff', '#2f8ee6'), ('#74c6ff', '#2179cc'), ('#ffe3bd', '#f5a673'), ('#ffffff', '#e8f6ff'), 0),
    'Momiji': (('#5a2c1a', '#1d0f0a'), ('#ffbd7a', '#ec6a2c'), ('#ffa55c', '#d4551d'), ('#ffe28a', '#d99a2c'), ('#fff8df', '#ffedc0'), 0),
    'Sumi': (('#37373d', '#0d0d0f'), ('#fbf8f0', '#d3cdbf'), ('#eeeade', '#c2bbab'), ('#8d8880', '#5d5952'), ('#ff7060', '#d8382f'), 0)}
rgb = lambda c: tuple(int(c[i:i + 2], 16) for i in (1, 3, 5))
def curve(a, b, c, n=24): return [tuple((1 - t) ** 2 * a[i] + 2 * t * (1 - t) * b[i] + t * t * c[i] for i in (0, 1)) for t in (k / n for k in range(n + 1))]
LEFT = [(17, 28), (61.5, 28), (61.5, 104)] + curve((61.5, 104), (50, 110), (39, 106)) + curve((39, 106), (28, 102), (17, 105))
RIGHT = [(66.5, 28), (111, 28), (111, 105)] + curve((111, 105), (100, 102), (89, 106)) + curve((89, 106), (78, 110), (66.5, 104))
def paint(im, k, colours, shape, top, bottom):
    """One shape with a colour that goes from above to below, `k` points of the large picture for each of the drawing's."""
    n = im.width; m = Image.new('L', (n, n)); shape(ImageDraw.Draw(m), k); a, b = map(rgb, colours); t0, t1 = top * k, bottom * k
    g = Image.new('RGBA', (1, n)); g.putdata([tuple(round(p + (q - p) * min(1, max(0, (y + .5 - t0) / (t1 - t0)))) for p, q in zip(a, b)) + (255,) for y in range(n)]); im.paste(g.resize((n, n)), (0, 0), ImageChops.multiply(m, im.getchannel('A')) if im.getextrema()[3][1] else m)
box = lambda x, y, w, h, r: lambda d, k: d.rounded_rectangle((x * k, y * k, (x + w) * k - 1, (y + h) * k - 1), r * k, fill=255)
poly = lambda p: lambda d, k: d.polygon([(x * k, y * k) for x, y in p], fill=255)
def large(c, n):
    N = max(n * 8, 1024); k = N / 128; im = Image.new('RGBA', (N, N)); paint(im, k, c[0], box(0, 0, 128, 128, 28), 0, 128); paint(im, k, c[1], poly(LEFT), 28, 106.7); paint(im, k, c[2], poly(RIGHT), 28, 106.7); paint(im, k, c[3], box(8, 20, 112, 12, 6), 20, 32)
    for x in (36, 71):
        for y in (44, 69): paint(im, k, c[4], box(x, y, 21, 21, 4.5), y, y + 21)
    rim = Image.new('RGBA', (N, N)); ImageDraw.Draw(rim).rounded_rectangle((0, 0, N - 1, N - 1), 28 * k, outline=((0, 0, 0, 41) if c[5] else (255, 255, 255, 61)), width=round(2.6 * k)); im.alpha_composite(rim); return im.resize((n, n), Image.LANCZOS)
# In points of the screen: corner, pole (x y w h), cloths (left x, right x, y, w, h), tiles (from the cloth's inner edge, y of both, w, h)
SMALL = {16: (3.5, (1, 2, 14, 2), (2, 9, 4, 5, 9), (1, (6, 9), 3, 2)), 20: (4.5, (1, 3, 18, 2), (3, 11, 5, 6, 11), (1, (7, 11), 3, 3)), 24: (5.5, (1, 3, 22, 3), (3, 13, 6, 8, 14), (1, (8, 13), 4, 4))}
def small(c, n):
    corner, p, (l, r, y, w, h), (inn, ys, tw, th) = SMALL[n]; k = 16; im = Image.new('RGBA', (n * k, n * k)); paint(im, k, c[0], box(0, 0, n, n, corner), 0, n)
    for x, cl in ((l, c[1]), (r, c[2])): paint(im, k, cl, box(x, y, w, h, .6), y, y + h)
    paint(im, k, c[3], box(*p, p[3] / 2), p[1], p[1] + p[3])
    for x in (l + w - inn - tw, r + inn):
        for q in ys: paint(im, k, c[4], box(x, q, tw, th, .5), q, q + th)
    return im.resize((n, n), Image.BOX)
def draw(name, n): return small(LOGOS[name], n) if n in SMALL else large(LOGOS[name], n)
def ico(name, path): v = [draw(name, n) for n in SIZES]; v[-1].save(path, sizes=[(n, n) for n in SIZES], append_images=v[:-1])
if __name__ == '__main__':
    draw('Red', 256).save(H/'assets/icon.png'); ico('Red', H/'noren.ico'); (H/'assets/logo').mkdir(exist_ok=True)
    for name in LOGOS:
        if name != 'Red': ico(name, H/f'assets/logo/{name}.ico')
