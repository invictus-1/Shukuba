"""Pictures for the public page, with made-up folders: python -X utf8 pictures/make.py <empty folder>. Writes to ../docs. Needs Pillow."""
import math, os, pathlib, random, subprocess, sys, time
from PIL import Image, ImageDraw
H = pathlib.Path(__file__).parent.parent; R = pathlib.Path(sys.argv[1]).resolve(); assert not R.exists() or not any(R.iterdir()), 'the folder has to be empty'
rnd = random.Random(7); T = R/'Journeys'/'Northern islands'
def scene(p, seed, w=960, h=640):
    r = random.Random(seed); tops = [(24, 32, 74), (250, 142, 96), (96, 168, 214), (58, 44, 92), (240, 188, 132), (126, 190, 200)]; lows = [(214, 122, 120), (252, 214, 150), (226, 240, 240), (232, 132, 118), (252, 236, 200), (244, 232, 206)]
    k = seed % 6; a, b = tops[k], lows[k]; i = Image.new('RGB', (w, h)); d = ImageDraw.Draw(i)
    for y in range(h): t = min(1, y / (h * .68)); d.line([(0, y), (w, y)], fill=tuple(int(a[c] + (b[c] - a[c]) * t) for c in range(3)))
    x, y, s = r.randint(150, w - 150), r.randint(110, 280), r.randint(34, 62); d.ellipse([x - s, y - s, x + s, y + s], fill=(255, 240, 214) if k in (0, 3) else (250, 98, 72) if k in (1, 4) else (255, 250, 226))
    for n in range(4):
        f = n / 3; base = h * (.5 + .13 * n); c = tuple(int(b[q] * (1 - f) * .72 + (18, 38, 52)[q] * f) for q in range(3)); o = [r.uniform(0, 6) for _ in range(3)]; am = 92 - 20 * n
        d.polygon([(0, h)] + [(X, base - am * (abs(math.sin(X / 170 + o[0])) * .7 + .3 * math.sin(X / 63 + o[1]) + .08 * math.sin(X / 17 + o[2]))) for X in range(0, w + 6, 6)] + [(w, h)], fill=c)
    p.parent.mkdir(parents=True, exist_ok=True); i.save(p, quality=90); return p
def file(p, n, days):
    p.parent.mkdir(parents=True, exist_ok=True); p.exists() or p.write_bytes(bytes(n)); t = time.time() - days * 86400 - rnd.randint(0, 30000); os.utime(p, (t, t))
names = ['First light', 'The old ferry', 'Harbour wall', 'Blue hour', 'Lighthouse', 'Tide coming in', 'Fishing boats', 'Above the bay', 'Last evening', 'Rain over the sound', 'Pine ridge', 'Moonrise']
for i, n in enumerate(names): file(scene(T/'Photos'/f'{n}.jpg', i), 0, 3 + i)
for i in range(12): file(scene(T/'Camera'/f'IMG_{4120 + i}.jpg', i + 5), 0, 9)
for n, k, d in [('Ferry times.txt', 4200, 1), ('Packing list.txt', 1800, 4), ('Route.pdf', 822000, 6), ('Harbour song.flac', 28_400_000, 12), ('Evening walk.mp4', 64_200_000, 5), ('Old maps.zip', 18_900_000, 30), ('Budget.xlsx', 41_000, 2)]: file(T/n, k, d)
file(scene(T/'Cover.png', 1), 0, 2)
for n in range(9): file(T/'Letters'/f'Letter {n + 1}.docx', 32_000 + n * 911, 20 + n)
for n in range(14): file(T/'Recordings'/f'Waves {n + 1:02}.wav', 3_100_000 + 700_000 * (n * 5 % 7), 14 + n)
for n in range(6): file(R/'Journeys'/'Mountain hut'/f'Day {n + 1}.txt', 900 + n * 60, 50)
(H.parent/'docs').mkdir(exist_ok=True); X = [l.split('"executable":"')[1].split('"')[0] for l in subprocess.run(['cargo', 'test', '--offline', '--no-run', '--message-format=json'], cwd=H, capture_output=True, text=True, encoding='utf-8', timeout=300).stdout.splitlines() if '"executable":"' in l][-1].replace('\\\\', '\\')
r = subprocess.run([X, '--ignored', '--exact', 'pair_test::pictures_for_the_page', '--nocapture'], env={**os.environ, 'KAIDO_HOME': str(R/'home'), 'KAIDO_PAGE': str(T), 'KAIDO_DOCS': str(H.parent/'docs')}, capture_output=True, text=True, encoding='utf-8', timeout=100); print((r.stdout + r.stderr)[-1200:])
for f in (H.parent/'docs').glob('kaido *.png'): Image.open(f).convert('RGB').save(f.with_name(f.name.replace(' ', '-')), optimize=True); f.unlink()
sys.exit(r.returncode)
