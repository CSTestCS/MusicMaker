//! Deterministic random streams. Every musical module owns a stream derived from the
//! master seed, its own name and a re-roll counter, so one module can change on its own.

#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
}

fn splitmix(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn hash_str(s: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    splitmix(&mut h)
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut x = seed;
        Rng { s: [splitmix(&mut x), splitmix(&mut x), splitmix(&mut x), splitmix(&mut x)] }
    }
    pub fn stream(master: u64, name: &str, roll: u32) -> Self {
        Rng::new(master ^ hash_str(&format!("{name}#{roll}")).rotate_left(17))
    }
    pub fn next(&mut self) -> u64 {
        let r = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        r
    }
    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    /// Inclusive integer range.
    pub fn int(&mut self, a: i32, b: i32) -> i32 {
        a + (self.next() % (b - a + 1).max(1) as u64) as i32
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
    pub fn weighted_idx(&mut self, w: &[f32]) -> usize {
        let t: f32 = w.iter().map(|x| x.max(0.0)).sum();
        let mut r = self.f() * t;
        for (i, x) in w.iter().enumerate() {
            r -= x.max(0.0);
            if r < 0.0 {
                return i;
            }
        }
        w.iter().rposition(|x| *x > 0.0).unwrap_or(0)
    }
    pub fn weighted<T: Copy>(&mut self, v: &[(T, f32)]) -> T {
        let w: Vec<f32> = v.iter().map(|x| x.1).collect();
        v[self.weighted_idx(&w)].0
    }
    /// Choose an index by exp(score / temperature).
    pub fn softmax(&mut self, scores: &[f32], temp: f32) -> usize {
        let m = scores.iter().cloned().fold(f32::MIN, f32::max);
        let w: Vec<f32> = scores.iter().map(|s| ((s - m) / temp).exp()).collect();
        self.weighted_idx(&w)
    }
    pub fn gauss(&mut self) -> f32 {
        (0..6).map(|_| self.f()).sum::<f32>() / 6.0f32.sqrt() * 3.46 - 4.243
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}
