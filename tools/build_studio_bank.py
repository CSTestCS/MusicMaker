#!/usr/bin/env python3
"""Build assets/studio.bnk: guitars, electric pianos, organs, saxophones, basses, synthesizers and drum kits.

Usage: python3 -I build_studio_bank.py FREEPATS_DIR SFZINSTRUMENTS_DIR out.bnk [only these ...]
  FREEPATS_DIR        folder with one folder per unpacked FreePats archive (freepats.zenvoid.org, SFZ versions)
  SFZINSTRUMENTS_DIR  folder holding clones from github.com/sfzinstruments: bearsax, emilyguitar, epianos, gogodze, meatbass, mtgsax,
                      naked, pastabass, weresax

Works like build_extra_bank.py, whose signal processing it uses, but reads the libraries' own SFZ key maps.
"""
import importlib.util, json, os, re, struct, sys
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
from multiprocessing import Pool
from pathlib import Path
import numpy as np, soundfile as sf
spec = importlib.util.spec_from_file_location("extra", Path(__file__).with_name("build_extra_bank.py"))
X = importlib.util.module_from_spec(spec); spec.loader.exec_module(X)
F, S = Path(sys.argv[1]), Path(sys.argv[2])

def key(v):
    if re.fullmatch(r"-?\d+", v): return int(v)
    m = re.fullmatch(r"([A-Ga-g])([#b]?)(-?\d)", v); return X.NOTE[m[1].upper()] + {"#": 1, "b": -1, "": 0}[m[2]] + 12 * (int(m[3]) + 1)

def sfz(path):
    """All regions of an SFZ file with inherited opcodes, following #include and #define."""
    root, defs, lines = path.parent, {}, []
    def walk(p):
        for l in p.read_text("latin1").splitlines():
            l = l.split("//")[0].rstrip()
            m = re.match(r'\s*#include\s+"([^"]+)"', l)
            if m:
                q = root / sub(m[1]).replace("\\", "/")
                if q.exists(): walk(q)
                continue
            for a, b in re.findall(r"#define\s+(\$\w+)\s+(\S+)", l): defs[a] = b
            lines.append(sub(re.sub(r"#define\s+\$\w+\s+\S+", "", l)))
    def sub(l):
        for _ in range(3):
            if "$" not in l: break
            for a in sorted(defs, key=len, reverse=True): l = l.replace(a, defs[a])
        return l
    walk(path)
    lv, order, out, ctl = {}, ["global", "master", "group", "region"], [], {}
    for kind, body in re.findall(r"<(\w+)>([^<]*)", "\n".join(lines)):
        o = {k: v.strip() for k, v in re.findall(r"(\w+)=(.*?)(?=\s+\w+=|\s*\n|\s*$)", body)}
        if kind == "control": ctl.update(o); continue
        if kind not in order: continue
        i = order.index(kind); lv[kind] = o
        for x in order[i + 1:]: lv.pop(x, None)
        if kind == "region":
            r = {}
            for x in order: r.update(lv.get(x, {}))
            if "sample" in r and not r["sample"].startswith("*"): r["file"] = root / (ctl.get("default_path", "") + r["sample"]).replace("\\", "/"); out.append(r)
    cc = {}
    for k, v in ctl.items():
        m = re.fullmatch(r"set_(hd)?cc(\d+)", k)
        if m: cc[m[2]] = float(v) * (127 if m[1] else 1)
    def on(r):
        if r.get("trigger", "attack") not in ("attack", "first") or float(r.get("lorand", 0)) > 0 or int(r.get("seq_position", 1)) > 1: return False
        for k, v in r.items():
            m = re.fullmatch(r"(lo|hi)cc(\d+)", k)
            if m and (cc.get(m[2], 0) < float(v) if m[1] == "lo" else cc.get(m[2], 0) > float(v)): return False
        return "sw_last" not in r or r.get("sw_last") == r.get("sw_default", r["sw_last"])
    return [r for r in out if on(r)]

def one(d, pattern="*.sfz"):
    f = sorted(d.rglob(pattern)); assert f, d; return f[0]
def mapped(path, vels):
    """One {key: file} per velocity asked for."""
    rs = sfz(path); cand = []
    for v in vels:
        c = {}
        for r in rs:
            if int(r.get("lovel", 0)) <= v <= int(r.get("hivel", 127)):
                k = r.get("pitch_keycenter") or r.get("key") or r.get("lokey")
                if k and not re.search("tap|scratch|slap|noise|mute", r["file"].name): c.setdefault(key(k), r["file"])
        cand.append(c)
    return cand
FLAT = re.compile(r"^([a-g])(b?)(-?\d)")
def named(d, *rx):
    """Files called like eb2_vl1_rr1.wav."""
    cand = []
    for r in rx:
        c = {}
        for f in sorted(d.glob("*.wav")):
            m = FLAT.match(f.name)
            if m and re.search(r, f.name): c.setdefault(X.NOTE[m[1].upper()] - len(m[2]) + 12 * (int(m[3]) + 1), f)
        cand.append(c)
    return cand

MS = "mtgsax/MTG Solo Saxophones"
fp = lambda n, *v: (lambda: mapped(one(F / n), v or (100,)))
# id: recordings, how (s = sustained and looped, p = plucked/struck), stereo, release s, max s, wide steps
P = {
    "wurli": (lambda: mapped(S / "epianos/Wurlitzer EP200/Wurlitzer EP200.sfz", (60, 115)), "p", 0, .16, 5, 1),
    "pianet": (lambda: mapped(S / "epianos/Pianet T/Pianet T.sfz", (60, 115)), "p", 0, .16, 5, 1),
    "stage_piano": (lambda: mapped(S / "epianos/CP80/CP80.sfz", (60, 115)), "p", 1, .2, 5, 1),
    "old_piano": (fp("PianoFB", 60, 115), "p", 1, .2, 4.5, 1),
    "perc_organ": (fp("PercussiveOrganEmulation"), "s", 1, .06, 3.5, 1),
    "leslie_organ": (fp("RockOrganEmulation"), "s", 1, .08, 4.5, 1),
    "button_acc": (fp("ButtonAccordionHN"), "s", 0, .1, 3, 0),
    "spanish_gtr": (fp("SpanishClassicalGuitar", 60, 115), "p", 0, .2, 4, 0),
    "tenor_uke": (fp("Ukulele"), "p", 0, .2, 2.5, 0),
    "flat_gtr": (lambda: named(S / "emilyguitar/notes", "_mp_rr1", "_f_rr1"), "p", 0, .12, 5, 0),
    "bridge_gtr": (fp("EGuitarFSBS-clean-bridge"), "p", 0, .14, 5, 0),
    "neck_gtr": (fp("EGuitarFSBS-jazz-bridge"), "p", 0, .14, 4, 0),
    "drive_gtr": (fp("EGuitarFSBS-dist2", 60, 115), "p", 0, .12, 6, 0),
    "lead_gtr": (fp("EGuitarFSBS-dist1", 115), "p", 0, .14, 7, 0),
    "hang": (fp("Hang-D-minor"), "p", 1, 1.2, 4, 0),
    "breathy_alto": (lambda: named(S / "weresax/Samples/alto", "_p_rr1_cnd", "_f_rr1_cnd"), "s", 0, .12, 3.5, 0),
    "solo_tenor": (lambda: mapped(S / MS / "MTG Tenor Sax (NL).sfz", (100,)), "s", 0, .12, 3.5, 0),
    "solo_soprano": (lambda: mapped(S / MS / "MTG Soprano Sax (NL).sfz", (100,)), "s", 0, .12, 3.5, 0),
    "bari_sax": (lambda: named(S / "bearsax/Samples", "_looped_p", "_looped_f"), "s", 0, .1, 3, 0),
    "round_wound": (lambda: named(S / "pastabass/samples/spaghetti", "_vl1_rr1", "_vl2_rr1"), "p", 0, .09, 4, 0),
    "bridge_pick": (lambda: named(S / "pastabass/samples/linguine", "_vl1_rr1", "_vl2_rr1"), "p", 0, .09, 4, 0),
    "flat_bass": (lambda: named(S / "pastabass/samples/fetuccine", "_vl2_rr1", "_vl4_rr1"), "p", 0, .09, 4, 0),
    "mute_bass": (lambda: named(S / "pastabass/samples/tagliatelle", "_vl1_rr1", "_vl2_rr1"), "p", 0, .08, 2, 0),
    "double_bass": (lambda: named(S / "meatbass/Samples/pizz", "_vl2_rr1", "_vl4_rr1"), "p", 0, .12, 3.5, 0),
    "lately_bass": (fp("LatelyBass"), "p", 0, .06, 3.5, 0),
    "rubber_bass": (fp("SynthBass1"), "s", 0, .07, 3, 0),
    "round_bass": (fp("SynthBass2"), "s", 0, .07, 3, 0),
    "analog_brass": (fp("SynthBrass1"), "s", 1, .18, 4, 1),
    "power_brass": (fp("SynthBrass2"), "s", 1, .18, 4, 1),
    "analog_strings": (fp("SynthStrings1"), "s", 1, .5, 5, 1),
    "wide_strings": (fp("SynthStrings2"), "s", 1, .5, 5, 1),
    "sweep_pad": (fp("SweepPad"), "s", 1, .9, 6, 1),
    "newage_pad": (fp("NewAge"), "s", 1, .8, 5, 1),
    "bowed_pad": (fp("SynthPadBowed"), "s", 1, .9, 5, 1),
    "choir_pad": (fp("SynthPadChoir"), "s", 1, .7, 5, 1),
}
# electronic sources are in tune by construction; vibrato and rotating speakers would only mislead the measurement
EXACT = {"perc_organ", "leslie_organ", "lately_bass", "rubber_bass", "round_bass", "analog_brass", "power_brass", "analog_strings", "wide_strings", "sweep_pad", "newage_pad", "bowed_pad", "choir_pad"}
def inst(name):
    make, how, stereo, rel, secs, wide = P[name]
    c = [x for x in make() if x]
    if len(c) > 1 and c[0] == c[1]: c = c[:1]
    return X.assemble(name, c, how, stereo, rel, secs, bool(wide), q=(.4, .25), exact=name in EXACT)

# kits: GM note -> (level, pan, seconds, layers); every layer is a list of (file, dB) microphones that are mixed
def naked():
    rs = sfz(S / "naked/Wilkinson Audio/Naked Drums/User/Naked Drums GM.sfz"); out = {}
    want = {36: (1., 0, .9), 37: (.5, 0, .5), 38: (.9, 0, .9), 40: (.9, 0, .9), 42: (.34, .25, .4), 44: (.3, .25, .4), 46: (.38, .25, 1.6), 49: (.48, -.35, 3), 57: (.48, .35, 3), 52: (.42, .4, 2.4),
            51: (.32, .35, 2.2), 53: (.32, .35, 2.2), 55: (.4, -.2, 1.6), 41: (.8, .35, 1.5), 43: (.8, .25, 1.5), 45: (.78, .1, 1.3), 47: (.75, -.05, 1.3), 48: (.75, -.2, 1.2)}
    for k, (lev, pan, secs) in want.items():
        layers = []
        for v in (45, 85, 122):
            mics = {}
            for r in rs:
                lo, hi = key(r.get("lokey", r.get("key", "0"))), key(r.get("hikey", r.get("key", "127")))
                if lo <= k <= hi and int(r.get("lovel", 0)) <= v <= int(r.get("hivel", 127)): mics.setdefault(re.sub(r"_.*", "", r["file"].name), (r["file"], float(r.get("volume", 0))))
            if mics: layers.append(list(mics.values()))
        if layers: out[k] = (lev, pan, secs, layers)
    return out, {35: (36, -2), 50: (48, 3), 39: (37, 0), 59: (51, 1)}
def vintage():
    d = S / "gogodze/Samples"; out = {}
    def hit(part, vls, mics): return [[(d / m / f"{part}_vl{v}_rr1.wav", g) for m, g in mics] for v in vls]
    top = [("oh_mic", 0), ("retro_mic", -4)]
    for k, (part, vls, mics, lev, pan, secs) in {
        36: ("ks", (2, 4, 6), [("kick_mic", 0), ("retro_mic", -4)], 1., 0, .8), 38: ("sc", (2, 4, 6), [("snare_mic", 0), ("oh_mic", -3)], .85, 0, .8), 40: ("se", (2, 5), [("snare_mic", 0), ("oh_mic", -3)], .85, 0, .8), 37: ("ss", (2, 4), [("snare_mic", 0), ("oh_mic", -3)], .5, 0, .5),
        42: ("hc", (2, 3, 4), top, .34, .25, .35), 44: ("hf", (1, 3), top, .3, .25, .35), 46: ("ho", (2, 4), top, .36, .25, 1.4), 41: ("tl", (2, 4), top, .75, .3, 1.2), 45: ("tm", (2, 4), top, .75, .1, 1.2), 48: ("th", (2, 4), top, .72, -.2, 1.1)}.items():
        out[k] = (lev, pan, secs, hit(part, vls, mics))
    # this kit has no cymbals of its own: borrow them from the rock kit
    n = naked()[0]
    for k in (49, 57, 51, 53, 52): out[k] = n[k]
    return out, {35: (36, -2), 43: (41, 2), 47: (45, 3), 50: (48, 3), 39: (37, 0)}
def analog():
    d = one(F / "SynthesizerPercussion").parent / "samples"
    names = {36: ("Kick04", 1., 0, 1), 35: ("Kick06", 1., 0, 1), 38: ("Snare09", .8, 0, .7), 40: ("Snare14", .8, 0, .7), 42: ("ClosedHiHat01-01", .3, .2, .3), 44: ("ClosedHiHat02-01", .3, .2, .3), 46: ("OpenHiHat02-01", .34, .2, 1), 41: ("LowTom02-01", .75, .3, 1), 45: ("MidTom02-01", .75, 0, 1), 48: ("HighTom02-01", .75, -.2, 1),
             39: ("Clap01", .6, 0, .6), 70: ("Shaker04", .3, -.3, .3), 75: ("Claves01", .4, -.2, .4), 49: ("Cymbal02", .42, -.3, 3), 51: ("Cymbal01-01", .3, .3, 2)}
    out = {}
    for k, (n, lev, pan, secs) in names.items():
        f = sorted(d.glob(n + "*"))
        if f: out[k] = (lev, pan, secs, [[(f[0], 0)]])
        else: print("analog kit has no", n, [x.stem for x in d.glob("*")])
    return out, {43: (41, 3), 47: (45, 3), 50: (48, 3), 37: (75, 0), 53: (51, 3), 57: (49, 2), 52: (49, -2), 54: (70, 2), 82: (70, 0)}
KITS = {"kit_rock": naked, "kit_vintage": vintage, "kit_analog": analog}

def mix(mics, secs):
    acc, rate = None, 0
    for f, g in mics:
        x, sr = sf.read(f, always_2d=True, frames=int((secs + 1) * 48000)); x = x.mean(1) * 10 ** (g / 20)
        if acc is None: acc, rate = x, sr
        else: n = max(len(acc), len(x)); acc = np.pad(acc, (0, n - len(acc))) + np.pad(x, (0, n - len(x)))
    x = X.sosfiltfilt(X.butter(2, 25, "high", fs=rate, output="sos"), acc)
    e = np.abs(x); on = max(0, int(np.argmax(e > e.max() * .06)) - int(.002 * rate)); x = x[on:on + int(secs * rate)]
    f = int(.001 * rate); x[:f] *= np.linspace(0, 1, f); q = int(.35 * len(x)); x[len(x) - q:] *= np.linspace(1, 0, q) ** 2
    return x[:, None], rate
def kit(name):
    hits, share = KITS[name](); zones, samples = [], []
    for note, (level, pan, secs, layers) in hits.items():
        n = len(layers)
        for i, mics in enumerate(layers):
            x, sr = mix(mics, secs); data, _ = X.enc(x, sr, .4); samples.append((data[0], sr, 0, 0)); lo, hi = 127 * i // n + 1, 127 * (i + 1) // n
            for k, semis in [(note, 0)] + [(k, s) for k, (src, s) in share.items() if src == note and k not in hits]:
                zones.append(dict(k=[k, k], v=[lo, hi], s=len(samples) - 1, root=k, tune=semis * 100, scale=100, att=round(-20 * np.log10(level), 2), pan=pan, loop=0, env=[.001, .001, .001, .001, 0, .3], fc=13500, q=0, menv=0, md=1, lo=[0, 0]))
    return name, zones, samples, [f"{name}: {len(samples)} samples, notes {sorted({z['k'][0] for z in zones})}"]

def job(n): return kit(n) if n in KITS else inst(n)
if __name__ == "__main__":
    only = sys.argv[4:]; todo = [n for n in list(P) + list(KITS) if not only or n in only]
    presets, index, blob = {}, [], bytearray()
    with Pool(4) as pool:
        for name, zones, samples, log in pool.imap(job, todo, chunksize=1):
            print("\n".join(log), flush=True); b0, z0 = len(blob), len(index)
            for z in zones: z["s"] += z0
            presets[name] = zones
            for raw, sr, ls, le in samples: index.append(dict(o=len(blob), n=len(raw), rate=sr, ls=ls, le=le)); blob += raw
            print(f"   {len(samples)} samples, {(len(blob) - b0) // 1000} kB, keys {min(z['root'] for z in zones)}-{max(z['root'] for z in zones)}")
    j = json.dumps(dict(presets=presets, samples=index), separators=(",", ":")).encode()
    Path(sys.argv[3]).write_bytes(b"SBK1" + struct.pack("<I", len(j)) + j + blob); print("total MB", len(blob) / 1e6, "presets", len(presets))
