#!/usr/bin/env python3
"""Build one singing-voice unit bank from a CMU ARCTIC speaker.

usage: build_voice_bank.py <wav dir> <lab dir> <out.vbk> <f0 floor> <f0 ceil> [cache.npz]

For every diphone (middle of phone A -> middle of phone B) the best recording is
chosen and stored as WORLD-style parameters: a 56-band mel log spectrum plus
5 aperiodicity bands every 5 ms. Steady "sustain" units are stored per vowel.
Needs: numpy, pyworld, soundfile.
"""
import glob, os, struct, sys, zlib
import numpy as np
import pyworld as pw
import soundfile as sf

NB, NAP, HOP = 56, 5, 0.005
VOWELS = "aa ae ah ao aw ax ay eh er ey ih iy ow oy uh uw".split()
VOICED_C = "m n ng l r w y".split()
STOPS = "p t k b d g ch jh".split()
CUT = {**{p: .38 for p in "ay oy aw".split()}, **{p: .42 for p in "ey ow".split()}, **{p: .3 for p in STOPS}}
mel = lambda f: 2595 * np.log10(1 + f / 700)
imel = lambda m: 700 * (10 ** (m / 2595) - 1)
CENTERS = imel(np.linspace(mel(0), mel(8000), NB))
AP_EDGES = [0, 1000, 2000, 4000, 6000, 8000]


def analyse(wav, lo, hi):
    x, fs = sf.read(wav)
    x = x.astype(np.float64)
    f0, t = pw.dio(x, fs, f0_floor=lo, f0_ceil=hi, frame_period=5.0)
    f0 = pw.stonemask(x, f0, t, fs)
    sp = pw.cheaptrick(x, f0, t, fs, f0_floor=71.0)
    ap = pw.d4c(x, f0, t, fs)
    fr = np.arange(sp.shape[1]) * fs / 2 / (sp.shape[1] - 1)
    logsp = 10 * np.log10(sp + 1e-14)
    k = np.searchsorted(fr, CENTERS).clip(1, len(fr) - 1)
    w = ((CENTERS - fr[k - 1]) / (fr[k] - fr[k - 1])).astype(np.float32)
    bands = logsp[:, k - 1] * (1 - w) + logsp[:, k] * w
    aps = np.stack([ap[:, (fr >= a) & (fr < b)].mean(1) for a, b in zip(AP_EDGES, AP_EDGES[1:])], 1)
    return bands.astype(np.float32), aps.astype(np.float32), (f0 > 0)


def main():
    wavd, labd, out, lo, hi = sys.argv[1:6]
    cache = sys.argv[6] if len(sys.argv) > 6 else None
    utts = []
    if cache and os.path.exists(cache):
        z = np.load(cache)
        B, A, V, off = z["B"], z["A"], z["V"], z["off"]
    else:
        Bs, As, Vs, off = [], [], [], [0]
        for lab in sorted(glob.glob(labd + "/*.lab")):
            b, a, v = analyse(f"{wavd}/{os.path.basename(lab)[:-4]}.wav", float(lo), float(hi))
            Bs.append(b); As.append(a); Vs.append(v); off.append(off[-1] + len(b))
        B, A, V, off = np.concatenate(Bs), np.concatenate(As), np.concatenate(Vs), np.array(off)
        if cache:
            np.savez(cache, B=B, A=A, V=V, off=off)
    # phones: (name, start frame, end frame, cut frame) in global frame index
    phones = []
    for u, lab in enumerate(sorted(glob.glob(labd + "/*.lab"))):
        t0, seq = 0.0, []
        for line in open(lab):
            p = line.split()
            if len(p) < 3 or p[0] == "#":
                continue
            t1 = float(p[0]); nm = p[2]
            nm = {"ssil": "pau", "h#": "pau"}.get(nm, nm)
            s, e = off[u] + int(t0 / HOP), min(off[u] + int(t1 / HOP), off[u + 1] - 1)
            t0 = t1
            if e - s < 2:
                e = min(s + 2, off[u + 1] - 1)
            seq.append((nm, s, e, int(s + (e - s) * CUT.get(nm, .5))))
        phones.append(seq)
    allp = {}
    for seq in phones:
        for p in seq:
            allp.setdefault(p[0], []).append(p)
    names = sorted(allp)
    stats = {}
    for n, ps in allp.items():
        c = np.array([B[p[3]] for p in ps]); d = np.array([p[2] - p[1] for p in ps])
        # Singing uses clear, full vowels: centre the statistics on the longer, louder ones.
        if n in VOWELS and len(ps) > 40:
            keep = (d >= np.percentile(d, 50)) & (c.mean(1) >= np.percentile(c.mean(1), 40))
            c = c[keep]
        stats[n] = (np.median(c, 0), max(1., np.median(d)), max(1.5, d.std()))
    cand = {}
    for seq in phones:
        for a, b in zip(seq, seq[1:]):
            cand.setdefault((a[0], b[0]), []).append((a, b))
    units = []
    for (na, nb), cs in sorted(cand.items()):
        best = None
        for a, b in cs:
            sc = 0.
            for p in (a, b):
                m, md, sd = stats[p[0]]
                if p[0] == "pau":
                    continue
                r = B[p[3]] - m; lvl = r.mean()
                sc += np.sqrt(((r - lvl) ** 2).mean()) / 4 + abs(lvl) / 10
                want = md * (1.25 if p[0] in VOWELS else 1.0)
                sc += .6 * abs((p[2] - p[1]) - want) / sd
                if (p[0] in VOWELS or p[0] in VOICED_C) and not V[p[1]:p[2]].mean() > .8:
                    sc += 3
            if best is None or sc < best[0]:
                best = (sc, a, b)
        _, a, b = best
        s, e, bd = a[3], b[3], a[2]
        if na == "pau": s = max(s, bd - 12)
        if nb == "pau": e = min(e, bd + 24)
        s, e = min(s, bd - 1), max(e, bd + 1)
        s, e = max(s, e - 90) if e - s > 90 else s, e
        # level the ends towards the phone average so joins are smooth
        fr = B[s:e + 1].copy()
        la = 0 if na == "pau" else np.clip(stats[na][0].mean() - fr[0].mean(), -9, 9)
        lb = 0 if nb == "pau" else np.clip(stats[nb][0].mean() - fr[-1].mean(), -9, 9)
        fr += (.8 * np.linspace(la, lb, len(fr)))[:, None]
        units.append((names.index(na), names.index(nb), max(1, bd - s), fr, A[s:e + 1], V[s:e + 1]))
    sus = []
    for v in [n for n in names if n in VOWELS or n in VOICED_C]:
        m = stats[v][0]; best = None
        frac = CUT.get(v, .5)
        for p in allp[v]:
            L = p[2] - p[1]
            if L < 14: continue
            n = min(20, max(8, int(L * .35)))
            s = int(p[1] + L * frac - n / 2)
            if s < p[1] or s + n > p[2]: continue
            f = B[s:s + n]
            if V[s:s + n].mean() < 1: continue
            r = f.mean(0) - m
            sc = np.abs(np.diff(f, axis=0)).mean() * 2 + np.sqrt(((r - r.mean()) ** 2).mean()) / 3 + abs(r.mean()) / 10 - n * .03
            sc += A[s:s + n, :3].mean() * 4
            if best is None or sc < best[0]: best = (sc, s, n)
        if best:
            _, s, n = best
            fr = B[s:s + n] + (m.mean() - B[s:s + n].mean())
            sus.append((names.index(v), fr, A[s:s + n]))
    o = bytearray()
    o += struct.pack("<4sHHHH", b"VBK1", NB, NAP, len(names), 0)
    for n in names:
        o += n.encode().ljust(4, b"\0") + struct.pack("<H", int(stats[n][1]))
    enc = lambda f, a, v: np.concatenate([((f + 130) * 2).round().clip(0, 255), (a * 255).round().clip(0, 255), v[:, None] * 1], 1).astype(np.uint8)
    o += struct.pack("<HH", len(units), len(sus))
    frames = []
    for a, b, bd, f, ap, v in units:
        o += struct.pack("<BBHH", a, b, bd, len(f)); frames.append(enc(f, ap, v))
    for p, f, ap in sus:
        o += struct.pack("<BBH", p, 0, len(f)); frames.append(enc(f, ap, np.ones(len(f), bool)))
    F = np.concatenate(frames)
    o += F.T.tobytes()  # column order compresses better
    open(out, "wb").write(struct.pack("<I", len(o)) + zlib.compress(bytes(o), 9))
    print(out, "phones", len(names), "diphones", len(units), "sustains", len(sus), "frames", len(F), "bytes", os.path.getsize(out))


main()
