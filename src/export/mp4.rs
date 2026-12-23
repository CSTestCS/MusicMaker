//! Minimal ISO base media (MP4) muxer: one AAC track and an optional H.264 track.

use super::Tags;

pub struct Video { pub w: u16, pub h: u16, pub fps: u32, pub sps: Vec<u8>, pub pps: Vec<u8>, /// length-prefixed samples and whether each is a key frame
    pub frames: Vec<(Vec<u8>, bool)> }

fn bx(kind: &[u8; 4], body: Vec<u8>) -> Vec<u8> { let mut o = ((body.len() + 8) as u32).to_be_bytes().to_vec(); o.extend(kind); o.extend(body); o }
fn full(kind: &[u8; 4], ver_flags: u32, body: Vec<u8>) -> Vec<u8> { let mut b = ver_flags.to_be_bytes().to_vec(); b.extend(body); bx(kind, b) }
fn cat(v: Vec<Vec<u8>>) -> Vec<u8> { v.concat() }
fn u32s(v: &[u32]) -> Vec<u8> { v.iter().flat_map(|x| x.to_be_bytes()).collect() }
const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];
const MS: u32 = 1000;

struct Track { id: u32, video: Option<(u16, u16)>, scale: u32, dur: u64, movie_ms: u32, skip: u32, stsd: Vec<u8>, delta: u32, sizes: Vec<u32>, chunk: usize, offsets: Vec<u32>, sync: Option<Vec<u32>> }

fn trak(t: &Track) -> Vec<u8> {
    let (w, h) = t.video.unwrap_or((0, 0));
    let mut tk = u32s(&[0, 0, t.id, 0, t.movie_ms, 0, 0]);
    tk.extend(0u16.to_be_bytes()); tk.extend(0u16.to_be_bytes()); tk.extend(if t.video.is_some() { 0u16 } else { 0x0100 }.to_be_bytes()); tk.extend(0u16.to_be_bytes());
    tk.extend(u32s(&MATRIX)); tk.extend(u32s(&[(w as u32) << 16, (h as u32) << 16]));
    let edts = bx(b"edts", full(b"elst", 0, u32s(&[1, t.movie_ms, t.skip, 0x10000])));
    let mut hd = u32s(&[0]); hd.extend(if t.video.is_some() { b"vide" } else { b"soun" }); hd.extend([0; 12]); hd.extend(if t.video.is_some() { &b"Video\0"[..] } else { &b"Audio\0"[..] });
    let mut md = u32s(&[0, 0, t.scale, t.dur as u32]); md.extend([0x55, 0xC4, 0, 0]);
    let head = if t.video.is_some() { full(b"vmhd", 1, vec![0; 8]) } else { full(b"smhd", 0, vec![0; 4]) };
    let dinf = bx(b"dinf", full(b"dref", 0, cat(vec![u32s(&[1]), full(b"url ", 1, vec![])])));
    let n = t.sizes.len() as u32;
    let full_chunks = n as usize / t.chunk; let rest = n as usize % t.chunk;
    let mut sc = vec![]; let mut cnt = 0;
    if full_chunks > 0 { sc.extend([1, t.chunk as u32, 1]); cnt += 1 }
    if rest > 0 { sc.extend([full_chunks as u32 + 1, rest as u32, 1]); cnt += 1 }
    let mut stsc = vec![cnt]; stsc.extend(sc);
    let mut stsz = vec![0, n]; stsz.extend(&t.sizes);
    let mut stco = vec![t.offsets.len() as u32]; stco.extend(&t.offsets);
    let mut st = vec![full(b"stsd", 0, cat(vec![u32s(&[1]), t.stsd.clone()])), full(b"stts", 0, u32s(&[1, n, t.delta])), full(b"stsc", 0, u32s(&stsc)), full(b"stsz", 0, u32s(&stsz)), full(b"stco", 0, u32s(&stco))];
    if let Some(s) = &t.sync { let mut v = vec![s.len() as u32]; v.extend(s); st.push(full(b"stss", 0, u32s(&v))) }
    let minf = bx(b"minf", cat(vec![head, dinf, bx(b"stbl", cat(st))]));
    bx(b"trak", cat(vec![full(b"tkhd", 3, tk), edts, bx(b"mdia", cat(vec![full(b"mdhd", 0, md), full(b"hdlr", 0, hd), minf]))]))
}

fn mp4a(rate: u32, bps: u32) -> Vec<u8> {
    let asc = [0x12u8, 0x10]; // AAC-LC, 44.1 kHz, stereo
    let mut dcd = vec![0x04, 13 + 2 + asc.len() as u8, 0x40, 0x15, 0, 0x18, 0]; dcd.extend(bps.to_be_bytes()); dcd.extend(bps.to_be_bytes()); dcd.extend([0x05, asc.len() as u8]); dcd.extend(asc);
    let mut es = vec![0x03, (3 + dcd.len() + 3) as u8, 0, 1, 0]; es.extend(dcd); es.extend([0x06, 1, 2]);
    let mut b = vec![0; 6]; b.extend(1u16.to_be_bytes()); b.extend([0; 8]); b.extend(2u16.to_be_bytes()); b.extend(16u16.to_be_bytes()); b.extend([0; 4]); b.extend((rate << 16).to_be_bytes());
    b.extend(full(b"esds", 0, es));
    bx(b"mp4a", b)
}

fn avc1(v: &Video) -> Vec<u8> {
    let mut b = vec![0; 6]; b.extend(1u16.to_be_bytes()); b.extend([0; 16]); b.extend(v.w.to_be_bytes()); b.extend(v.h.to_be_bytes()); b.extend(u32s(&[0x48_0000, 0x48_0000, 0])); b.extend(1u16.to_be_bytes()); b.extend([0; 32]); b.extend(24u16.to_be_bytes()); b.extend(0xFFFFu16.to_be_bytes());
    let mut c = vec![1, v.sps[1], v.sps[2], v.sps[3], 0xFF, 0xE1]; c.extend((v.sps.len() as u16).to_be_bytes()); c.extend(&v.sps); c.push(1); c.extend((v.pps.len() as u16).to_be_bytes()); c.extend(&v.pps);
    b.extend(bx(b"avcC", c));
    // BT.709, limited range
    let mut col = b"nclx".to_vec(); for x in [1u16, 1, 1] { col.extend(x.to_be_bytes()) } col.push(0); b.extend(bx(b"colr", col));
    bx(b"avc1", b)
}

fn meta(t: &Tags) -> Vec<u8> {
    let item = |k: &[u8; 4], s: &str| { let mut d = u32s(&[1, 0]); d.extend(s.as_bytes()); bx(k, bx(b"data", d)) };
    let list = bx(b"ilst", cat(vec![item(&[0xA9, b'n', b'a', b'm'], &t.title), item(&[0xA9, b'g', b'e', b'n'], &t.genre), item(&[0xA9, b'c', b'm', b't'], &t.comment), item(&[0xA9, b't', b'o', b'o'], "MusicMaker")]));
    let mut h = u32s(&[0]); h.extend(b"mdirappl"); h.extend([0; 9]);
    bx(b"udta", full(b"meta", 0, cat(vec![full(b"hdlr", 0, h), list])))
}

pub fn mux(aac: &[Vec<u8>], delay: u32, samples: u64, rate: u32, bps: u32, video: Option<&Video>, tags: &Tags) -> Vec<u8> {
    let ftyp = bx(b"ftyp", b"isom\0\0\x02\0isomiso2avc1mp41".to_vec());
    let ms = (samples * MS as u64 / rate as u64) as u32;
    // About half a second of each track per chunk, interleaved for smooth playback.
    let (ac, vc) = (22usize, video.map_or(1, |v| (v.fps / 2).max(1) as usize));
    let build = |base: u32| -> (Vec<u8>, Vec<u8>) {
        let mut mdat = vec![]; let (mut ao, mut vo) = (vec![], vec![]);
        let vf = video.map_or(&[][..], |v| &v.frames[..]);
        let (mut a, mut v) = (0, 0);
        while a < aac.len() || v < vf.len() {
            if v < vf.len() { vo.push(base + mdat.len() as u32); for f in &vf[v..(v + vc).min(vf.len())] { mdat.extend(&f.0) } v += vc }
            if a < aac.len() { ao.push(base + mdat.len() as u32); for f in &aac[a..(a + ac).min(aac.len())] { mdat.extend(f) } a += ac }
        }
        let mut tr = vec![];
        if let Some(v) = video {
            tr.push(trak(&Track { id: 1, video: Some((v.w, v.h)), scale: v.fps * 512, dur: v.frames.len() as u64 * 512, movie_ms: (v.frames.len() as u64 * 1000 / v.fps as u64) as u32, skip: 0, stsd: avc1(v), delta: 512, sizes: v.frames.iter().map(|f| f.0.len() as u32).collect(), chunk: vc, offsets: vo,
                sync: Some(v.frames.iter().enumerate().filter(|(_, f)| f.1).map(|(i, _)| i as u32 + 1).collect()) }));
        }
        tr.push(trak(&Track { id: tr.len() as u32 + 1, video: None, scale: rate, dur: aac.len() as u64 * 1024, movie_ms: ms, skip: delay, stsd: mp4a(rate, bps), delta: 1024, sizes: aac.iter().map(|f| f.len() as u32).collect(), chunk: ac, offsets: ao, sync: None }));
        let mut mv = u32s(&[0, 0, MS, ms, 0x10000]); mv.extend([1, 0]); mv.extend([0; 10]); mv.extend(u32s(&MATRIX)); mv.extend([0; 24]); mv.extend((tr.len() as u32 + 1).to_be_bytes());
        let mut parts = vec![full(b"mvhd", 0, mv)]; parts.extend(tr); parts.push(meta(tags));
        (bx(b"moov", cat(parts)), mdat)
    };
    // The index goes first, so its size must be known before offsets can be written.
    let size = build(0).0.len();
    let (moov, mdat) = build((ftyp.len() + size + 8) as u32);
    let mut out = ftyp; out.extend(moov); out.extend(((mdat.len() + 8) as u32).to_be_bytes()); out.extend(b"mdat"); out.extend(mdat);
    out
}
