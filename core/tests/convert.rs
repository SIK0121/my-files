//! 형식 변환 시험. 음악과 동영상은 FF(ffmpeg 위치)와 AV(시험용 파일 폴더)가 있을 때만 합니다.
use filebrook_core::{bin::Folder, convert::*, history::Journal, info, jobs::Ctl, ops::*};
use std::{fs, path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed, time::{Duration, Instant}};
fn file(n: &str) -> PathBuf { Path::new(option_env!("FIX").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files"))).join(n) }
fn go(d: &Path, from: &Path, c: Conv, ctl: &Ctl) -> (bool, Vec<Step>, Vec<Fail>) { let (b, mut l) = (Folder(d.join("bin")), Journal::none()); let g = Guard::default(); let mut r = Run { guard: &g, bin: &b, ctl, log: &mut l, cross: false, fails: vec![], skipped: 0, keep: None }; let ok = r.go(&Ask { to: Some(d.into()), conv: Some(c), ..Ask::new(Kind::Convert, vec![Item { from: from.into(), ..Default::default() }]) }); let f = std::mem::take(&mut r.fails); (ok, l.steps, f) }
fn cv(fmt: &str, px: u32) -> Conv { Conv { fmt: fmt.into(), q: "high".into(), px, ..Default::default() } }
fn made(s: &[Step]) -> PathBuf { s.iter().rev().find_map(|s| if let Step::Made { path } = s { Some(path.clone()) } else { None }).unwrap() }
fn near(a: &[u8], b: [u8; 3]) -> bool { a.iter().zip(b).all(|(x, y)| (*x as i32 - y as i32).abs() < 14) }

#[test]
fn pictures() {
    let d = tempfile::tempdir().unwrap(); let one = |n: &str, c: Conv| { let (ok, s, f) = go(d.path(), &file(n), c, &Ctl::alone()); assert!(ok); if f.is_empty() { Ok(made(&s)) } else { Err(f[0].why.clone()) } };
    for f in ["jpg", "png", "webp", "bmp", "gif"] {
        // 세워 찍은 사진: 방향을 적용하고, 찍은 날짜를 옮기고, 두 번 돌아가지 않아야 합니다
        let p = one("turn.jpg", cv(f, 0)).unwrap(); let i = image::ImageReader::open(&p).unwrap().with_guessed_format().unwrap(); let mut dec = i.into_decoder().unwrap(); use image::ImageDecoder; assert_eq!(dec.dimensions(), (300, 400), "{f}"); assert_eq!(dec.orientation().unwrap(), image::metadata::Orientation::NoTransforms, "{f}");
        if matches!(f, "jpg" | "png" | "webp") { assert!(dec.icc_profile().unwrap().is_some(), "{f}"); assert!(info::shot(&p).starts_with("2026-10-09 09:12"), "{f} {}", info::shot(&p)) }
        let i = image::DynamicImage::from_decoder(dec).unwrap().to_rgb8(); assert!(near(&i.get_pixel(280, 20).0, [230, 20, 20]) && near(&i.get_pixel(20, 20).0, [30, 60, 200]), "{f} {:?} {:?}", i.get_pixel(280, 20), i.get_pixel(20, 20));
        assert_eq!(fs::metadata(&p).unwrap().modified().unwrap(), fs::metadata(file("turn.jpg")).unwrap().modified().unwrap());
        for n in ["cmyk.jpg", "clear.png", "deep.png", "gray.png", "move.gif", "move.webp", "t.tiff"] { let p = one(n, cv(f, 0)).unwrap_or_else(|e| panic!("{n} {f} {e}")); let i = image::ImageReader::open(&p).unwrap().with_guessed_format().unwrap().decode().unwrap(); let t = i.to_rgba8(); match n { "cmyk.jpg" => assert!(near(&t.get_pixel(300, 200).0[..3], [30, 60, 200]), "{f} {:?}", t.get_pixel(300, 200)), "clear.png" => { let x = t.get_pixel(290, 100).0; assert!(if matches!(f, "jpg" | "bmp") { near(&x[..3], [255, 255, 255]) } else { x[3] == 0 }, "{f} {x:?}") } "deep.png" => assert!((t.get_pixel(5, 5).0[0] as i32 - 156).abs() < 6, "{f} {:?}", t.get_pixel(5, 5)), _ => {} } }
    }
    let p = one("turn.jpg", cv("jpg", 200)).unwrap(); assert_eq!(imagesize::size(&p).map(|s| (s.width, s.height)).unwrap(), (150, 200)); let p = one("turn.jpg", cv("jpg", 3840)).unwrap(); assert_eq!(imagesize::size(&p).unwrap().height, 400);
    let s = |q: &str| fs::metadata(one("turn.jpg", Conv { q: q.into(), ..cv("webp", 0) }).unwrap()).unwrap().len(); assert!(s("high") > s("mid") && s("mid") >= s("low"));
    let n = fs::read_dir(d.path()).unwrap().count(); for x in ["fake.png", "cut.jpg", "a.pdf"] { let e = one(x, cv("png", 0)); assert!(e.is_err(), "{x} {e:?}") } assert_eq!(fs::read_dir(d.path()).unwrap().count(), n);
    // 원본을 휴지통으로: 다 만든 다음에만. 움직이는 그림은 첫 장면만 남으므로 하지 않습니다
    for (n, ok) in [("turn.jpg", true), ("move.gif", false), ("move.webp", false), ("cut.jpg", false)] { let src = d.path().join("원본").join(n); fs::create_dir_all(src.parent().unwrap()).unwrap(); fs::copy(file(n), &src).unwrap(); let (_, _, f) = go(d.path(), &src, Conv { trash: true, ..cv("png", 0) }, &Ctl::alone()); assert_eq!(f.is_empty(), ok, "{n}"); assert_eq!(src.exists(), !ok, "{n}") }
}
#[test]
fn sound_and_video() {
    let (Some(ff), Some(av)) = (std::env::var_os("FF").map(PathBuf::from), std::env::var_os("AV").map(PathBuf::from)) else { eprintln!("FF, AV가 없어 건너뜀"); return };
    let jobs: &[(&str, &str, u32, bool, &str)] = &[("a.mp4", "mkv", 0, false, "h264"), ("a.mp4", "mp4", 1280, false, "h264"), ("h.mov", "mp4", 0, false, "h264"), ("r.mov", "mp4", 1280, false, "h264"), ("h.mov", "webm", 1280, false, "vp9"), ("mute.mkv", "mp4", 0, false, "h264"), ("a.mp4", "gif", 0, false, "gif"), ("a.mp4", "mp3", 0, true, "mp3"), ("a.mp4", "m4a", 0, true, "aac"), ("c.mp3", "m4a", 0, false, "aac"), ("c.mp3", "flac", 0, false, "flac"), ("c.mp3", "wav", 0, false, "pcm_s16le"), ("d.flac", "wav", 0, false, "pcm_s24le"), ("d.flac", "mp3", 0, false, "mp3")];
    std::thread::scope(|t| for j in jobs { t.spawn(|| { let (n, f, px, audio, code) = *j; let d = tempfile::tempdir().unwrap(); let c = Conv { audio, tool: ff.clone(), ..cv(f, px) }; let k = Ctl::alone(); let (ok, s, e) = go(d.path(), &av.join(n), c, &k); assert!(ok && e.is_empty(), "{n} {f} {e:?}"); let (a, b) = (probe(&ff, &av.join(n)).unwrap(), probe(&ff, &made(&s)).unwrap()); println!("{n} -> {f} {b:?} {}KB", fs::metadata(made(&s)).unwrap().len() / 1024);
        assert_eq!(if b.video.is_empty() { &b.audio } else { &b.video }, code, "{n} {f}"); assert_eq!(k.bytes.load(Relaxed), k.all.load(Relaxed)); assert!((a.secs - b.secs).abs() < 0.5); if f != "gif" && !audio && !a.audio.is_empty() { assert!(!b.audio.is_empty()) } if a.cover && f != "wav" { assert!(b.cover, "{f}") } if n == "r.mov" { assert_eq!((b.w, b.h), (720, 1280)) } if n == "a.mp4" && px == 1280 { assert_eq!((b.w, b.h), (1280, 720)) } }); });
    let d = tempfile::tempdir().unwrap(); let e = |n: &str, f: &str, tool: &Path| { let r = go(d.path(), &av.join(n), Conv { tool: tool.into(), audio: f == "mp3", ..cv(f, 0) }, &Ctl::alone()).2; r.first().map(|f| f.why.clone()).unwrap_or_default() }; assert_eq!(e("mute.mkv", "mp3", &ff), "noaudio"); assert_eq!(e("a.mp4", "mkv", Path::new("/없음")), "notool"); assert_eq!(e("c.mp3", "mp4", &ff), "novideo"); assert_ne!(e("cut.mp4", "mkv", &ff), ""); assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
    // 중간에 멈추면 만들던 파일이 남지 않습니다
    let c = Ctl::alone(); std::thread::scope(|t| { t.spawn(|| { while c.bytes.load(Relaxed) == 0 { std::thread::sleep(Duration::from_millis(5)) } c.stop() }); let at = Instant::now(); assert!(!go(d.path(), &av.join("a.mp4"), Conv { tool: ff.clone(), ..cv("webm", 0) }, &c).0); assert!(at.elapsed() < Duration::from_secs(20)) }); assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}
/// 실제로 내려받아 봅니다. NET=1일 때만
#[test]
fn downloads_tool() {
    if std::env::var_os("NET").is_none() { return } let d = tempfile::tempdir().unwrap(); let mut n = 0; assert_eq!(install(d.path(), TOOL_URL, "다름", &mut |k| { n = k; k < 1 << 20 }), Err("stop".into())); assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1); assert_eq!(filebrook_core::net::list(d.path())[0].end, "stop"); assert_eq!(install(d.path(), "https://github.com/BtbN/FFmpeg-Builds/releases/download/none/x.zip", "", &mut |_| true), Err("net".into()));
    install(d.path(), TOOL_URL, TOOL_SHA, &mut |k| { n = k; true }).unwrap(); assert_eq!(n, TOOL_SIZE); let mut l: Vec<_> = fs::read_dir(d.path().join("ffmpeg")).unwrap().map(|x| x.unwrap().file_name().into_string().unwrap()).collect(); l.sort(); println!("{l:?}"); assert!(tool(d.path()).is_file()); assert_eq!(l.len(), 9);
}

/// Windows에 있는 코덱으로 읽는 길(HEIC에 쓰는 것)을 흔한 형식으로 확인합니다
#[cfg(windows)]
#[test]
fn windows_codec() { let (w, h, b) = filebrook_core::sys::decode(&file("turn.jpg")).unwrap(); assert_eq!((w, h, b.len()), (400, 300, 480_000)); assert!(near(&b[(20 * 400 + 20) * 4..][..3], [230, 20, 20])); assert!(near(&b[(250 * 400 + 300) * 4..][..3], [30, 60, 200])); assert_eq!(filebrook_core::sys::decode(&file("fake.png")), Err("codec".into())); }
