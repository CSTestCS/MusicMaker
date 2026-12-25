#!/usr/bin/env python3
"""Condense two public research corpora into the small statistics that src/compose/hits.rs holds.

  RS 200 rock corpus v2.1 (de Clercq and Temperley, CC BY 4.0)  http://rockcorpus.midside.com
      nlt/rs200_melody_nlt/*.nlt   clt/rs200_harmony_clt/*.clt   rock/rock_corpus_v2-1/rs200_harmony/*.har
  McGill Billboard chord annotations 2.0 (Burgoyne, Wild and Fujinaga, CC0)
      bb/McGill-Billboard/*/salami_chords.txt

Only patterns shared by several songs are kept, so no single song can be read back from the tables.
Usage: build_hit_tables.py <folder with the corpora> <hits.rs>
"""
import glob, os, re, sys
from collections import Counter, defaultdict

SRC, OUT = sys.argv[1], sys.argv[2]
IDX = {0: 0, 1: 1, 2: 1, 3: 2, 4: 2, 5: 3, 6: 3, 7: 4, 8: 5, 9: 5, 10: 6, 11: 6}

bars, compound, chordal = defaultdict(set), defaultdict(set), [[[0] * 7 for _ in range(7)] for _ in range(2)]
steps = [[[[0] * 15 for _ in range(7)] for _ in range(5)] for _ in range(2)]
first = [[0] * 7 for _ in range(2)]; last = [[0] * 7 for _ in range(2)]

def cls(d): return 0 if d == 0 else 1 if d == 1 else 2 if d == -1 else 3 if d > 1 else 4

for f in sorted(glob.glob(SRC + '/nlt/rs200_melody_nlt/*.nlt')):
    name = os.path.basename(f)[:-4]
    mel = [l.split() for l in open(f)]; mel = [m for m in mel if len(m) == 4]
    ch = [l.split() for l in open(f'{SRC}/clt/rs200_harmony_clt/{name}.clt')]
    ch = [(float(c[1]), int(c[3]) % 12, int(c[5])) for c in ch if len(c) >= 7]
    if not mel: continue
    meter = re.findall(r'\[(\d+)/(\d+)\]', open(f'{SRC}/rock/rock_corpus_v2-1/rs200_harmony/{name}.har', errors='ignore').read())
    at = lambda b: next((c for c in reversed(ch) if c[0] <= b + 1e-6), ch[0])
    notes = []
    for _, b, p, _ in mel:
        c = at(float(b)); rel = int(p) - c[2]
        notes.append((float(b), rel // 12 * 7 + IDX[rel % 12], rel % 12, c[1]))
    minor = sum(n[2] == 3 for n in notes) > sum(n[2] == 4 for n in notes)
    by = defaultdict(list)
    for b, *_ in notes: by[int(b)].append(b - int(b))
    if all(m == ('4', '4') for m in meter):
        for v in by.values():
            s = [round(x * 16) for x in v]
            if max(s) < 16 and all(abs(x * 16 - round(x * 16)) < .12 for x in v): bars[sum(1 << k for k in set(s))].add(name)
    elif all(m in (('12', '8'), ('6', '8')) for m in meter):
        div = 24 if meter[0][0] == '12' else 12
        for b, v in by.items():
            for h in range(div // 12):
                s = {round(x * div) - 12 * h for x in v}; s = {x for x in s if 0 <= x < 12}
                if s: compound[sum(1 << k for k in s)].add(name)
    prev = None
    for i, (b, k, _, root) in enumerate(notes):
        gap = i == 0 or b - notes[i - 1][0] > .45
        if gap: first[minor][k % 7] += 1; prev = 0
        if i and gap: last[minor][notes[i - 1][1] % 7] += 1
        if abs(b * 2 - round(b * 2)) < .02: chordal[minor][IDX[root]][k % 7] += 1
        if i and not gap:
            d = k - notes[i - 1][1]
            if abs(d) <= 7: steps[minor][cls(prev)][notes[i - 1][1] % 7][d + 7] += 1
            prev = d

N = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}
pc = lambda s: (N[s[0]] + s.count('#') - s.count('b')) % 12
moves, loops, hits = defaultdict(set), defaultdict(set), 0
for f in sorted(glob.glob(SRC + '/bb/McGill-Billboard/*/salami_chords.txt')):
    ton, sec, song = 0, '', os.path.basename(os.path.dirname(f)); sections = []
    for l in open(f):
        m = re.match(r'# tonic: (\S+)', l)
        if m: ton = pc(m[1]); continue
        m = re.match(r"^[\d.]+\t(?:[A-Z]'*, ?([a-z\- ]+))?", l)
        if not m or '|' not in l: continue
        if m[1]: sections.append((m[1].strip(), []))
        if not sections: continue
        body = l[l.index('|'):]; rep = re.search(r'x(\d+)', body)
        row = []
        for x in body[:body.rindex('|')].split('|')[1:]:
            c = [(pc(y.split(':')[0]) - ton) % 12 + 12 * y.split(':')[1].startswith(('min', 'hdim', 'dim')) for y in x.split() if ':' in y]
            row.append(tuple(c) if c else (row[-1][-1:] if row else ()))
        sections[-1][1].extend(row * int(rep[1] if rep else 1))
    hits += bool(sections)
    for nm, b in sections:
        seq = [c for x in b for c in x]; seq = [c for i, c in enumerate(seq) if i == 0 or c != seq[i - 1]]
        for a, c in zip(seq, seq[1:]): moves[(a, c)].add(song)
        if nm not in ('verse', 'chorus', 'pre-chorus', 'prechorus', 'refrain'): continue
        flat = [c for x in b for c in (x if len(x) == 2 else x[:1] * 2 if len(x) == 1 else ())]
        for per, div in ((4, 1), (8, 2), (16, 4)):       # half-bar, one-bar and two-bar chords
            for i in range(0, max(0, len(flat) - per + 1), per):
                w = flat[i:i + per]; q = tuple(w[::div])
                if any(w[j] != w[j - j % div] for j in range(per)) or len(set(q)) < 2 or q[:2] == q[2:]: continue
                loops[q].add(song)

out = ['//! Statistics of real chart music. Written by tools/build_hit_tables.py; do not edit.',
       '//! Sources: RS 200 rock corpus v2.1 (de Clercq and Temperley, CC BY 4.0) and the McGill Billboard',
       '//! annotations (Burgoyne, Wild and Fujinaga, CC0). Only patterns shared by several songs are listed.', '']
def table(name, doc, src, least):
    v = sorted(((len(s), m) for m, s in src.items() if len(s) >= least), reverse=True)
    out.append(f'/// {doc}\npub const {name}: &[(u16, u8)] = &[' + ', '.join(f'({m}, {min(n, 255)})' for n, m in v) + '];'); return len(v)
a = table('BARS', 'Melody onsets in one bar of 4/4 (bit = sixteenth) and how many of the songs use them.', bars, 4)
b = table('BARS68', 'The same for one bar of 6/8.', compound, 2)
fmt = lambda x: '[' + ', '.join(fmt(y) if isinstance(y, list) else str(y) for y in x) + ']'
out += ['/// Melodic motion: [major, minor][last move: none, step up, step down, leap up, leap down][degree][move in scale steps + 7].', f'pub const STEPS: [[[[u16; 15]; 7]; 5]; 2] = {fmt(steps)};',
        '/// Degrees on strong beats: [major, minor][degree of the chord root][degree].', f'pub const ON_BEAT: [[[u16; 7]; 7]; 2] = {fmt(chordal)};',
        '/// Degrees that start phrases, and that end them.', f'pub const FIRST: [[u16; 7]; 2] = {fmt(first)};', f'pub const LAST: [[u16; 7]; 2] = {fmt(last)};']
mv = sorted(((k, len(v)) for k, v in moves.items() if len(v) >= 2), key=lambda x: (-x[1], x[0]))
out.append('/// Chord moves (root in semitones, +12 when minor) and how many songs use them.\npub const MOVES: &[(u8, u8, u16)] = &[' + ', '.join(f'({k[0]}, {k[1]}, {n})' for k, n in mv) + '];')
lp = sorted(((k, len(v)) for k, v in loops.items() if len(v) >= 5), key=lambda x: (-x[1], x[0]))
out.append('/// Four-chord loops and how many songs use them.\npub const LOOPS: &[([u8; 4], u16)] = &[' + ', '.join(f'([{", ".join(map(str, k))}], {n})' for k, n in lp) + '];')
out.append(f'/// Songs in the chord corpus.\npub const CHARTED: usize = {hits};')
open(OUT, 'w').write('\n'.join(out) + '\n')
print(a, 'bars,', b, 'compound bars,', len(mv), 'chord moves,', len(lp), 'loops from', hits, 'songs')
D = 'I bII II bIII III IV #IV V bVI VI bVII VII'.split()
print(', '.join(' '.join(D[x % 12] + ('m' if x > 11 else '') for x in k) + f':{n}' for k, n in lp[:60]))
print([f'{m:016b}'[::-1] + f':{n}' for n, m in sorted(((len(s), m) for m, s in bars.items()), reverse=True)[:14]])
