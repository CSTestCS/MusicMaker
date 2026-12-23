//! Sound: instruments, effects, stems and the master mix.
pub mod drums;
pub mod fx;
pub mod import;
pub mod instruments;
pub mod mix;
pub mod sampler;
pub mod synth;

pub const SR: f32 = 44100.0;

/// Interleaved-free stereo buffer.
#[derive(Clone, Default)]
pub struct Buf { pub l: Vec<f32>, pub r: Vec<f32> }
impl Buf {
    pub fn new(n: usize) -> Buf { Buf { l: vec![0.0; n], r: vec![0.0; n] } }
    pub fn len(&self) -> usize { self.l.len() }
    pub fn is_empty(&self) -> bool { self.l.is_empty() }
    pub fn add(&mut self, o: &Buf, at: usize, g: f32) {
        let at = at.min(self.len());
        let n = o.len().min(self.len() - at);
        for (d, s) in self.l[at..].iter_mut().zip(&o.l[..n]) { *d += s * g }
        for (d, s) in self.r[at..].iter_mut().zip(&o.r[..n]) { *d += s * g }
    }
    pub fn peak(&self) -> f32 { self.l.iter().chain(&self.r).fold(0.0f32, |a, x| a.max(x.abs())) }
}
pub fn db(x: f32) -> f32 { 10f32.powf(x / 20.0) }
pub fn midi_hz(p: f32) -> f32 { 440.0 * 2f32.powf((p - 69.0) / 12.0) }

/// Flush denormal floats to zero on this thread; decaying tails would otherwise be very slow.
#[inline]
pub fn fast_floats() {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let mut csr: u32 = 0;
        std::arch::asm!("stmxcsr [{}]", in(reg) &mut csr, options(nostack));
        csr |= 0x8040;
        std::arch::asm!("ldmxcsr [{}]", in(reg) &csr, options(nostack));
    }
}
