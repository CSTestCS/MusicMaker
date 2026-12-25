#!/usr/bin/env python3
"""Build assets/extra.bnk from public-domain (CC0) sample libraries.

Usage: python3 -I build_extra_bank.py VCSL_DIR VSCO2CE_DIR SFZINSTRUMENTS_DIR out.bnk
  VCSL_DIR            clone of github.com/sgossner/VCSL
  VSCO2CE_DIR         clone of github.com/sgossner/VSCO-2-CE
  SFZINSTRUMENTS_DIR  folder holding clones of sfzinstruments/{ganjo,karoryfer.growlybass,virtuosity_drums}

Every recording is trimmed, its true pitch is measured (libraries disagree on octave names) and corrected,
levels are evened out, and sustained instruments get a crossfaded loop.
"""
import io, json, os, re, struct, sys
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
from multiprocessing import Pool
from pathlib import Path
import numpy as np, soundfile as sf
from scipy.signal import butter, sosfiltfilt

V, O, S = map(Path, sys.argv[1:4])
VI, VA, VC, VM = V / "Idiophones/Struck Idiophones", V / "Aerophones", V / "Chordophones", V / "Membranophones/Struck Membranophones"
PL = V / "Idiophones/Plucked Idiophones"
# id: folder, how (s = sustained and looped, p = plucked/struck), layers soft -> loud as regexes, stereo, release s, max s
P = {
    "upright_piano": (VC / "Zithers/Upright Piano, Knight/Sustains", "p", ["_vl1_", "_vl2_"], 1, .25, 6),
    "harpsi_it": (VC / "Zithers/Harpsichord, Italian/Sustains/stop1", "p", [""], 1, .15, 4),
    "fm_piano": (V / "Electrophones/TX81Z/FM Piano", "p", ["_vl1", "_vl3"], 0, .3, 4),
    "clavisynth": (V / "Electrophones/TX81Z/Clavisynth", "p", ["_vl1", "_vl3"], 0, .15, 3),
    "ren_organ": (VA / "Edge-blown Aerophones/Renaissance Organ/8'", "s", [""], 1, .3, 4),
    "folk_harp": (VC / "Composite Chordophones/Folk Harp", "p", ["_v2_", "_v3_"], 1, .9, 4),
    "strumstick": (VC / "Composite Chordophones/Strumstick/Finger", "p", ["_vl1_", "_vl3_"], 0, .2, 4),
    "dan_tranh": (VC / "Zithers/Dan Tranh/Normal", "p", ["_mf_", "_ff_"], 0, .6, 4),
    "psaltery": (VC / "Zithers/Psaltery, Bowed and Plucked/Pluck", "p", [""], 1, .9, 4),
    "bowed_psaltery": (VC / "Zithers/Psaltery, Bowed and Plucked/LongBow", "s", [""], 1, .7, 4),
    "ganjo": (S / "ganjo/Common", "p", [r"\.wav"], 0, .2, 3.5),
    "kalimba_tz": (PL / "Kalimba, Tanzania", "p", [""], 0, .8, 3),
    "mbira": (PL / "Mbira dzaVadzimu Nyamaropa, Zimbabwe, Low B", "p", [""], 0, .8, 3),
    "balafon": (VI / "Balafon/Traditional Mallet", "p", ["_vl1_", "_vl3_"], 0, .6, 2),
    "xylophone": (VI / "Xylophone/Medium Mallets", "p", ["_pp_", "_ff_"], 0, .5, 2),
    "soft_vibes": (VI / "Vibraphone/Soft Mallets", "p", ["_v1_", "_v2_"], 1, .7, 5),
    "bowed_vibes": (VI / "Vibraphone/Bowed", "s", [""], 1, .9, 5),
    "hand_chimes": (VI / "Hand Chimes", "p", [""], 0, .8, 5),
    "wine_glasses": (V / "Idiophones/Friction Idiophones/Wine Glasses/Sustains/Slow", "s", [""], 1, .8, 5),
    "alto_recorder": (VA / "Edge-blown Aerophones/Baroque Alto Recorder/SusVib", "s", [""], 0, .15, 4),
    "tenor_recorder": (VA / "Edge-blown Aerophones/Baroque Tenor Recorder/SusVib", "s", [""], 0, .15, 4),
    "ocarina": (VA / "Edge-blown Aerophones/Ocarina, Typical/Sustains/SusVib", "s", [""], 0, .15, 4),
    "saxello": (VA / "Reed Aerophones/Saxello/Vibrato", "s", [""], 0, .15, 4),
    "warm_tenor": (VA / "Reed Aerophones/Tenor Saxophone/Vibrato", "s", [""], 0, .15, 4),
    "exp_flute": (O / "Woodwinds/Flute/expvib", "s", ["_1.wav"], 0, .15, 4),
    "piccolo": (O / "Woodwinds/Piccolo/Sus", "s", [""], 0, .15, 3),
    "vib_oboe": (O / "Woodwinds/Oboe/Vib", "s", ["_v1_", "_v3_"], 0, .15, 4),
    "bassoon": (O / "Woodwinds/Bassoon/vib", "s", ["_v2_1"], 0, .15, 4),
    "vib_trumpet": (O / "Brass/Trumpet/susvib", "s", ["_v1_", "_v2_"], 0, .15, 4),
    "straight_trumpet": (O / "Brass/Trumpet/straightM-sus", "s", ["_v3_"], 0, .15, 4),
    "vib_trombone": (O / "Brass/Tenor Trombone/vib", "s", ["_v1_1"], 0, .15, 4),
    "solo_horn": (O / "Brass/F Horn/sus", "s", ["_v1_1", "_v3_1"], 0, .25, 4),
    "mute_horn": (O / "Brass/F Horn/mute", "s", ["_v1_1"], 0, .2, 4),
    "tuba": (O / "Brass/Tuba/sus", "s", ["_v1_", "_v2_"], 0, .15, 4),
    "solo_violin": (O / "Strings/Solo Violin/Arco Vib", "s", ["_p.wav", "_f.wav"], 0, .25, 5),
    "solo_bass": (O / "Strings/Solo Contrabass/SusVib", "s", ["_v1_", "_v3_"], 0, .25, 4),
    "violins": (O / "Strings/Violin Section/susVib", "s", ["_v1", "_v2"], 1, .4, 5),
    "violas": (O / "Strings/Viola Section/susvib", "s", ["_v1_", "_v2_"], 1, .4, 5),
    "cellos": (O / "Strings/Cello Section/susvib", "s", ["_v1_1", "_v3_1"], 1, .4, 5),
    "spiccato": (O / "Strings/Violin Section/Spic", "p", ["_v1_rr1", "_v2_rr1"], 1, .3, 1.2),
    "growly_bass": (S / "karoryfer.growlybass/sustain", "p", None, 0, .12, 5),
}
NOTE = {n: i for i, n in enumerate("C C# D D# E F F# G G# A A# B".split())}
def nominal(name):
    m = re.search(r"(?<![A-Za-z])([A-G]#?)(-?\d)(?![0-9])", name)
    return NOTE[m[1]] + 12 * (int(m[2]) + 1) if m else None

def f0(x, sr, lo=25, hi=4500):
    """Pitch by normalised autocorrelation with a preference for the shortest good period."""
    n = min(len(x), int(sr * .5)); a = x[:n] - x[:n].mean()
    z = np.fft.irfft(np.abs(np.fft.rfft(a, 2 * n)) ** 2)[:n]
    c = np.cumsum(a[::-1] ** 2)[::-1]; e = np.sqrt(c * np.cumsum(a ** 2)[::-1][:n]) + 1e-9; z = z / e
    k0, k1 = max(int(sr / hi), 2), min(int(sr / lo), n - 2)
    w = z[k0:k1]; pk = [i for i in range(1, len(w) - 1) if w[i] >= w[i - 1] and w[i] > w[i + 1]]
    if not pk: return 0, 0
    top = max(w[i] for i in pk); i = next(i for i in pk if w[i] > .9 * top) + k0
    d = (z[i - 1] - z[i + 1]) / (2 * (z[i - 1] - 2 * z[i] + z[i + 1]) - 1e-12)
    return sr / (i + d), top
midi = lambda f: 69 + 12 * np.log2(f / 440)

def cents_near(x, sr, want):
    """Refined pitch near an expected MIDI number, from the strongest of the first three partials."""
    a = int(min(len(x) * .15, .25 * sr)); y = x[a:a + int(1.6 * sr)]; y = y * np.hanning(len(y)); N = 1 << 19
    m = np.abs(np.fft.rfft(y, N)); best = (0, 0.)
    for h, wt in ((1, 1.), (2, .6), (3, .4)):
        c = 440 * 2 ** ((want - 69) / 12) * h
        i0, i1 = int(c * 2 ** (-.9 / 12) * N / sr), int(c * 2 ** (.9 / 12) * N / sr)
        if i1 + 2 >= len(m): break
        i = i0 + int(np.argmax(m[i0:i1])); w = m[i] * wt
        if w > best[0] and i0 < i < i1 - 1: best = (w, 1200 * np.log2(i * sr / N / c))
    return best[1]

def smooth(p, n):
    """Centred moving average."""
    c = np.concatenate([[0], np.cumsum(np.pad(p, (n // 2, n - n // 2)))]); return (c[n:] - c[:-n])[:len(p)] / n

def load(p, stereo, secs):
    x, sr = sf.read(p, always_2d=True, dtype="float64", frames=int((secs + 1.5) * 48000))
    if stereo and x.shape[1] >= 2: x = x[:, :2]
    else: x = x[:, [int(np.argmax((x ** 2).sum(0)))]]
    x = sosfiltfilt(butter(2, 22, "high", fs=sr, output="sos"), x, axis=0)
    h = max(1, sr // 400); e = np.sqrt(np.maximum(smooth((x ** 2).mean(1), h), 0))
    on = max(0, int(np.argmax(e > e.max() * .03)) - int(.004 * sr))
    x = x[on:]; f = int(.002 * sr); x[:f] *= np.linspace(0, 1, f)[:, None]
    return x, sr

def loop(x, sr, secs):
    n = min(len(x) - int(.12 * sr), int(secs * sr)); W = int(.18 * sr)
    if n < int(1.1 * sr): return None
    # hold the level through the looped part
    m = np.sqrt(np.maximum(smooth((x ** 2).mean(1), int(.4 * sr)), 0)) + 1e-9
    s0 = int(min(.45 * sr, n * .3)); g = np.ones(len(x)); g[s0:] = np.clip(m[s0] / m[s0:], .5, 2.5)
    x = x * g[:, None]
    best, mono = (-2, 0, 0), x.mean(1)
    for le in range(n - int(.35 * sr), n, max(1, int(.05 * sr))):
        t = mono[le - W:le]; lo, hi = s0 + W, le - int(.55 * sr)
        if hi <= lo: continue
        seg = mono[lo - W:hi]; N = 1 << int(np.ceil(np.log2(len(seg) + W)))
        cc = np.fft.irfft(np.fft.rfft(seg, N) * np.conj(np.fft.rfft(t, N)))[:len(seg) - W]
        cs = np.concatenate([[0], np.cumsum(seg ** 2)]); en = np.sqrt((cs[W:] - cs[:-W])[:len(cc)] * (t ** 2).sum()) + 1e-9
        r = cc / en; k = int(np.argmax(r))
        if r[k] > best[0]: best = (r[k], lo + k, le)
    c, ls, le = best
    if c < -1: return None
    w = np.linspace(0, 1, W)[:, None]; c = max(c, 0)
    x[le - W:le] = (x[le - W:le] * (1 - w) + x[ls - W:ls] * w) / np.sqrt((1 - w) ** 2 + w ** 2 + 2 * c * w * (1 - w))
    out = np.concatenate([x[:le], x[ls:ls + 256]])
    return out, ls, le, c

def enc(x, sr, q):
    p = np.abs(x).max() + 1e-9; x = x / p * .92; res = []
    for c in range(x.shape[1]):
        b = io.BytesIO(); sf.write(b, x[:, c].astype("float32"), sr, format="OGG", subtype="VORBIS", compression_level=1 - q); res.append(b.getvalue())
    return res, 20 * np.log10(p / .92)

WIDE = {"upright_piano", "folk_harp", "violins", "violas", "cellos", "soft_vibes", "spiccato"}
def pitched(name):
    d, how, layers, stereo, rel, secs = P[name]; files = sorted(d.glob("*.wav"))
    if name == "growly_bass":  # follow the library's own key map
        t = re.sub(r"//.*", "", (S / "karoryfer.growlybass/growlybass_clean.sfz").read_text()); cand = [{}, {}]; g = {}
        for kind, body in re.findall(r"<(group|region)>([^<]*)", t):
            o = dict(re.findall(r"(\w+)=([^\n]+)", body)); o = {k: v.strip() for k, v in o.items()}
            if kind == "group": g = o; continue
            o = {**g, **o}
            if "sustain" not in o["sample"] or "pitch_keycenter" not in o: continue
            k = int(o["pitch_keycenter"]); hv = int(o.get("hivel", 127))
            if hv == 127: cand[1].setdefault(k, S / "karoryfer.growlybass" / o["sample"].replace("\\", "/"))
            elif int(o.get("lovel", 0)) <= 64 <= hv: cand[0].setdefault(k, S / "karoryfer.growlybass" / o["sample"].replace("\\", "/"))
        cand = [c for c in cand if c]
    else:
        cand = []
        for rx in layers:
            c = {}
            for f in files:
                k = nominal(f.stem)
                if k is not None and re.search(rx, f.name): c.setdefault(k, f)
            cand.append(c)
    return assemble(name, cand, how, stereo, rel, secs, name in WIDE)

def assemble(name, cand, how, stereo, rel, secs, wide, q=(.4, .3), split=76, exact=False):
    """Zones and samples for an instrument from its recordings: one {nominal key: file} per layer, soft to loud."""
    log = []
    # one octave offset for the whole instrument, from measured pitch
    off = []
    for k, f in cand[-1].items():
        x, sr = load(f, 0, secs); a = int(min(.12 * sr, len(x) * .1)); hz, r = f0(x[a:, 0], sr)
        if r > .5: off.append(midi(hz) - k)
    base = 12 * round(float(np.median(off)) / 12) if off else 0
    log.append(f"{name}: octave {base:+d} (median {np.median(off):+.2f}, {len(off)} notes)")
    zones, samples = [], []
    for li, c in enumerate(cand):
        ks = sorted(c); keep = []
        for k in ks:
            if not keep or k - keep[-1] >= (4 if wide else 3) or k == ks[-1] and k - keep[-1] >= 2: keep.append(k)
        v = [0, 127] if len(cand) == 1 else ([0, split] if li == 0 else [split + 1, 127])
        for i, k in enumerate(keep):
            x, sr = load(c[k], stereo, secs); root = k + base
            cents = 0. if exact else cents_near(x.mean(1), sr, root)
            if abs(cents) > 85: log.append(f"   {c[k].name}: dropped, {cents:+.0f} cents"); continue
            lp = loop(x, sr, secs) if how == "s" else None
            if lp: x, ls, le, match = lp
            else:
                n = min(len(x), int(secs * sr)); x = x[:n]; ls = le = 0; f = int(min(.4 * n, .5 * sr)); x[n - f:] *= (np.linspace(1, 0, f) ** 1.5)[:, None]
            y = x.mean(1) if x.shape[1] == 1 else np.sqrt((x ** 2).mean(1)); m = y[:int(1.2 * sr)]
            lev = 20 * np.log10(np.sqrt(np.mean(np.sort(np.abs(m))[len(m) // 3:] ** 2)) + 1e-9)
            data, pk = enc(x, sr, q[1] if stereo else q[0])
            att = max(0., 14. + lev - pk) # evens out notes: every zone lands at the same body level
            lo = 0 if i == 0 else (keep[i - 1] + k) // 2 + 1; hi = 127 if i == len(keep) - 1 else (k + keep[i + 1]) // 2
            lo, hi = lo + (base if i else 0), hi + (base if i < len(keep) - 1 else 0)
            if abs(cents) > 45: log.append(f"   {c[k].name}: {cents:+.0f} cents")
            for ch, b in enumerate(data):
                samples.append((b, sr, ls, le))
                zones.append(dict(k=[lo, hi], v=v, s=len(samples) - 1, root=root, tune=round(-cents, 1), scale=100, att=round(att, 2), pan=0 if len(data) == 1 else [-1, 1][ch],
                    loop=1 if lp else 0, env=[.001, .004 if how == "p" else .012, .001, .001, 0, rel], fc=13500, q=0, menv=0, md=1, lo=[0, 0]))
            if lp and match < .4: log.append(f"   {c[k].name}: loop match {match:.2f}")
    m = min(z["att"] for z in zones)
    for z in zones: z["att"] = round(z["att"] - m, 2)
    return name, zones, samples, log

D = S / "virtuosity_drums/Samples/mid"
vd = lambda part, art, *vl: [D / part / f"mid_{part}_{art}_{v}.flac" for v in vl]
r1 = lambda *v: [f"vl{i}_rr1" for i in v]
# kit: GM note -> (files soft -> loud, peak level, pan, max seconds)
KITS = {
    "kit_studio": {
        36: (sorted((D / "kick").glob("*kick*vl*.flac")), 1., 0, .9), 38: (vd("snare", "center", "vl8", "vl16", "vl26", "vl33"), .8, 0, .9), 40: (vd("snare", "rimshot", "vl4"), .8, 0, .9),
        37: (vd("snare", "crossstick", "vl8", "vl15"), .5, 0, .4), 42: (vd("hh", "closed", *r1(1, 2, 3, 4)), .34, .25, .35), 44: (vd("hh", "pedal", *r1(1, 3)), .3, .25, .35), 46: (vd("hh", "open", *r1(1, 2, 3)), .36, .25, 1.6),
        49: (vd("crash", "crash", *r1(1, 2, 3)), .45, -.35, 3.5), 57: (vd("crash", "sizzle", *r1(1, 2, 3)), .42, .35, 3.5), 52: (vd("flatride", "crash", "vl2", "vl4"), .4, .4, 3), 51: (vd("ride", "ride", *r1(1, 2, 3)), .32, .35, 2.4), 53: (vd("ride", "bell", *r1(1, 2)), .32, .35, 2.4),
        41: (vd("ltom", "center", "vl3", "vl7", "vl12"), .7, .3, 1.4), 45: (vd("ltom", "offcenter", "vl3", "vl7", "vl10"), .7, .15, 1.4), 48: (sorted((D / "htom").glob("*_center_*.flac")), .7, -.2, 1.2), 39: ([VI / f"Claps/Clap_rr{i}.wav" for i in (1, 3)], .6, 0, .5),
    },
    "kit_cajon": {
        36: ([VI / f"Cajon/Cajon_hit1_{v}_rr1.wav" for v in ("mp", "f", "fff")], 1., 0, .7), 38: ([VI / f"Cajon/Cajon_hit3_{v}_rr1.wav" for v in ("p", "mp", "f")], .8, 0, .6), 40: ([VI / "Cajon/Cajon_hit3_f_rr2.wav"], .8, 0, .6),
        37: ([VI / f"Cajon/Cajon_hit2_{v}_rr1.wav" for v in ("pp", "mp", "f")], .5, 0, .4), 39: ([VI / "Claps/Clap_rr2.wav", VI / "Claps/Clap_rr5.wav"], .55, 0, .5),
        42: ([VI / "Shaker, Small/Mid_ShakerHighFaster_Down_rr1.wav"], .3, .25, .3), 44: ([VI / "Shaker, Small/Mid_ShakerHighFaster_Up_rr1.wav"], .26, .25, .3), 46: ([VI / "Tambourine 1/Tamb1_Hit_v1_rr1_Mid.wav", VI / "Tambourine 1/Tamb1_Hit_v2_rr1_Mid.wav"], .34, .25, .8),
        49: ([VI / "Tambourine 1/Tamb1_Roll_v3_rr1_Mid.wav"], .4, -.3, 1.6), 51: ([VI / "Triangles/Legacy/3/triangle3_hit_mp.wav"], .2, .35, 2.), 53: ([VI / "Finger Cymbals/Fing_Cymb.wav"], .2, .35, 2.),
        41: ([VM / f"Frame Drum/HDrumL_Hit_{v}_rr1_Sum.wav" for v in ("v2", "v3")], .8, .2, 1.4), 45: ([VM / f"Frame Drum/HDrumS_Hit_{v}_rr1_Sum.wav" for v in ("v2", "v3")], .7, 0, 1.2), 48: ([VM / f"Darbuka/Darbuka_1_hit_{v}_rr1.wav" for v in ("vl1", "vl2")], .7, -.2, .9),
    },
    "perc_live": {
        60: ([VM / f"Bongos/BongoH_Hit1_{v}_rr1_Mid.wav" for v in ("v1", "v2", "v3")], .5, -.25, .6), 61: ([VM / f"Bongos/BongoL_Hit1_{v}_rr1_Mid.wav" for v in ("v1", "v2", "v3")], .5, -.15, .6),
        62: ([VM / f"Conga/Quinto_HitFM1_{v}_rr1_Sum.wav" for v in ("v1", "v2")], .5, .2, .5), 63: ([VM / f"Conga/Quinto_HitN_{v}_rr1_Sum.wav" for v in ("v1", "v2", "v3")], .5, .2, .8), 64: ([VM / f"Conga/Conga_HitN_{v}_rr1_Sum.wav" for v in ("v1", "v2", "v3")], .55, .3, .9),
        70: ([VI / "Shaker, Small/Mid_ShakerDouble_Down_rr1.wav"], .4, -.3, .35), 82: ([VI / "Shaker, Small/Mid_ShakerLowFaster_Down_rr1.wav"], .4, -.3, .35), 69: ([VI / "Cabasa/Cabasa1_Rub_v1_rr1_Mid.wav", VI / "Cabasa/Cabasa1_Rub_v2_rr1_Mid.wav"], .4, -.3, .5),
        54: ([VI / f"Tambourine 1/Tamb1_Hit_{v}_rr1_Mid.wav" for v in ("v1", "v2")], .4, .3, .7), 56: ([VI / f"Cowbells/Cowbell1_Muted_{v}_rr1_Mid.wav" for v in ("v2", "v3")], .4, .25, .5),
        75: ([VI / f"Claves/Claves1_Hit_{v}_rr1_Mid.wav" for v in ("v1", "v2", "v3")], .45, -.25, .5), 76: ([VI / f"Slit Drum/LogDrumHi_MedM_{v}_rr1_Sum.wav" for v in ("v1", "v3")], .5, .2, .7), 77: ([VI / f"Slit Drum/LogDrumLo_MedM_{v}_rr1_Sum.wav" for v in ("v1", "v3")], .5, .2, .8),
        67: ([VI / f"Agogo Bells/Agogo_High_{v}_rr1_Mid.wav" for v in ("v1", "v3")], .35, .3, .9), 68: ([VI / f"Agogo Bells/Agogo_Low_{v}_rr1_Mid.wav" for v in ("v1", "v2")], .35, .3, .9), 73: ([VI / "Guiro/Guiro_Hit_rr1_Mid.wav"], .4, -.2, .4), 74: ([VI / "Guiro/Guiro_Med_rr1_Mid.wav"], .4, -.2, .9),
        81: ([VI / "Triangles/Legacy/3/triangle3_hit_mp.wav"], .25, .35, 2.5), 39: ([VI / "Claps/Clap_rr1.wav"], .5, 0, .5),
        41: ([VM / f"Frame Drum/HDrumL_Hit_{v}_rr1_Sum.wav" for v in ("v2", "v3")], .7, .1, 1.4), 43: ([VM / f"Frame Drum/HDrumL_HitMuted_{v}_rr1_Sum.wav" for v in ("v2", "v3")], .7, .1, 1.), 47: ([VM / f"Frame Drum/HDrumS_Hit_{v}_rr1_Sum.wav" for v in ("v2", "v3")], .65, -.1, 1.2),
        36: ([VM / f"Darbuka/Darbuka_1_hit_{v}_rr1.wav" for v in ("vl1", "vl2")], .7, 0, .9), 38: ([VM / f"Darbuka/Darbuka_3_hit_{v}_rr1.wav" for v in ("vl1", "vl2")], .5, 0, .6), 37: ([VM / f"Darbuka/Darbuka_5_hit_{v}_rr1.wav" for v in ("vl1", "vl2")], .4, 0, .5),
    },
}
# neighbouring GM numbers share a recording at a shifted pitch
SHARE = {"kit_studio": {35: (36, -2), 43: (41, 2), 47: (45, 3), 50: (48, 3)}, "kit_cajon": {35: (36, -2), 43: (41, 3), 47: (45, 3), 50: (48, 3), 57: (49, 2), 52: (49, -3)}, "perc_live": {45: (43, 3), 48: (47, 3), 50: (47, 5), 65: (63, 2), 66: (64, -2), 42: (70, 0), 46: (54, 0), 49: (54, -2)}}

def kit(name):
    zones, samples, log = [], [], []
    for note, (files, level, pan, secs) in KITS[name].items():
        miss = [f for f in files if not Path(f).exists()]
        if miss or not files: log.append(f"{name} {note}: missing {miss or 'files'}")
        files = [f for f in files if Path(f).exists()]
        if len(files) > 4: files = [files[round(i * (len(files) - 1) / 3)] for i in range(4)]
        for i, f in enumerate(files):
            x, sr = load(f, 0, secs); n = min(len(x), int(secs * sr)); x = x[:n]; q = int(.35 * n); x[n - q:] *= (np.linspace(1, 0, q) ** 2)[:, None]
            data, _ = enc(x, sr, .4); samples.append((data[0], sr, 0, 0)); lo, hi = 127 * i // len(files) + 1, 127 * (i + 1) // len(files)
            for key, (src, semis) in [(note, (note, 0))] + [(k, s) for k, s in SHARE[name].items() if s[0] == note]:
                zones.append(dict(k=[key, key], v=[lo, hi], s=len(samples) - 1, root=key, tune=semis * 100, scale=100, att=round(-20 * np.log10(level), 2), pan=pan, loop=0, env=[.001, .001, .001, .001, 0, .3], fc=13500, q=0, menv=0, md=1, lo=[0, 0]))
    return name, zones, samples, log + [f"{name}: {len(samples)} samples"]

def job(n): return kit(n) if n in KITS else pitched(n)
if __name__ == "__main__":
    presets, index, blob = {}, [], bytearray()
    with Pool(4) as pool:
        for name, zones, samples, log in pool.imap(job, list(P) + list(KITS), chunksize=1):
            print("\n".join(log), flush=True); b0, z0 = len(blob), len(index)
            for z in zones: z["s"] += z0
            presets[name] = zones
            for raw, sr, ls, le in samples: index.append(dict(o=len(blob), n=len(raw), rate=sr, ls=ls, le=le)); blob += raw
            print(f"   {len(samples)} samples, {(len(blob) - b0) // 1000} kB")
    j = json.dumps(dict(presets=presets, samples=index), separators=(",", ":")).encode()
    Path(sys.argv[4]).write_bytes(b"SBK1" + struct.pack("<I", len(j)) + j + blob); print("total MB", len(blob) / 1e6, "presets", len(presets))
