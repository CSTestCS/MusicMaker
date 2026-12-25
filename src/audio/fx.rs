//! Filters, dynamics and space.

use super::*;

/// Zero-delay state-variable filter.
#[derive(Clone, Copy, Default)]
pub struct Svf { a1: f32, a2: f32, a3: f32, k: f32, i1: f32, i2: f32 }
impl Svf {
    pub fn new(f: f32, q: f32) -> Svf { let mut s = Svf::default(); s.set(f, q); s }
    pub fn set(&mut self, f: f32, q: f32) {
        let g = (std::f32::consts::PI * (f / SR).min(0.47)).tan();
        self.k = 1.0 / q.max(0.3);
        self.a1 = 1.0 / (1.0 + g * (g + self.k)); self.a2 = g * self.a1; self.a3 = g * self.a2;
    }
    #[inline]
    fn tick(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.i2;
        let v1 = self.a1 * self.i1 + self.a2 * v3;
        let v2 = self.i2 + self.a2 * self.i1 + self.a3 * v3;
        self.i1 = 2.0 * v1 - self.i1; self.i2 = 2.0 * v2 - self.i2;
        (v1, v2)
    }
    #[inline] pub fn lp(&mut self, x: f32) -> f32 { self.tick(x).1 }
    #[inline] pub fn bp(&mut self, x: f32) -> f32 { self.tick(x).0 * self.k }
    #[inline] pub fn hp(&mut self, x: f32) -> f32 { let (b, l) = self.tick(x); x - self.k * b - l }
}

pub fn each(b: &mut Buf, mut f: impl FnMut(f32, f32) -> (f32, f32)) {
    for (l, r) in b.l.iter_mut().zip(b.r.iter_mut()) { let (x, y) = f(*l, *r); *l = x; *r = y }
}
pub fn highpass(b: &mut Buf, hz: f32) { let (mut a, mut c) = (Svf::new(hz, 0.707), Svf::new(hz, 0.707)); each(b, |l, r| (a.hp(l), c.hp(r))) }
pub fn lowpass(b: &mut Buf, hz: f32) { let (mut a, mut c) = (Svf::new(hz, 0.707), Svf::new(hz, 0.707)); each(b, |l, r| (a.lp(l), c.lp(r))) }
/// Bell boost/cut.
pub fn bell(b: &mut Buf, hz: f32, q: f32, gain_db: f32) { let g = db(gain_db) - 1.0; let (mut a, mut c) = (Svf::new(hz, q), Svf::new(hz, q)); each(b, |l, r| (l + g * a.bp(l), r + g * c.bp(r))) }
pub fn high_shelf(b: &mut Buf, hz: f32, gain_db: f32) { let g = db(gain_db) - 1.0; let (mut a, mut c) = (Svf::new(hz, 0.6), Svf::new(hz, 0.6)); each(b, |l, r| (l + g * a.hp(l), r + g * c.hp(r))) }

pub fn saturate(b: &mut Buf, drive: f32) {
    if drive <= 0.001 { return }
    let g = 1.0 + drive * 6.0; let c = 1.0 / g.tanh();
    each(b, |l, r| ((l * g).tanh() * c * 0.95, (r * g).tanh() * c * 0.95));
}

pub fn chorus(b: &mut Buf, depth: f32, mix: f32) {
    let n = 2048; let (mut dl, mut dr) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut i = 0usize;
    each(b, |l, r| {
        dl[i % n] = l; dr[i % n] = r;
        let t = i as f32 / SR;
        let rd = |d: &[f32], ph: f32, rate: f32| { let del = 600.0 + depth * 260.0 * (std::f32::consts::TAU * (rate * t + ph)).sin(); let p = i as f32 + n as f32 - del; let k = p as usize; let x = p - k as f32; d[k % n] * (1.0 - x) + d[(k + 1) % n] * x };
        let y = if i > n { (rd(&dl, 0.0, 0.6) + 0.5 * rd(&dr, 0.3, 0.83), rd(&dr, 0.25, 0.7) + 0.5 * rd(&dl, 0.6, 0.91)) } else { (0.0, 0.0) };
        i += 1;
        (l * (1.0 - 0.3 * mix) + y.0 * mix * 0.6, r * (1.0 - 0.3 * mix) + y.1 * mix * 0.6)
    });
}

/// Feed-forward compressor with linked stereo detection.
pub fn compress(b: &mut Buf, thr_db: f32, ratio: f32, att_ms: f32, rel_ms: f32, makeup: f32) {
    let (ca, cr) = ((-1.0 / (att_ms * 0.001 * SR)).exp(), (-1.0 / (rel_ms * 0.001 * SR)).exp());
    let mut env = 0.0f32; let m = db(makeup);
    each(b, |l, r| {
        let x = 20.0 * l.abs().max(r.abs()).max(1e-6).log10() - thr_db;
        let want = if x > 3.0 { x * (1.0 - 1.0 / ratio) } else if x > -3.0 { (x + 3.0) * (x + 3.0) / 12.0 * (1.0 - 1.0 / ratio) } else { 0.0 };
        env = if want > env { ca * env + (1.0 - ca) * want } else { cr * env + (1.0 - cr) * want };
        let g = db(-env) * m; (l * g, r * g)
    });
}

/// Look-ahead peak limiter.
pub fn limit(b: &mut Buf, ceil: f32) {
    let la = 128usize; let n = b.len();
    let mut need = vec![1.0f32; n];
    for i in 0..n { let p = b.l[i].abs().max(b.r[i].abs()); if p > ceil { need[i] = ceil / p } }
    // sliding minimum over the look-ahead window
    let mut dq: std::collections::VecDeque<usize> = Default::default();
    let mut g = 1.0f32; let rel = (-1.0 / (0.08 * SR)).exp(); let att = 1.0 - (-6.0 / la as f32).exp();
    for i in 0..n.min(la) { while dq.back().map_or(false, |k| need[*k] >= need[i]) { dq.pop_back(); } dq.push_back(i) }
    for i in 0..n {
        let j = i + la;
        if j < n { while dq.back().map_or(false, |k| need[*k] >= need[j]) { dq.pop_back(); } dq.push_back(j) }
        while dq.front().map_or(false, |k| *k < i) { dq.pop_front(); }
        let m = dq.front().map_or(1.0, |k| need[*k]);
        g = if m < g { g + (m - g) * att } else { m + (g - m) * rel };
        b.l[i] = (b.l[i] * g).clamp(-ceil, ceil); b.r[i] = (b.r[i] * g).clamp(-ceil, ceil);
    }
}

/// Eight-line feedback delay network. Returns the wet signal only.
pub fn reverb(inp: &Buf, secs: f32, damp_hz: f32, pre_ms: f32) -> Buf {
    let size = 0.6 + (secs / 4.0).min(1.2);
    let lens: Vec<usize> = [1433.0f32, 1601.0, 1867.0, 2053.0, 2251.0, 2399.0, 2617.0, 2797.0].iter().map(|x| (x * size) as usize | 1).collect();
    let fb: Vec<f32> = lens.iter().map(|l| 10f32.powf(-3.0 * *l as f32 / SR / secs)).collect();
    let mut lines: Vec<Vec<f32>> = lens.iter().map(|l| vec![0.0; *l]).collect();
    let dc = (-std::f32::consts::TAU * damp_hz / SR).exp();
    let mut lp = [0.0f32; 8];
    // input diffusion
    let ap = [142usize, 107, 379, 277]; let mut apl: Vec<Vec<f32>> = ap.iter().map(|n| vec![0.0; *n]).collect(); let mut apr: Vec<Vec<f32>> = ap.iter().map(|n| vec![0.0; n + 23]).collect();
    let pre = (pre_ms * 0.001 * SR) as usize;
    let mut out = Buf::new(inp.len());
    let mut idx = [0usize; 8];
    for i in 0..inp.len() {
        let (mut l, mut r) = if i >= pre { (inp.l[i - pre], inp.r[i - pre]) } else { (0.0, 0.0) };
        for (k, d) in apl.iter_mut().enumerate() { let n = d.len(); let y = d[i % n]; let v = l + 0.62 * y; d[i % n] = v; l = y - 0.62 * v; let _ = k; }
        for d in apr.iter_mut() { let n = d.len(); let y = d[i % n]; let v = r + 0.62 * y; d[i % n] = v; r = y - 0.62 * v }
        let mut s = [0.0f32; 8]; let mut sum = 0.0;
        for k in 0..8 { let y = lines[k][idx[k]] * fb[k]; lp[k] = y + (lp[k] - y) * dc; s[k] = lp[k]; sum += lp[k] }
        sum *= 0.25; // Householder mixing
        for k in 0..8 { lines[k][idx[k]] = if k % 2 == 0 { l } else { r } + s[k] - sum; idx[k] += 1; if idx[k] == lens[k] { idx[k] = 0 } }
        out.l[i] = (s[0] - s[2] + s[4] - s[6]) * 0.42; out.r[i] = (s[1] - s[3] + s[5] - s[7]) * 0.42;
    }
    out
}

/// Tempo-synced ping-pong delay, wet only.
pub fn delay(inp: &Buf, secs: f32, fb: f32) -> Buf {
    let n = ((secs * SR) as usize).max(64);
    let (mut a, mut b) = (vec![0.0f32; n], vec![0.0f32; n]);
    let (mut hl, mut hr, mut ll, mut lr) = (Svf::new(260.0, 0.7), Svf::new(260.0, 0.7), Svf::new(4200.0, 0.7), Svf::new(4200.0, 0.7));
    let mut out = Buf::new(inp.len());
    for i in 0..inp.len() {
        let k = i % n; let (x, y) = (a[k], b[k]);
        out.l[i] = x; out.r[i] = y;
        a[k] = ll.lp(hl.hp(0.5 * (inp.l[i] + inp.r[i]) + y * fb)); b[k] = lr.lp(hr.hp(x * fb.max(0.35)));
    }
    out
}

/// Integrated loudness in LUFS (BS.1770 weighting and gating).
pub fn loudness(b: &Buf) -> f32 {
    // K-weighting: high shelf then high-pass (coefficients for 44.1 kHz)
    let (b0, b1, b2, a1, a2) = (1.530_841_2f64, -2.650_979_7, 1.169_079, -1.663_655_1, 0.712_595_4);
    let (c1, c2) = (-1.989_169_67f64, 0.989_199_06);
    let hop = 4410usize; let nb = b.len() / hop;
    let mut pw = vec![0.0f64; nb.max(1)];
    for ch in [&b.l, &b.r] {
        let (mut x1, mut x2, mut y1, mut y2, mut z1, mut z2) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, s) in ch.iter().enumerate() {
            let x = *s as f64; let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            let z = y - 2.0 * y1 + y2 - c1 * z1 - c2 * z2;
            x2 = x1; x1 = x; y2 = y1; y1 = y; z2 = z1; z1 = z;
            if i / hop < pw.len() { pw[i / hop] += z * z / hop as f64 }
        }
    }
    let bl: Vec<f64> = pw.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
    let l = |p: f64| -0.691 + 10.0 * p.max(1e-12).log10();
    let g: Vec<f64> = bl.iter().cloned().filter(|p| l(*p) > -70.0).collect();
    if g.is_empty() { return -70.0 }
    let rel = l(g.iter().sum::<f64>() / g.len() as f64) - 10.0;
    let h: Vec<f64> = g.into_iter().filter(|p| l(*p) > rel).collect();
    l(h.iter().sum::<f64>() / h.len().max(1) as f64) as f32
}

/// A guitar amplifier and speaker cabinet for a dry electric guitar, one channel. All strings go through one valve stage together,
/// as in a real amplifier, so fifths and octaves lock into a single sound.
pub fn amp(x: &mut [f32], gain: f32, dark_hz: f32) {
    // Even out the input so that the amount of drive does not depend on the part.
    let mut lv: Vec<f32> = x.chunks(2048).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).filter(|x| *x > 1e-4).collect();
    if lv.is_empty() { return }
    lv.sort_by(f32::total_cmp); let k = 0.25 / lv[lv.len() * 3 / 4];
    let f = |hz: f32, q: f32| Svf::new(hz, q);
    let soft = |x: f32| { let x = x.clamp(-3.0, 3.0); x * (27.0 + x * x) / (27.0 + 9.0 * x * x) };
    let (hot, bias) = (1.0 + gain * 0.15, soft(0.12));
    let sat = |x: f32| soft((soft(x * gain + 0.12) - bias) * hot);
    let (mut tight, mut mid, mut dc, mut air) = (f(90.0, 0.707), f(750.0, 0.7), f(75.0, 0.707), f(9000.0, 0.707));
    // Speaker: a thump near 110 Hz, less mud, a bite around 3 kHz, no real treble.
    let (mut thump, mut mud, mut bite, mut cab1, mut cab2) = (f(110.0, 1.0), f(420.0, 0.8), f(3000.0, 0.9), f(dark_hz, 0.707), f(dark_hz * 1.15, 0.707));
    let (g_mid, g_thump, g_mud, g_bite) = (db(5.0) - 1.0, db(2.5) - 1.0, db(-4.0) - 1.0, db(8.0) - 1.0);
    let mut prev = 0.0;
    for v in x {
        let a = tight.hp(*v * k); let a = a + g_mid * mid.bp(a);
        // Two points per sample keep the worst of the aliasing out.
        let y = 0.5 * (sat(0.5 * (a + prev)) + sat(a)); prev = a;
        let y = dc.hp(air.lp(y));
        let y = y + g_thump * thump.bp(y); let y = y + g_mud * mud.bp(y); let y = y + g_bite * bite.bp(y);
        *v = cab2.lp(cab1.lp(y));
    }
}
