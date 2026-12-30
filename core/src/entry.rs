//! 폴더 하나의 내용 읽기
use serde::Serialize;
use std::{fs, io, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

pub const HIDDEN: u8 = 1;
/// 온라인에만 있는 파일. 내용을 읽으면 내려받게 되므로 목록과 미리 보기에서 내용을 열지 않습니다.
pub const ONLINE: u8 = 2;
pub const SYSTEM: u8 = 4;
/// 다른 곳을 가리키는 폴더(바로 가기 폴더, 연결된 폴더). 스캔할 때 따라가지 않습니다.
pub const LINK: u8 = 8;
/// 즐겨찾기에 있지만 지금은 찾을 수 없음
pub const GONE: u8 = 16;
/// OneDrive에서 "항상 이 장치에 유지"로 둔 파일
pub const PIN: u8 = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub name: String, pub dir: bool, pub size: u64, pub modified: i64, pub created: i64, pub flags: u8 }

#[derive(Serialize, Clone, Debug)]
pub struct Drive { /** 드라이브 문자가 바뀌어도 같은 드라이브를 알아보는 고유 번호 */ pub id: String, pub path: String, pub label: String, pub letter: String, pub kind: &'static str, /** NTFS, exFAT 등 */ pub fs: String, pub total: u64, pub free: u64, pub system: bool }
/// 다른 프로그램이 열어 둔 폴더와 파일
#[derive(Serialize, Clone, Debug)]
pub struct Opened { pub path: PathBuf, pub dir: bool, /** 파일 탐색기는 explorer */ pub app: String, /** 연 시각. 모르면 0 */ pub at: i64 }
/// 파일을 쓰고 있는 프로그램
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Using { pub path: PathBuf, pub pid: u32, pub app: String, /** 프로그램을 시작한 때 */ pub at: i64 }

/// 두 바이트씩 적힌 글자(UTF-16)
pub fn wide(b: &[u8]) -> impl Iterator<Item = u16> + '_ { b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])) }

fn ms(t: io::Result<SystemTime>) -> i64 {
    match t.map(|t| t.duration_since(UNIX_EPOCH)) { Ok(Ok(d)) => d.as_millis() as i64, Ok(Err(e)) => -(e.duration().as_millis() as i64), Err(_) => 0 }
}

#[cfg(windows)]
fn flags(_: &str, m: &fs::Metadata) -> u8 {
    use std::os::windows::fs::MetadataExt;
    let a = m.file_attributes();
    // 0x1000 OFFLINE, 0x40000 RECALL_ON_OPEN, 0x400000 RECALL_ON_DATA_ACCESS
    (if a & 2 != 0 { HIDDEN } else { 0 }) | (if a & 4 != 0 { SYSTEM } else { 0 }) | (if a & 0x441000 != 0 { ONLINE } else { 0 }) | (if a & 0x80000 != 0 { PIN } else { 0 })
}
#[cfg(not(windows))]
fn flags(name: &str, _: &fs::Metadata) -> u8 { if name.starts_with('.') { HIDDEN } else { 0 } }

pub fn from_dir_entry(d: &fs::DirEntry) -> Option<Entry> { make(d.file_name().to_string_lossy().into_owned(), d.metadata().ok()?, &d.path()) }
pub fn one(p: &Path) -> Option<Entry> { make(p.file_name()?.to_string_lossy().into_owned(), fs::symlink_metadata(p).ok()?, p) }
fn make(name: String, m: fs::Metadata, p: &Path) -> Option<Entry> {
    let link = m.file_type().is_symlink();
    // 바로 가기 폴더는 metadata()로는 폴더인지 알 수 없어서 가리키는 곳을 한 번 확인합니다.
    let dir = m.is_dir() || (link && fs::metadata(p).map(|t| t.is_dir()).unwrap_or(false));
    let f = flags(&name, &m) | if link { LINK } else { 0 };
    Some(Entry { dir, size: if dir { 0 } else { m.len() }, modified: ms(m.modified()), created: ms(m.created()), flags: f, name })
}

pub fn list(path: &Path, hidden: bool) -> io::Result<Vec<Entry>> {
    Ok(fs::read_dir(path)?.flatten().filter_map(|d| from_dir_entry(&d)).filter(|e| hidden || !is_hidden(e.flags)).collect())
}
pub fn is_hidden(f: u8) -> bool { f & (HIDDEN | SYSTEM) != 0 }

/// 탐색 창에서 펼칠 수 있는 폴더인지
pub fn has_subdir(path: &Path, hidden: bool) -> bool {
    fs::read_dir(path).map(|r| r.flatten().any(|d| from_dir_entry(&d).is_some_and(|e| e.dir && (hidden || !is_hidden(e.flags))))).unwrap_or(false)
}

/// "2026-12-28 21:05" (이 컴퓨터의 시간대)
pub fn when(ms: i64) -> String {
    if ms == 0 { return String::new() }
    chrono::DateTime::from_timestamp_millis(ms).map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

pub fn ext(name: &str) -> String {
    match name.rfind('.') { Some(i) if i > 0 => name[i + 1..].to_lowercase(), _ => String::new() }
}
/// 아이콘과 미리 보기 방식을 고르는 큰 갈래
pub fn kind(name: &str) -> &'static str {
    match ext(name).as_str() {
        "jpg" | "jpeg" | "jfif" | "png" | "gif" | "bmp" | "webp" | "heic" | "heif" | "avif" | "tif" | "tiff" | "ico" | "svg" | "dng" | "cr2" | "cr3" | "nef" | "arw" => "image",
        "mp4" | "mov" | "mkv" | "avi" | "wmv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp" | "mts" | "m2ts" => "video",
        "mp3" | "m4a" | "flac" | "wav" | "wma" | "aac" | "ogg" | "opus" => "music",
        "pdf" => "pdf",
        "xls" | "xlsx" | "xlsm" | "csv" | "cell" => "sheet",
        "doc" | "docx" | "hwp" | "hwpx" | "ppt" | "pptx" | "show" | "rtf" | "odt" => "doc",
        "txt" | "md" | "log" | "ini" | "json" | "xml" | "yml" | "yaml" | "srt" | "smi" => "text",
        "zip" | "7z" | "rar" | "alz" | "egg" | "tar" | "gz" | "iso" => "zip",
        "exe" | "msi" | "msix" | "appx" => "app",
        _ => "file",
    }
}
pub fn is_online(path: &Path) -> bool { fs::symlink_metadata(path).map(|m| flags("", &m) & ONLINE != 0).unwrap_or(false) }
/// 하위 폴더까지 모두 읽습니다. 연결된 폴더는 따라가지 않습니다. go가 false면 그만둡니다.
pub fn walk(path: &Path, deep: bool, hidden: bool, go: &dyn Fn() -> bool, out: &mut Vec<(std::sync::Arc<Path>, Entry)>) {
    if !go() { return } let at: std::sync::Arc<Path> = path.into();
    for e in list(path, hidden).unwrap_or_default() { if !e.dir { out.push((at.clone(), e)) } else if deep && e.flags & LINK == 0 { walk(&path.join(&e.name), deep, hidden, go, out) } }
}
