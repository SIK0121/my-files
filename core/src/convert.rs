//! 파일 형식 변환. 이미지는 직접, 음악과 동영상은 따로 내려받은 FFmpeg를 실행해서 합니다.
use crate::{entry, jobs::Ctl, ops, sys};
use image::{codecs::{gif::GifEncoder, jpeg::JpegEncoder, png::PngEncoder}, metadata::Orientation, DynamicImage, ImageDecoder, ImageEncoder, ImageReader};
use serde::{Deserialize, Serialize};
use std::{fs::{self, File}, io::{BufRead, BufReader, BufWriter, Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc}, thread, time::Duration};

use crate::ops::Res;
/// fmt: jpg png webp bmp gif / mp3 m4a flac wav / mp4 mkv webm gif, q: high mid low, px: 긴 쪽 픽셀(0이면 그대로), audio: 동영상에서 소리만
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Conv { pub fmt: String, #[serde(default)] pub q: String, #[serde(default)] pub px: u32, #[serde(default)] pub audio: bool, /** 끝나면 원본을 휴지통으로 */ #[serde(default)] pub trash: bool, /** ffmpeg 위치. 화면이 아니라 프로그램이 채웁니다 */ #[serde(skip)] pub tool: PathBuf }
impl Conv { fn q<T: Copy>(&self, h: T, m: T, l: T) -> T { match &*self.q { "mid" => m, "low" => l, _ => h } } }
pub fn is_av(p: &Path) -> bool { matches!(entry::kind(&p.file_name().unwrap_or_default().to_string_lossy()), "music" | "video") }

pub fn run(from: &Path, to: &Path, c: &Conv, ctl: &Ctl) -> Res<()> {
    if is_av(from) { return av(from, to, c, ctl) }
    // 망가진 그림을 읽다가 멈추더라도 다음 파일로 넘어갑니다.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| picture(from, to, c))).unwrap_or_else(|_| Err("broken".into()))
}

/* ---------- 이미지 ---------- */
fn bad(e: image::ImageError) -> String { match e { image::ImageError::IoError(e) if e.raw_os_error().is_some() => ops::why(&e), image::ImageError::Unsupported(_) => "method".into(), image::ImageError::Limits(_) => "toobig".into(), _ => "broken".into() } }
struct Pic { img: DynamicImage, icc: Option<Vec<u8>>, exif: Option<Vec<u8>>, moving: bool }
fn read(p: &Path) -> Res<Pic> {
    let head = { let mut b = vec![]; File::open(p).map_err(|e| ops::why(&e))?.take(64).read_to_end(&mut b).map_err(|e| ops::why(&e))?; b };
    let r = ImageReader::open(p).and_then(|r| r.with_guessed_format()).map_err(|e| ops::why(&e))?;
    if r.format().is_none_or(|f| !f.reading_enabled()) || head.get(4..8) == Some(b"ftyp") {
        // HEIC처럼 여기서 읽지 못하는 형식은 Windows에 설치된 코덱으로 읽습니다. 방향은 Windows가 이미 맞춰 줍니다.
        let (w, h, b) = sys::decode(p)?; let img = image::RgbaImage::from_raw(w, h, b).ok_or("broken")?; let img = DynamicImage::ImageRgba8(img); let img = if img.as_rgba8().unwrap().pixels().all(|p| p.0[3] == 255) { DynamicImage::ImageRgb8(img.to_rgb8()) } else { img };
        let exif = exif::Reader::new().read_from_container(&mut ops::reader(p)?).ok().map(|e| e.buf().to_vec()); return Ok(Pic { img, icc: None, exif, moving: false });
    }
    let moving = match r.format() { Some(image::ImageFormat::Gif) => { let d = image::codecs::gif::GifDecoder::new(ops::reader(p)?).map_err(bad)?; image::AnimationDecoder::into_frames(d).take(2).count() > 1 } Some(image::ImageFormat::WebP) => image::codecs::webp::WebPDecoder::new(ops::reader(p)?).map_err(bad)?.has_animation(), _ => false };
    let mut r = r; let mut l = image::Limits::default(); l.max_alloc = Some(2 << 30); r.limits(l); let mut d = r.into_decoder().map_err(bad)?;
    let (o, icc, exif) = (d.orientation().unwrap_or(Orientation::NoTransforms), d.icc_profile().ok().flatten(), d.exif_metadata().ok().flatten()); let mut img = DynamicImage::from_decoder(d).map_err(bad)?; img.apply_orientation(o); Ok(Pic { img, icc, exif, moving })
}
/// 투명한 곳은 흰색으로
fn flat(img: &DynamicImage) -> DynamicImage {
    if !img.color().has_alpha() { return if img.color().has_color() { DynamicImage::ImageRgb8(img.to_rgb8()) } else { DynamicImage::ImageLuma8(img.to_luma8()) } }
    let a = img.to_rgba8(); DynamicImage::ImageRgb8(image::RgbImage::from_fn(a.width(), a.height(), |x, y| { let [r, g, b, t] = a.get_pixel(x, y).0; let m = |c: u8| ((c as u32 * t as u32 + 255 * (255 - t as u32) + 127) / 255) as u8; image::Rgb([m(r), m(g), m(b)]) }))
}
fn picture(from: &Path, to: &Path, c: &Conv) -> Res<()> {
    let mut p = read(from)?; if p.moving && c.trash { return Err("moving".into()) }
    if c.px > 0 && p.img.width().max(p.img.height()) > c.px { p.img = p.img.resize(c.px, c.px, image::imageops::FilterType::Lanczos3) }
    // 방향은 이미 그림에 적용했으니 표시를 지웁니다. 그러지 않으면 한 번 더 돌아갑니다.
    if let Some(e) = &mut p.exif { let _ = Orientation::remove_from_exif_chunk(e); }
    let out = match &*c.fmt { "jpg" | "bmp" => flat(&p.img), "webp" => if p.img.color().has_alpha() { DynamicImage::ImageRgba8(p.img.to_rgba8()) } else { DynamicImage::ImageRgb8(p.img.to_rgb8()) }, _ => p.img };
    // 색 정보는 그림의 색 방식과 맞을 때만 옮깁니다.
    let icc = p.icc.filter(|i| i.get(16..20) == Some(if out.color().has_color() { b"RGB " } else { b"GRAY" })); let mut w = BufWriter::new(File::create(to).map_err(|e| ops::why(&e))?);
    macro_rules! meta { ($e:expr) => {{ let mut e = $e; if let Some(i) = icc { let _ = e.set_icc_profile(i); } if let Some(x) = p.exif { let _ = e.set_exif_metadata(x); } out.write_with_encoder(e).map_err(bad)? }} }
    match &*c.fmt {
        "jpg" => { if out.width().max(out.height()) > 65535 { return Err("toobig".into()) } meta!(JpegEncoder::new_with_quality(&mut w, c.q(92, 80, 62))) }
        "png" => meta!(PngEncoder::new(&mut w)),
        "bmp" => { let mut v = std::io::Cursor::new(vec![]); out.write_to(&mut v, image::ImageFormat::Bmp).map_err(bad)?; w.write_all(v.get_ref()).map_err(|e| ops::why(&e))? }
        "gif" => GifEncoder::new(&mut w).encode_frame(image::Frame::new(out.to_rgba8())).map_err(bad)?,
        "webp" => {
            if out.width().max(out.height()) > 16383 { return Err("toobig".into()) } let q = c.q(90., 78., 60.); let e = match &out { DynamicImage::ImageRgba8(i) => webp::Encoder::from_rgba(i, i.width(), i.height()).encode_simple(false, q), DynamicImage::ImageRgb8(i) => webp::Encoder::from_rgb(i, i.width(), i.height()).encode_simple(false, q), _ => return Err("other".into()) }.map_err(|_| "other")?;
            w.write_all(&riff(&e, out.width(), out.height(), out.color().has_alpha(), icc.as_deref(), p.exif.as_deref())).map_err(|e| ops::why(&e))?
        }
        _ => return Err("method".into()),
    }
    w.flush().map_err(|e| ops::why(&e))?; drop(w);
    // 다시 읽어 크기가 맞는지 봅니다.
    let (a, b) = ImageReader::open(to).and_then(|r| r.with_guessed_format()).map_err(|e| ops::why(&e))?.into_dimensions().map_err(bad)?; if (a, b) == (out.width(), out.height()) { Ok(()) } else { Err("other".into()) }
}
/// WebP에 색 정보와 찍은 날짜를 덧붙입니다. libwebp는 그림만 만들어 줍니다.
fn riff(src: &[u8], w: u32, h: u32, alpha: bool, icc: Option<&[u8]>, exif: Option<&[u8]>) -> Vec<u8> {
    if icc.is_none() && exif.is_none() { return src.to_vec() }
    let mut body = b"WEBP".to_vec(); let mut put = |k: &[u8], d: &[u8]| { body.extend(k); body.extend((d.len() as u32).to_le_bytes()); body.extend(d); if d.len() % 2 == 1 { body.push(0) } };
    let mut x = vec![(icc.is_some() as u8) << 5 | (alpha as u8) << 4 | (exif.is_some() as u8) << 3, 0, 0, 0]; x.extend(&(w - 1).to_le_bytes()[..3]); x.extend(&(h - 1).to_le_bytes()[..3]); put(b"VP8X", &x); if let Some(i) = icc { put(b"ICCP", i) }
    let mut at = 12; while let Some(hd) = src.get(at..at + 8) { let n = u32::from_le_bytes(hd[4..8].try_into().unwrap()) as usize; let Some(d) = src.get(at + 8..at + 8 + n) else { break }; if matches!(&hd[..4], b"ALPH" | b"VP8 " | b"VP8L") { put(&hd[..4], d) } at += 8 + n + n % 2 }
    if let Some(e) = exif { put(b"EXIF", e) } let mut o = b"RIFF".to_vec(); o.extend((body.len() as u32).to_le_bytes()); o.extend(body); o
}

/* ---------- 음악과 동영상 ---------- */
#[derive(Default, Debug)]
pub struct Probe { pub secs: f64, pub video: String, pub audio: String, pub cover: bool, pub deep: bool, pub w: u32, pub h: u32, pub fps: f64, pub kbps: u32 }
fn cmd(tool: &Path) -> Command { let mut c = Command::new(tool); c.args(["-hide_banner", "-nostdin"]).stdin(Stdio::null()); #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000 | 0x4000); } c }
fn input(p: &Path) -> std::ffi::OsString { let mut s = std::ffi::OsString::from("file:"); s.push(p); s }
/// 길이와 코덱. ffmpeg가 사람에게 보여 주는 설명에서 읽습니다.
pub fn probe(tool: &Path, p: &Path) -> Res<Probe> {
    let o = cmd(tool).arg("-i").arg(input(p)).output().map_err(|_| "notool")?; let t = String::from_utf8_lossy(&o.stderr); let mut r = Probe::default(); let num = |s: &str| s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse::<f64>().unwrap_or(0.);
    for l in t.lines().map(str::trim) {
        if let Some(d) = l.strip_prefix("Duration: ") { r.secs = d.split(',').next().unwrap_or("").split(':').fold(0., |a, x| a * 60. + num(x)); if let Some((_, b)) = d.split_once("bitrate: ") { r.kbps = num(b) as u32 } }
        if !l.starts_with("Stream #") { continue }
        if let Some((_, v)) = l.split_once(" Video: ") { if l.contains("(attached pic)") { r.cover = true } else if r.video.is_empty() { r.video = v.split([' ', ',']).next().unwrap_or("").into(); for x in v.split([',', ' ']) { if let Some((a, b)) = x.split_once('x') { if let (Ok(a), Ok(b)) = (a.parse(), b.parse()) { if a > 0 && r.w == 0 { (r.w, r.h) = (a, b) } } } } r.fps = v.split(',').find_map(|x| x.trim().strip_suffix(" fps")).map_or(30., num) } }
        if let Some((_, a)) = l.split_once(" Audio: ") { if r.audio.is_empty() { r.audio = a.split([' ', ',']).next().unwrap_or("").into(); r.deep = a.contains("(24 bit)") || a.contains("s32") || a.contains("pcm_f32") } }
    }
    if r.video.is_empty() && r.audio.is_empty() { Err("broken".into()) } else { Ok(r) }
}
fn av(from: &Path, to: &Path, c: &Conv, ctl: &Ctl) -> Res<()> {
    if !c.tool.is_file() { return Err("notool".into()) } File::open(from).map_err(|e| ops::why(&e))?; let p = probe(&c.tool, from)?; let sound = matches!(&*c.fmt, "mp3" | "m4a" | "flac" | "wav"); if sound && p.audio.is_empty() { return Err("noaudio".into()) } if !sound && p.video.is_empty() { return Err("novideo".into()) }
    let done = ctl.bytes.load(Relaxed); let size = fs::metadata(from).map_or(0, |m| m.len()); let l = plans(c, &p); let n = l.len();
    for (i, a) in l.into_iter().enumerate() {
        ctl.bytes.store(done, Relaxed); let r = ffmpeg(from, to, c, &a, &p, ctl, (done, size));
        match r {
            // 끝까지 만들어졌는지 다시 읽어 봅니다. 앞부분만 변환된 채로 원본을 지우는 일이 없게 합니다.
            Ok(()) => { let q = probe(&c.tool, to); if q.is_ok_and(|q| p.secs == 0. || c.fmt == "gif" || (q.secs - p.secs).abs() < 1. + p.secs * 0.02) { ctl.bytes.store(done + size, Relaxed); return Ok(()) } if i + 1 == n { return Err("cutoff".into()) } }
            Err(w) if w == "failed" && i + 1 < n => {} Err(w) => return Err(if w == "failed" { "broken".into() } else { w }),
        }
    }
    Err("other".into())
}
fn s(l: &str) -> Vec<String> { l.split_whitespace().map(Into::into).collect() }
/// 앞의 방법이 안 되면 다음 방법으로 해 봅니다.
fn plans(c: &Conv, p: &Probe) -> Vec<Vec<String>> {
    let long = |px: u32| format!("scale=w='if(gte(iw,ih),min({px},iw),-2)':h='if(gte(iw,ih),-2,min({px},ih))':flags=lanczos,scale=trunc(iw/2)*2:trunc(ih/2)*2");
    let aac = format!("-c:a aac -b:a {}k", c.q(256, 160, 96));
    match &*c.fmt {
        "mp3" | "m4a" | "flac" | "wav" => {
            let same = !c.audio && c.q == "high"; let code = match &*c.fmt { "mp3" if p.audio == "mp3" && (same || c.audio) && c.q(true, false, false) => "-c:a copy".into(), "mp3" => format!("-c:a libmp3lame -b:a {}k", c.q(320, 192, 128)), "m4a" if p.audio == "aac" && c.q(true, false, false) => "-c:a copy".into(), "m4a" => aac, "flac" => "-c:a flac".into(), _ => format!("-c:a pcm_{}", if p.deep { "s24le" } else { "s16le" }) };
            let f = match &*c.fmt { "m4a" => "ipod", x => x }; let plain = s(&format!("-map 0:a:0 -vn {code} -f {f}")); let safe = s(&format!("-map 0:a:0 -vn {} -f {f}", match &*c.fmt { "mp3" => format!("-c:a libmp3lame -b:a {}k", c.q(320, 192, 128)), "m4a" => format!("-c:a aac -b:a {}k", c.q(256, 160, 96)), _ => code.clone() }));
            // 앨범 그림이 있으면 함께 옮기고, 안 되면 소리만 옮깁니다.
            if p.cover && c.fmt != "wav" { vec![s(&format!("-map 0:a:0 -map 0:v:0 -c:v copy -disposition:v attached_pic {code} -f {f}")), plain, safe] } else { vec![plain, safe] }
        }
        "gif" => { let px = if c.px > 0 { c.px } else { 480 }; let mut a = s("-map 0:V:0 -an"); a.extend(["-filter_complex".into(), format!("[0:V:0]fps={},{},split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4", c.q(15, 12, 8), long(px))]); a.drain(..2); a.extend(s("-f gif")); vec![a] }
        f => {
            let (map, vf) = (s("-map 0:V:0 -map 0:a?"), vec!["-vf".to_string(), if c.px > 0 { long(c.px) } else { "scale=trunc(iw/2)*2:trunc(ih/2)*2".into() }]); let tail = match f { "mp4" => s("-movflags +faststart+use_metadata_tags -f mp4"), "mkv" => s("-f matroska"), _ => s("-f webm") };
            let mk = |v: &str, a: &str, vf: &[String]| [map.clone(), vf.to_vec(), s(v), s(a), tail.clone()].concat();
            if f == "webm" { let a = format!("-c:a libopus -b:a {}k -ac 2", c.q(160, 128, 96)); let keep = matches!(&*p.video, "vp9" | "vp8" | "av1") && c.px == 0 && c.q == "high"; let enc = mk(&format!("-c:v libvpx-vp9 -crf {} -b:v 0 -row-mt 1 -deadline good -cpu-used 4 -pix_fmt yuv420p", c.q(26, 34, 42)), &a, &vf); return if keep { vec![mk("-c:v copy", if matches!(&*p.audio, "opus" | "vorbis") { "-c:a copy" } else { &a }, &[]), enc] } else { vec![enc] } }
            // 픽셀 수와 초당 장면 수에 맞춘 용량. 원본보다 커지지 않게 합니다.
            let (w, h) = (p.w.max(2) as f64, p.h.max(2) as f64); let k = if c.px > 0 { (c.px as f64 / w.max(h)).min(1.) } else { 1. }; let want = w * h * k * k * p.fps.clamp(10., 60.) * c.q(0.14, 0.08, 0.045) / 1000.; let cap = if p.kbps > 0 { p.kbps as f64 * if p.video == "h264" { 1.0 } else { 1.6 } } else { f64::MAX }; let b = want.min(cap).max(300.) as u32;
            let a = if c.q == "high" && matches!(&*p.audio, "aac" | "mp3") { "-c:a copy".into() } else { aac }; let rate = format!("-b:v {b}k -maxrate {}k -bufsize {}k -pix_fmt", b * 3 / 2, b * 2); let mut l = vec![];
            // 이미 H.264면 화질을 건드리지 않고 담는 그릇만 바꿉니다.
            if p.video == "h264" && c.px == 0 && c.q == "high" { l.push(mk("-c:v copy", &a, &[])) }
            if cfg!(windows) { l.push(mk(&format!("-c:v h264_mf {rate} nv12"), &a, &vf)) } l.push(mk(&format!("-c:v libopenh264 -profile:v high {rate} yuv420p"), &a, &vf)); l
        }
    }
}
struct Kill(Child);
impl Drop for Kill { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
fn ffmpeg(from: &Path, to: &Path, c: &Conv, a: &[String], p: &Probe, ctl: &Ctl, (done, size): (u64, u64)) -> Res<()> {
    let mut x = cmd(&c.tool); x.args(["-y", "-nostats", "-loglevel", "error", "-progress", "pipe:1", "-i"]).arg(input(from)).args(["-map_metadata", "0", "-sn", "-dn"]).args(a).arg(input(to)).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut k = Kill(x.spawn().map_err(|_| "notool")?); let us = Arc::new(AtomicU64::new(0)); let (o, mut e, u) = (k.0.stdout.take().unwrap(), k.0.stderr.take().unwrap(), us.clone());
    let t = thread::spawn(move || for l in BufReader::new(o).lines().map_while(Result::ok) { if let Some(v) = l.strip_prefix("out_time_us=").and_then(|v| v.parse::<i64>().ok()) { u.store(v.max(0) as u64, Relaxed) } }); let e = thread::spawn(move || { let mut b = vec![]; let _ = e.read_to_end(&mut b); String::from_utf8_lossy(&b).into_owned() });
    let ok = loop {
        if ctl.stopped() { return Err(ops::STOP.into()) }
        if !ctl.turn() { sys::pause(&k.0, true); let r = ctl.gate(); sys::pause(&k.0, false); r? }
        if let Some(x) = k.0.try_wait().map_err(|e| ops::why(&e))? { break x.success() } if p.secs > 0. { ctl.bytes.store(done + (size as f64 * (us.load(Relaxed) as f64 / 1e6 / p.secs).min(1.)) as u64, Relaxed) } thread::sleep(Duration::from_millis(60));
    };
    let _ = t.join(); let e = e.join().unwrap_or_default(); if ok { Ok(()) } else if e.contains("No space left") { Err("full".into()) } else { Err("failed".into()) }
}

/* ---------- FFmpeg 내려받기 ---------- */
pub const TOOL_URL: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n9.1-7-gb19b76de55-win64-lgpl-shared-9.1.zip";
pub const TOOL_SHA: &str = "6a8af335105d39a89a4314b03d913e5e2d37a54301ba3c88e9d4a02b04fdced7";
pub const TOOL_SIZE: u64 = 82_792_900;
/// GitHub 버전은 내려받아 설정 폴더에 두고, Store 버전은 패키지에 든 것을 씁니다.
pub fn tool(dir: &Path) -> PathBuf { let own = if crate::store::ON { crate::store::home() } else { None }; own.as_deref().unwrap_or(dir).join("ffmpeg").join("ffmpeg.exe") }
/// 내려받은 파일의 지문이 미리 적어 둔 것과 같을 때만 풉니다. 다 된 다음에 한 번에 제자리로 옮깁니다.
pub fn install(dir: &Path, url: &str, sha: &str, tick: &mut dyn FnMut(u64) -> bool) -> Res<()> {
    use sha2::Digest; let new = dir.join("ffmpeg.new"); let _ = fs::remove_dir_all(&new); fs::create_dir_all(&new).map_err(|e| ops::why(&e))?; let zip = new.join("ffmpeg.zip");
    let r = (|| {
        let h = crate::net::fetch(dir, "tool", url, "*/*", |b, _| {
            let (mut f, mut h, mut n, mut buf) = (File::create(&zip).map_err(|e| ops::why(&e))?, sha2::Sha256::new(), 0u64, vec![0u8; 1 << 16]);
            loop { let k = b.read(&mut buf).map_err(|_| "net")?; if k == 0 { break } h.update(&buf[..k]); f.write_all(&buf[..k]).map_err(|e| ops::why(&e))?; n += k as u64; if !tick(n) { return Err(ops::STOP.to_string()) } }
            f.sync_all().map_err(|e| ops::why(&e))?; Ok(h)
        }).map_err(|e| if ["none", "limit", "server"].contains(&&*e) { "net".into() } else { e })?;
        if h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() != sha { return Err("sha".into()) }
        let mut got = false; crate::archive::each(&zip, &mut |x, r| { let n = x.name.rsplit('/').next().unwrap_or(""); if x.dir || !(n == "ffmpeg.exe" || n == "LICENSE.txt" || (n.ends_with(".dll") && x.name.contains("/bin/"))) { return Ok(()) } got |= n == "ffmpeg.exe"; std::io::copy(r?, &mut File::create(new.join(n)).map_err(|e| ops::why(&e))?).map_err(|e| ops::why(&e))?; Ok(()) })?;
        if !got { return Err("broken".into()) } let _ = fs::remove_file(&zip); let at = dir.join("ffmpeg"); let _ = fs::remove_dir_all(&at); fs::rename(&new, &at).map_err(|e| ops::why(&e))
    })();
    if r.is_err() { let _ = fs::remove_dir_all(&new); } r
}
