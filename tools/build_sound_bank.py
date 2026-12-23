#!/usr/bin/env python3
"""Trim an SF3 soundfont to the presets MusicMaker uses.

usage: build_sound_bank.py MuseScore_General_Full.sf3 out.bnk
Layout: "SBK1", u32 json length, json index, then the concatenated Ogg Vorbis samples.
"""
import json, struct, sys

WANT = {  # name: (bank, program)
    "piano": (0, 0), "epiano": (0, 4), "clav": (0, 7), "harpsi": (0, 6), "celesta": (0, 8), "glock": (0, 9),
    "musicbox": (0, 10), "vibes": (0, 11), "marimba": (0, 12), "bells": (0, 14), "organ": (0, 16),
    "rockorgan": (0, 18), "church": (0, 19), "accordion": (0, 21), "harmonica": (0, 22), "nylon": (0, 24),
    "steel": (0, 25), "jazzgtr": (0, 26), "cleangtr": (0, 27), "mutegtr": (0, 28), "overdrive": (0, 29),
    "distgtr": (0, 30), "upright": (0, 32), "fingerbass": (0, 33), "pickbass": (0, 34), "fretless": (0, 35),
    "slapbass": (0, 36), "violin": (0, 40), "cello": (0, 42), "tremolo": (0, 44), "pizz": (0, 45), "harp": (0, 46),
    "timpani": (0, 47), "strings": (0, 48), "slowstrings": (0, 49), "choir": (0, 52), "oohs": (0, 53),
    "trumpet": (0, 56), "trombone": (0, 57), "mutetrumpet": (0, 59), "horns": (0, 60), "brass": (0, 61),
    "sopsax": (0, 64), "altosax": (0, 65), "tenorsax": (0, 66), "oboe": (0, 68), "clarinet": (0, 71),
    "flute": (0, 73), "panflute": (0, 75), "sitar": (0, 104), "banjo": (0, 105), "koto": (0, 107), "kalimba": (0, 108),
    "fiddle": (0, 110), "steeldrum": (0, 114), "taiko": (0, 116), "ukulele": (8, 24), "mandolin": (16, 25),
    "kit_standard": (128, 0), "kit_room": (128, 8), "kit_power": (128, 16), "kit_jazz": (128, 32),
    "kit_brush": (128, 40), "kit_orch": (128, 48),
}
d = open(sys.argv[1], "rb").read()
ch = {}
def walk(a, b):
    while a + 8 <= b:
        i, n = d[a:a + 4], struct.unpack("<I", d[a + 4:a + 8])[0]
        if i in (b"RIFF", b"LIST"): walk(a + 12, a + 8 + n)
        else: ch[i.decode("latin1")] = (a + 8, n)
        a += 8 + n + (n & 1)
walk(0, len(d))
def recs(c, fmt):
    o, n = ch[c]; s = struct.calcsize(fmt)
    return [struct.unpack(fmt, d[o + k:o + k + s]) for k in range(0, n - s + 1, s)]
phdr = recs("phdr", "<20sHHHIII"); pbag = recs("pbag", "<HH"); pgen = recs("pgen", "<Hh")
inst = recs("inst", "<20sH"); ibag = recs("ibag", "<HH"); igen = recs("igen", "<Hh"); shdr = recs("shdr", "<20sIIIIIBbHH")
smpl = ch["smpl"][0]
def zones(bags, gens, a, b, term):
    glob, out = {}, []
    for k in range(a, b):
        g = {o: v for o, v in gens[bags[k][0]:bags[k + 1][0]]}
        if term in g: out.append({**glob, **g})
        elif k == a: glob = g
    return out
rng = lambda v: ((v & 255), (v >> 8) & 255)
used, presets = {}, {}
# Large multisampled presets are thinned: keep these velocity layers (old range -> new range) and every other key zone.
THIN = {"piano": {(3, 74): (0, 84), (75, 107): (85, 127)}, "strings": {(0, 127): (0, 127)}, "slowstrings": {(0, 127): (0, 127)},
        "tremolo": {(0, 127): (0, 127)}, "pizz": {(0, 127): (0, 127)}}
def thin(name, zs):
    if name not in THIN: return zs
    lanes, out = {}, []
    for z in zs:
        v = THIN[name].get(tuple(z["v"]))
        if v: lanes.setdefault((v, z["pan"] > 0), {}).setdefault(tuple(z["k"]), {**z, "v": list(v)})
    for lane in lanes.values():
        ks = sorted(lane)
        for a in range(0, len(ks), 2):
            z = lane[ks[a]]; z["k"] = [ks[a][0], ks[min(a + 1, len(ks) - 1)][1]]; out.append(z)
    return out
def tc(v): return 2 ** (max(v, -12000) / 1200)
for name, (bank, prog) in WANT.items():
    p = next(i for i, h in enumerate(phdr) if h[2] == bank and h[1] == prog)
    zs = []
    for pz in zones(pbag, pgen, phdr[p][3], phdr[p + 1][3], 41):
        ii = pz[41]
        for iz in zones(ibag, igen, inst[ii][1], inst[ii + 1][1], 53):
            G = lambda n, df=0: iz.get(n, df) + pz.get(n, 0)
            k1, k2 = rng(iz.get(43, 0x7f00)); q1, q2 = rng(pz.get(43, 0x7f00)); v1, v2 = rng(iz.get(44, 0x7f00)); w1, w2 = rng(pz.get(44, 0x7f00))
            k1, k2, v1, v2 = max(k1, q1), min(k2, q2), max(v1, w1), min(v2, w2)
            if k1 > k2 or v1 > v2: continue
            if bank == 128: k1, k2 = max(k1, 27), min(k2, 87)
            if k1 > k2: continue
            s = iz[53]; h = shdr[s]
            root = iz.get(58, -1); root = h[6] if root < 0 else root
            zs.append(dict(k=[k1, k2], v=[v1, v2], s=s, root=root, tune=G(51) * 100 + G(52) + h[7], scale=G(56, 100),
                att=round(G(48) * .04, 2), pan=max(-1, min(1, G(17) / 500)), loop=iz.get(54, 0) & 3,
                env=[round(tc(G(n, -12000)), 4) for n in (33, 34, 35, 36)] + [round(min(max(G(37), 0), 1440) / 10, 1), round(tc(G(38, -12000)), 4)],
                fc=G(8, 13500), q=G(9), menv=G(11), ma=round(tc(G(26, -12000)), 4), md=round(tc(G(28, -12000)), 4), ms=G(29),
                excl=iz.get(57, 0), lo=[G(2) + 32768 * G(45), G(3) + 32768 * G(50)]))
    zs = thin(name, zs)
    for z in zs: z["s"] = used.setdefault(z["s"], len(used))
    presets[name] = zs
blob, samples = bytearray(), [None] * len(used)
for s, k in used.items():
    h = shdr[s]; raw = d[smpl + h[1]:smpl + h[2]]
    assert raw[:4] == b"OggS", h
    samples[k] = dict(o=len(blob), n=len(raw), rate=h[5], ls=h[3], le=h[4]); blob += raw
j = json.dumps(dict(presets=presets, samples=samples), separators=(",", ":")).encode()
open(sys.argv[2], "wb").write(b"SBK1" + struct.pack("<I", len(j)) + j + blob)
print("samples", len(samples), "json", len(j), "blob MB", len(blob) / 1e6)
size = {n: sum(samples[s]["n"] for s in {z["s"] for z in zs}) for n, zs in presets.items()}
print(sorted(((v // 1000, k, len(presets[k])) for k, v in size.items()), reverse=True))
