#!/usr/bin/env python3
"""Turn the melodies of the RS 200 rock corpus into the lines that examples/judge.rs reads.

Folder layout as in build_hit_tables.py. Songs with a meter other than 4/4 or fewer than 60 notes are left out.
Usage: prepare_corpus.py <folder with the corpora> <out.tsv>, then: cargo run --example judge -- <out.tsv>
"""
import glob, os, re, sys

SRC, OUT = sys.argv[1], sys.argv[2]

def pcs(root, numeral):
    third = 3 if numeral.lstrip('b#')[:1].islower() else 4
    return [root, (root + third) % 12, (root + 7) % 12] + ([(root + 10) % 12] if '7' in numeral else [])

out = []
for f in sorted(glob.glob(SRC + '/nlt/rs200_melody_nlt/*.nlt')):
    name = os.path.basename(f)[:-4]
    har = open(f'{SRC}/rock/rock_corpus_v2-1/rs200_harmony/{name}.har', errors='ignore').read()
    if any(m != ('4', '4') for m in re.findall(r'\[(\d+)/(\d+)\]', har)): continue
    chords = [l.split() for l in open(f'{SRC}/clt/rs200_harmony_clt/{name}.clt')]
    chords = [(float(c[1]), c[2], int(c[3]) % 12, int(c[5])) for c in chords if len(c) >= 7]
    key = lambda b: next((c[3] for c in reversed(chords) if c[0] <= b + 1e-6), chords[0][3])
    mel = [l.split() for l in open(f)]
    mel = [(float(m[1]), int(m[2])) for m in mel if len(m) == 4]
    if len(mel) < 60: continue
    notes = [(round(b * 16), p - key(b), p) for b, p in mel]
    notes = [x for i, x in enumerate(notes) if i == 0 or x[0] != notes[i - 1][0]]
    minor = sum(r % 12 == 3 for _, r, _ in notes) > sum(r % 12 == 4 for _, r, _ in notes)
    ns = ';'.join(f'{t},{min(8, notes[i + 1][0] - t if i + 1 < len(notes) else 8)},{r},{p}' for i, (t, r, p) in enumerate(notes))
    cs = ';'.join(f'{round(b * 16)},{r},' + '.'.join(map(str, pcs(r, n))) for b, n, r, _ in chords)
    out.append('\t'.join([name, str(int(minor)), ns, cs]))
open(OUT, 'w').write('\n'.join(out))
print(len(out), 'songs')
