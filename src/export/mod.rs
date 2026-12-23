//! File export: Ogg Vorbis, and MP4 with AAC audio and an optional H.264 visualiser.
pub mod mp4;
pub mod video;

use crate::audio::{Buf, SR};
use std::io::{BufWriter, Write};
use std::num::{NonZeroU32, NonZeroU8};
use std::path::Path;

pub type Res<T> = Result<T, String>;
/// Receives progress from 0 to 1; returning false cancels the export.
pub type Progress<'a> = &'a (dyn Fn(f32) -> bool + Sync);
const CANCELLED: &str = "Export cancelled";

pub struct Tags { pub title: String, pub genre: String, pub comment: String }

/// Encode to a temporary neighbour first so that a failed export never leaves a broken file.
fn finish(path: &Path, f: impl FnOnce(&Path) -> Res<()>) -> Res<()> {
    let mut name = path.file_name().ok_or("That is not a file name")?.to_os_string();
    name.push(".part");
    let tmp = path.with_file_name(name);
    let r = f(&tmp).and_then(|_| std::fs::rename(&tmp, path).map_err(|e| format!("Could not save {}: {e}", path.display())));
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}

pub fn ogg(path: &Path, b: &Buf, tags: &Tags, kbps: u32, prog: Progress) -> Res<()> {
    use vorbis_rs::*;
    finish(path, |tmp| {
        let e = |x: VorbisError| format!("Ogg encoder: {x}");
        let f = BufWriter::new(std::fs::File::create(tmp).map_err(|x| format!("Could not write {}: {x}", tmp.display()))?);
        let mut v = VorbisEncoderBuilder::new(NonZeroU32::new(SR as u32).unwrap(), NonZeroU8::new(2).unwrap(), f).map_err(e)?;
        v.bitrate_management_strategy(VorbisBitrateManagementStrategy::Vbr { target_bitrate: NonZeroU32::new(kbps * 1000).unwrap() });
        v.comment_tags([("TITLE", tags.title.clone()), ("GENRE", tags.genre.clone()), ("COMMENT", tags.comment.clone()), ("ENCODER", "MusicMaker".to_string())]).map_err(e)?;
        let mut v = v.build().map_err(e)?;
        let n = b.len();
        for (k, i) in (0..n).step_by(2048).enumerate() {
            let j = (i + 2048).min(n);
            v.encode_audio_block([&b.l[i..j], &b.r[i..j]]).map_err(e)?;
            if k % 64 == 0 && !prog(i as f32 / n as f32) { return Err(CANCELLED.into()) }
        }
        v.finish().map_err(e)?.flush().map_err(|x| format!("Could not finish the file: {x}"))
    })
}

/// AAC-LC frames of 1024 samples, plus the encoder delay in samples.
fn aac(b: &Buf, kbps: u32) -> Res<(Vec<Vec<u8>>, u32)> {
    use fdk_aac::enc::*;
    let e = |x: EncoderError| format!("AAC encoder: {x}");
    let enc = Encoder::new(EncoderParams { bit_rate: BitRate::Cbr(kbps * 1000), sample_rate: SR as u32, transport: Transport::Raw, channels: ChannelMode::Stereo, audio_object_type: AudioObjectType::Mpeg4LowComplexity }).map_err(e)?;
    let delay = enc.info().map_err(e)?.nDelay;
    let pad = delay as usize + 1024;
    let total = (b.len() + pad).div_ceil(1024) * 1024;
    let mut pcm = Vec::with_capacity(total * 2);
    for i in 0..total { for c in [&b.l, &b.r] { pcm.push((c.get(i).copied().unwrap_or(0.0) * 32767.0).clamp(-32768.0, 32767.0) as i16) } }
    let mut out = vec![]; let mut buf = vec![0u8; 8192];
    let mut pos = 0;
    while pos < pcm.len() {
        let r = enc.encode(&pcm[pos..(pos + 2048).min(pcm.len())], &mut buf).map_err(e)?;
        if r.input_consumed == 0 && r.output_size == 0 { break }
        pos += r.input_consumed;
        if r.output_size > 0 { out.push(buf[..r.output_size].to_vec()) }
    }
    Ok((out, delay))
}

pub fn mp4(path: &Path, b: &Buf, tags: &Tags, kbps: u32, visual: Option<&video::Scene>, prog: Progress) -> Res<()> {
    finish(path, |tmp| {
        let (audio, video) = rayon::join(|| aac(b, kbps), || visual.map(|s| video::encode(s, b, &|p| prog(p * 0.97))).transpose());
        let (audio, video) = (audio?, video?);
        let bytes = mp4::mux(&audio.0, audio.1, b.len() as u64, SR as u32, kbps * 1000, video.as_ref(), tags);
        std::fs::write(tmp, bytes).map_err(|x| format!("Could not write {}: {x}", tmp.display()))?;
        prog(1.0);
        Ok(())
    })
}
