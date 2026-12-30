//! 개발용 대역. 프로그램은 Windows에서만 배포합니다.
pub use crate::entry::{Drive, Opened, Using};
use std::{cmp::Ordering, path::{Path, PathBuf}};

pub type SortKey = String;
pub fn sort_key(s: &str) -> SortKey { s.to_lowercase() }
pub fn compare(a: &SortKey, b: &SortKey) -> Ordering { a.cmp(b) }
pub fn type_name(ext: &str) -> String { if ext == "/" { "폴더".into() } else { format!("{} 파일", ext.to_uppercase()) } }
pub fn ansi(b: &[u8]) -> String { String::from_utf8_lossy(b).into() }
pub fn drives() -> Vec<Drive> { vec![Drive { id: "root".into(), path: "/".into(), label: String::new(), letter: "/".into(), kind: "fixed", fs: String::new(), total: 0, free: 0, system: true }] }
pub fn disks() -> Vec<(String, crate::health::Health)> { vec![] }
pub fn known() -> Vec<(&'static str, PathBuf)> { vec![] }
pub fn cloud_roots() -> Vec<PathBuf> { vec![] }
pub fn thumbnail(_: &Path, _: u32, _: bool) -> Option<Vec<u8>> { None }
pub fn open(_: &Path) -> Result<(), String> { Err("unsupported".into()) }
pub fn language() -> String { "ko-KR".into() }
pub fn version() -> String { "Linux".into() }
pub fn no_reports() {}

/* 파일 작업의 대역 */
pub struct Com; impl Com { pub fn new() -> Self { Com } }
pub fn rename_new(a: &Path, b: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(b).is_ok() { return Err(std::io::ErrorKind::AlreadyExists.into()) }
    std::fs::rename(a, b)
}
pub fn copy(a: &Path, b: &Path, tick: &mut dyn FnMut(u64) -> bool) -> std::io::Result<()> {
    use std::io::{Read, Write};
    let (mut f, mut g, mut buf, mut n) = (std::fs::File::open(a)?, std::fs::File::create_new(b)?, vec![0u8; 1 << 16], 0);
    loop { let k = f.read(&mut buf)?; if k == 0 { break } g.write_all(&buf[..k])?; n += k as u64; if !tick(n) { return Err(std::io::ErrorKind::Interrupted.into()) } }
    keep_times(b, &f.metadata()?)
}
pub fn keep_times(p: &Path, m: &std::fs::Metadata) -> std::io::Result<()> { std::fs::File::open(p)?.set_times(std::fs::FileTimes::new().set_modified(m.modified()?)) }
pub fn same_volume(a: &Path, b: &Path) -> bool { use std::os::unix::fs::MetadataExt; matches!((std::fs::symlink_metadata(a), std::fs::metadata(b)), (Ok(a), Ok(b)) if a.dev() == b.dev()) }
fn fake() -> PathBuf { std::env::temp_dir().join("myfiles-bin") }
pub fn bins() -> Vec<PathBuf> { vec![fake()] }
pub fn trash(p: &Path) -> Result<PathBuf, String> { use crate::bin::Bin; crate::bin::Folder(fake()).put(p) }
pub fn bin_changed() {}
pub fn shortcut(to: &Path, at: &Path) -> Result<(), String> { std::os::unix::fs::symlink(to, at).map_err(|e| crate::ops::why(&e)) }
pub fn system_dirs() -> (Vec<PathBuf>, Vec<PathBuf>) { (vec![], vec!["/".into()]) }
pub fn clip_set(_: &[PathBuf], _: bool) -> Result<(), String> { Err("unsupported".into()) }
pub fn clip_get() -> Option<(Vec<PathBuf>, bool)> { None }
pub fn pixels(_: &Path, _: u32) -> Option<(usize, usize, Vec<u8>)> { None }
pub fn file_id(p: &Path) -> Option<(u64, u64)> { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino())) }
pub fn target(p: &Path) -> Option<PathBuf> { std::fs::read_link(p).ok() }
pub fn here(_: &Path) -> bool { true }
pub fn room(_: &Path) -> Option<u64> { None }
pub fn decode(_: &Path) -> Result<(u32, u32, Vec<u8>), String> { Err("codec".into()) }
pub fn pause(c: &std::process::Child, on: bool) { let _ = std::process::Command::new("kill").args([if on { "-STOP" } else { "-CONT" }, &c.id().to_string()]).status(); }
pub fn opened() -> Vec<Opened> { vec![] }
pub fn busy(_: &Path) -> bool { false }
pub fn boot_set(_: bool, _: bool) -> Result<(), String> { Ok(()) }
pub fn boot_get() -> (bool, bool) { (false, true) }
pub fn menu_set(_: &str, _: &[(String, String)]) -> Result<(), String> { Ok(()) }
pub fn ident(p: &Path) -> Option<(u64, u64)> { file_id(p) }
pub fn by_id(_: &Path, _: (u64, u64)) -> Option<PathBuf> { None }
pub fn using(_: &[PathBuf]) -> Vec<Using> { vec![] }
pub fn ask_window(_: u32, _: &Path, _: bool) -> Result<(), String> { Err("nowindow".into()) }
pub fn pin(_: &Path, _: bool) -> Result<(), String> { Ok(()) }
pub fn pc() -> String { "PC".into() }
pub fn window_icon(_: isize) {}
