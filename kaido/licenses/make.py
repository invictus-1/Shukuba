"""Writes THIRD-PARTY.txt: every library that is built into Kaidō, with its own licence text. Offline: python -X utf8 licenses/make.py"""
import json, pathlib, subprocess, sys
H = pathlib.Path(__file__).parent; T = 'x86_64-pc-windows-msvc'
m = json.loads(subprocess.run(['cargo', 'metadata', '--offline', '--format-version', '1', '--filter-platform', T], cwd=H.parent, capture_output=True, text=True, encoding='utf-8', timeout=100, check=True).stdout)
P = {p['id']: p for p in m['packages']}; N = {n['id']: n for n in m['resolve']['nodes']}; seen, todo = set(), [m['resolve']['root']]
while todo:
    i = todo.pop()
    if i in seen: continue
    seen.add(i); todo += [d['pkg'] for d in N[i]['deps'] if any(k['kind'] is None for k in d['dep_kinds'])]
texts, missing = {}, []
for p in sorted((P[i] for i in seen), key=lambda p: (p['name'], p['version'])):
    if p['source'] is None: continue
    d = pathlib.Path(p['manifest_path']).parent; f = sorted(x for x in d.iterdir() if x.is_file() and x.name.upper().startswith(('LICENSE', 'LICENCE', 'COPYING', 'UNLICENSE', 'NOTICE')))
    # Of several licences to choose from, MIT is the one taken; anything else stays whole.
    mit = [x for x in f if 'MIT' in x.name.upper()]; f = mit if mit and ' AND ' not in (p['license'] or '') and 'MIT' in (p['license'] or '') and ' OR ' in p['license'].replace('/', ' OR ') else f
    if not f: missing.append((p['name'], p['license']))
    t = '\n\n'.join(x.read_text('utf-8', errors='replace').replace('\r\n', '\n').strip() for x in f); texts.setdefault(t, []).append(f"{p['name']} {p['version']} ({p['license']}) {p['repository'] or ''}".strip())
out = ['Libraries that are built into Kaidō, and their own licences.', '']
for t, names in sorted(texts.items(), key=lambda x: x[1][0]): out += ['=' * 80, *names, '-' * 80, t or 'No licence file comes with it; the name of its licence is above.', '']
hash_ = H.parent/'../../飛脚/vendor/HashLib4CPP/LICENSE'
out += ['=' * 80, 'HashLib4CPP (MIT), checksums in Hikyaku\'s engine', '-' * 80, hash_.read_text('utf-8', errors='replace').replace('\r\n', '\n').strip(), '']
out += ['=' * 80, 'The standard library of Rust (MIT OR Apache-2.0) https://github.com/rust-lang/rust', '-' * 80, 'Copyright (c) The Rust Project Contributors. The text of the MIT licence is the same as above.', '']
out += ['=' * 80, 'The letters in the window', '-' * 80, (H.parent/'assets/LICENSES.txt').read_text('utf-8').replace('\r\n', '\n').strip(), '']
new = '\n'.join(out)
if '--check' in sys.argv:
    same = (H/'THIRD-PARTY.txt').read_text('utf-8') == new; print('ok   THIRD-PARTY.txt is up to date' if same else 'BAD  THIRD-PARTY.txt is old: python -X utf8 licenses/make.py'); sys.exit(not same)
(H/'THIRD-PARTY.txt').write_text(new, 'utf-8', newline='\n'); print(len(seen), 'packages;', len(texts), 'texts; without a file:', missing)
