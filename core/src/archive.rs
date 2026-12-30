//! 압축 파일 읽고 쓰기: ZIP, 7z, TAR(.tar.gz 포함). 파일을 실제로 만드는 순서와 되돌리기는 ops가 맡습니다.
use crate::{entry, ops, sys};
use serde::Serialize;
use std::{collections::HashSet, fs::{self, File}, io::{self, BufReader, BufWriter, Read, Write}, path::{Path, PathBuf}, time::{Duration, UNIX_EPOCH}};
use unicode_normalization::UnicodeNormalization;

use crate::ops::Res;
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Part { pub name: String, pub size: u64, pub dir: bool, #[serde(skip)] pub time: i64 }
fn kind(p: &Path) -> &'static str { let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase(); if n.ends_with(".tar.gz") || n.ends_with(".tgz") { "tgz" } else { match &*entry::ext(&n) { "zip" => "zip", "7z" => "7z", "tar" => "tar", _ => "" } } }

fn z(e: zip::result::ZipError) -> String { match e { zip::result::ZipError::Io(e) => ops::why(&e), zip::result::ZipError::UnsupportedArchive(m) if m.to_lowercase().contains("password") => "password".into(), zip::result::ZipError::UnsupportedArchive(_) => "method".into(), _ => "broken".into() } }
fn s(e: sevenz_rust2::Error) -> String { use sevenz_rust2::Error::*; match e { Io(e, _) | FileOpen(e, _) => ops::why(&e), PasswordRequired | MaybeBadPassword(_) => "password".into(), UnsupportedCompressionMethod(m) if m.contains("AES") => "password".into(), UnsupportedCompressionMethod(_) | Unsupported(_) => "method".into(), Other(m) if m.starts_with("my:") => m[3..].to_string(), _ => "broken".into() } }

/// 압축 파일 안의 이름. 예전 한국어 압축 파일은 UTF-8이 아니라 Windows의 기본 글자 표로 적혀 있습니다.
fn decode(raw: &[u8]) -> String { match std::str::from_utf8(raw) { Ok(s) => s.into(), Err(_) => sys::ansi(raw) } }
/// 대상 폴더 밖으로 나가거나 Windows에서 쓸 수 없는 이름을 고칩니다. 풀 필요가 없는 것은 None
pub fn safe(name: &str) -> Option<PathBuf> {
    let mut o = PathBuf::new();
    for c in name.split(['/', '\\']) {
        if c.is_empty() || c == "." || c == ".." { continue } let c: String = c.nfc().map(|c| if c < ' ' || ":*?\"<>|".contains(c) { '_' } else { c }).collect(); let c = c.trim_start().trim_end_matches(['.', ' ']); let c = if c.is_empty() { "_".into() } else { c.to_string() };
        o.push(if ops::good_name(&c) { c } else { format!("_{}", c.chars().take(200).collect::<String>()) });
    }
    if o.as_os_str().is_empty() || o.starts_with("__MACOSX") { None } else { Some(o) }
}
fn local(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 { chrono::NaiveDate::from_ymd_opt(y, mo, d).and_then(|x| x.and_hms_opt(h, mi, s)).and_then(|t| t.and_local_timezone(chrono::Local).earliest()).map_or(0, |t| t.timestamp_millis()) }

/// 안의 항목을 차례로 넘깁니다. 파일 하나가 망가졌으면 f가 Err를 받아 다음으로 넘어갈 수 있습니다.
pub fn each(p: &Path, f: &mut dyn FnMut(Part, Res<&mut dyn Read>) -> Res<()>) -> Res<()> {
    let open = || File::open(p).map(BufReader::new).map_err(|e| ops::why(&e));
    match kind(p) {
        "zip" => {
            let mut a = zip::ZipArchive::new(open()?).map_err(z)?;
            for i in 0..a.len() {
                let part = { let x = a.by_index_raw(i).map_err(z)?; if x.is_symlink() { continue } Part { name: decode(x.name_raw()), size: x.size(), dir: x.is_dir(), time: x.last_modified().map_or(0, |t| local(t.year() as i32, t.month() as u32, t.day() as u32, t.hour() as u32, t.minute() as u32, t.second() as u32)) } };
                if part.dir { f(part, Ok(&mut io::empty()))?; continue }
                match a.by_index(i) { Ok(mut r) => f(part, Ok(&mut r))?, Err(e) => { let w = z(e); if w == "password" { return Err(w) } f(part, Err(w))? } }
            }
            Ok(())
        }
        "7z" => {
            let mut a = sevenz_rust2::ArchiveReader::new(open()?, sevenz_rust2::Password::empty()).map_err(s)?;
            a.for_each_entries(|e, r| {
                let time = if e.has_last_modified_date { let t: std::time::SystemTime = e.last_modified_date.into(); t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) } else { 0 };
                f(Part { name: e.name.clone(), size: e.size, dir: e.is_directory, time }, Ok(r)).map_err(|w| sevenz_rust2::Error::Other(format!("my:{w}").into()))?; io::copy(r, &mut io::sink()).map_err(|e| sevenz_rust2::Error::Io(e, "".into()))?; Ok(true)
            }).map_err(s)
        }
        k @ ("tar" | "tgz") => {
            let r: Box<dyn Read> = if k == "tar" { Box::new(open()?) } else { Box::new(flate2::read::GzDecoder::new(open()?)) }; let mut a = tar::Archive::new(r); let bad = |e: io::Error| if e.raw_os_error().is_some() { ops::why(&e) } else { "broken".to_string() };
            for e in a.entries().map_err(bad)? { let mut e = e.map_err(bad)?; let t = e.header().entry_type(); if !(t.is_file() || t.is_dir()) { continue } f(Part { name: decode(&e.path_bytes()), size: e.size(), dir: t.is_dir(), time: e.header().mtime().unwrap_or(0) as i64 * 1000 }, Ok(&mut e))? } Ok(())
        }
        _ => Err("method".into()),
    }
}
/// 풀기 전에 보여 줄 목록
pub fn list(p: &Path) -> Res<Vec<Part>> {
    let mut l = vec![];
    match kind(p) {
        // 목차만 읽으면 되는 형식은 내용을 풀지 않습니다.
        "zip" => { let mut a = zip::ZipArchive::new(ops::reader(p)?).map_err(z)?; for i in 0..a.len() { let x = a.by_index_raw(i).map_err(z)?; if x.encrypted() { return Err("password".into()) } l.push(Part { name: decode(x.name_raw()), size: x.size(), dir: x.is_dir(), time: 0 }) } }
        "7z" => { let a = sevenz_rust2::ArchiveReader::new(ops::reader(p)?, sevenz_rust2::Password::empty()).map_err(s)?; l.extend(a.archive().files.iter().map(|e| Part { name: e.name.clone(), size: e.size, dir: e.is_directory, time: 0 })) }
        _ => each(p, &mut |x, _| { l.push(x); Ok(()) })?,
    }
    l.retain(|x| safe(&x.name).is_some()); Ok(l)
}

/// 이미 압축된 형식은 다시 눌러도 줄지 않으므로 그대로 담습니다.
fn packed(name: &str) -> bool { matches!(&*entry::ext(name), "jpg" | "jpeg" | "heic" | "png" | "webp" | "gif" | "mp4" | "mov" | "mkv" | "avi" | "webm" | "mp3" | "m4a" | "aac" | "flac" | "zip" | "7z" | "rar" | "gz" | "docx" | "xlsx" | "pptx") }
struct One { path: PathBuf, name: String, m: fs::Metadata }
fn gather(p: &Path, name: String, l: &mut Vec<One>) -> Res<()> {
    let m = fs::symlink_metadata(p).map_err(|e| ops::why(&e))?; if m.file_type().is_symlink() { return Err("link".into()) }
    if m.is_dir() { l.push(One { path: p.into(), name: format!("{name}/"), m }); let mut d: Vec<_> = fs::read_dir(p).and_then(|r| r.collect::<io::Result<Vec<_>>>()).map_err(|e| ops::why(&e))?; d.sort_by_key(|d| d.file_name()); for d in d { if d.file_type().is_ok_and(|t| t.is_symlink()) { continue } gather(&d.path(), format!("{name}/{}", d.file_name().to_string_lossy()), l)? } } else { l.push(One { path: p.into(), name, m }) } Ok(())
}
/// 읽는 만큼 진행률을 올리고, 멈추라고 하면 멈추는 읽개
pub struct Watched<'a, R> { pub r: R, pub tick: &'a mut dyn FnMut(u64) -> bool }
impl<R: Read> Read for Watched<'_, R> { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { let n = self.r.read(b)?; if (self.tick)(n as u64) { Ok(n) } else { Err(io::Error::other("my:stop")) } } }
fn ours(e: io::Error) -> String { if e.to_string().contains("my:stop") { ops::STOP.into() } else { ops::why(&e) } }

/// 고른 항목을 out에 담습니다. 하나라도 읽지 못하면 빠진 채로 만들지 않고 그 까닭과 경로를 돌려줍니다.
pub fn pack(srcs: &[PathBuf], out: &Path, ext: &str, at: &mut dyn FnMut(&Path), tick: &mut dyn FnMut(u64) -> bool) -> Result<(), (PathBuf, String)> {
    let first = srcs.first().cloned().unwrap_or_default(); let all = |w: String| (first.clone(), w); let (mut l, mut used) = (vec![], HashSet::new());
    for p in srcs { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let (stem, x) = match n.rfind('.') { Some(i) if i > 0 && !p.is_dir() => n.split_at(i), _ => (&*n, "") }; let name = std::iter::once(n.clone()).chain((2..).map(|i| format!("{stem} ({i}){x}"))).find(|c| used.insert(c.to_lowercase())).unwrap(); gather(p, name, &mut l).map_err(|w| (p.clone(), w))? }
    let open = |o: &One| File::open(&o.path).map_err(|e| (o.path.clone(), ops::why(&e))); let file = || File::create(out).map_err(|e| all(ops::why(&e)));
    match ext {
        "zip" => {
            let mut w = zip::ZipWriter::new(BufWriter::new(file()?)); let err = |o: &One, e: zip::result::ZipError| (o.path.clone(), match e { zip::result::ZipError::Io(e) => ours(e), e => z(e) });
            for o in &l {
                at(&o.path); let t = entry_time(&o.m); let opt = zip::write::SimpleFileOptions::default().large_file(o.m.len() > 3 << 30).compression_method(if packed(&o.name) { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated }).last_modified_time(t);
                if o.m.is_dir() { w.add_directory(&*o.name, opt).map_err(|e| err(o, e))?; continue }
                w.start_file(&*o.name, opt).map_err(|e| err(o, e))?; let n = io::copy(&mut Watched { r: open(o)?, tick }, &mut w).map_err(|e| (o.path.clone(), ours(e)))?; if n != o.m.len() { return Err((o.path.clone(), "changed".into())) }
            }
            w.finish().map_err(|e| all(z(e)))?.flush().map_err(|e| all(ops::why(&e)))
        }
        "7z" => {
            let mut w = sevenz_rust2::ArchiveWriter::new(file()?).map_err(|e| all(s(e)))?;
            for o in &l { at(&o.path); let mut e = sevenz_rust2::ArchiveEntry::from_path(&o.path, o.name.trim_end_matches('/').to_string());
                // 이 라이브러리는 아래 값이 거짓일 때 쓸데없는 "anti" 칸을 적어서, 까다로운 프로그램이 열지 못합니다. 참으로 두면 적지 않습니다.
                e.is_anti_item = true;
                let mut stop = false; let r = if o.m.is_dir() { w.push_archive_entry::<&[u8]>(e, None) } else { let mut t = |n| { let go = tick(n); stop |= !go; go }; w.push_archive_entry(e, Some(Watched { r: open(o)?, tick: &mut t })) }; if stop { return Err((o.path.clone(), ops::STOP.into())) } r.map_err(|e| (o.path.clone(), s(e)))?; }
            w.finish().map(|_| ()).map_err(|e| all(ops::why(&e)))
        }
        "tar" => {
            let mut w = tar::Builder::new(BufWriter::new(file()?));
            for o in &l { at(&o.path); let mut h = tar::Header::new_gnu(); h.set_mtime(o.m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())); h.set_mode(if o.m.is_dir() { 0o755 } else { 0o644 }); if o.m.is_dir() { h.set_entry_type(tar::EntryType::Directory); h.set_size(0); w.append_data(&mut h, &o.name, io::empty()).map_err(|e| (o.path.clone(), ours(e)))? } else { h.set_entry_type(tar::EntryType::Regular); h.set_size(o.m.len()); let mut n = 0; let mut t = |k| { n += k; tick(k) }; w.append_data(&mut h, &o.name, Watched { r: open(o)?.take(o.m.len()), tick: &mut t }).map_err(|e| (o.path.clone(), ours(e)))?; if n != o.m.len() { return Err((o.path.clone(), "changed".into())) } } }
            w.into_inner().and_then(|mut w| w.flush()).map_err(|e| all(ops::why(&e)))
        }
        _ => Err(all("method".into())),
    }
}
fn entry_time(m: &fs::Metadata) -> zip::DateTime {
    use chrono::{Datelike, Timelike}; let t: chrono::DateTime<chrono::Local> = m.modified().unwrap_or(UNIX_EPOCH + Duration::from_secs(315_619_200)).into();
    zip::DateTime::from_date_and_time(t.year().clamp(1980, 2107) as u16, t.month() as u8, t.day() as u8, t.hour() as u8, t.minute() as u8, t.second() as u8).unwrap_or_default()
}
