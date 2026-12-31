//! 휴지통. Windows 휴지통의 파일 모양($I 정보 파일과 $R 실제 파일)을 직접 읽어 목록을 보여 주고 되돌립니다.
use crate::{ops::{free, why}, sys};
use serde::Serialize;
use std::{ffi::OsStr, fs, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering::Relaxed}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Serialize, Clone, Debug)]
pub struct Binned { pub bin: PathBuf, pub from: PathBuf, pub size: u64, pub at: i64, pub dir: bool }

/// 휴지통으로 보내는 방법. 시험할 때는 진짜 휴지통 대신 폴더를 씁니다.
pub trait Bin: Send + Sync {
    /// 휴지통에 들어간 위치를 돌려줍니다. 휴지통을 쓸 수 없으면 지우지 않고 "nobin"으로 실패합니다.
    fn put(&self, path: &Path) -> Result<PathBuf, String>;
    fn dirs(&self) -> Vec<PathBuf>;
}
pub struct Real;
impl Bin for Real { fn put(&self, p: &Path) -> Result<PathBuf, String> { sys::trash(p) } fn dirs(&self) -> Vec<PathBuf> { sys::bins() } }

/// 폴더로 흉내 낸 휴지통(개발과 시험용)
pub struct Folder(pub PathBuf);
impl Bin for Folder {
    fn put(&self, p: &Path) -> Result<PathBuf, String> {
        static N: AtomicU64 = AtomicU64::new(0);
        fs::create_dir_all(&self.0).map_err(|e| why(&e))?;
        let e = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let r = self.0.join(format!("$R{:X}{:03X}{e}", now(), N.fetch_add(1, Relaxed)));
        let m = fs::symlink_metadata(p).map_err(|e| why(&e))?;
        fs::write(info(&r).unwrap(), pack(p, m.len(), now())).map_err(|e| why(&e))?;
        if let Err(e) = sys::rename_new(p, &r) { let _ = fs::remove_file(info(&r).unwrap()); return Err(why(&e)) }
        Ok(r)
    }
    fn dirs(&self) -> Vec<PathBuf> { vec![self.0.clone()] }
}

pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
/// $RABC.txt의 정보 파일은 $IABC.txt
fn info(r: &Path) -> Option<PathBuf> { let n = r.file_name()?.to_str()?; Some(r.with_file_name(format!("$I{}", n.strip_prefix("$R")?))) }

const EPOCH: i64 = 11_644_473_600_000;
pub fn pack(from: &Path, size: u64, at: i64) -> Vec<u8> {
    let w: Vec<u16> = from.to_string_lossy().encode_utf16().chain([0]).collect();
    let mut o = 2u64.to_le_bytes().to_vec(); o.extend(size.to_le_bytes()); o.extend(((at + EPOCH) * 10_000).to_le_bytes()); o.extend((w.len() as u32).to_le_bytes()); o.extend(w.iter().flat_map(|c| c.to_le_bytes())); o
}
fn unpack(b: &[u8]) -> Option<(PathBuf, u64, i64)> {
    let n = |i: usize| Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?));
    // 1은 Windows 8까지, 2는 Windows 10부터의 모양입니다.
    let text = match n(0)? { 1 => b.get(24..)?, 2 => b.get(28..)?, _ => return None };
    let w: Vec<u16> = crate::entry::wide(text).take_while(|c| *c != 0).collect();
    if w.is_empty() { return None }
    Some((String::from_utf16_lossy(&w).into(), n(8)?, (n(16)? / 10_000) as i64 - EPOCH))
}
fn read(r: &Path) -> Option<Binned> { let (from, size, at) = unpack(&fs::read(info(r)?).ok()?)?; let m = fs::symlink_metadata(r).ok()?; Some(Binned { bin: r.into(), from, size, at, dir: m.is_dir() }) }

pub fn list(dirs: &[PathBuf]) -> Vec<Binned> {
    let mut v: Vec<Binned> = dirs.iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().filter(|d| d.file_name().to_string_lossy().starts_with("$R")).filter_map(|d| read(&d.path())).collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.at)); v
}
/// 휴지통 안의 항목이 맞는지. 다른 곳의 파일을 지우는 일을 막습니다.
pub fn owns(dirs: &[PathBuf], r: &Path) -> bool { r.file_name().and_then(OsStr::to_str).is_some_and(|n| n.starts_with("$R")) && r.parent().is_some_and(|p| dirs.iter().any(|d| d == p)) }

/// 휴지통에 넣기 전의 위치
pub fn home(r: &Path) -> Option<PathBuf> { read(r).map(|b| b.from) }
/// 원래 위치로. 원래 폴더가 없으면 다시 만들고, 같은 이름이 있으면 exact가 아닐 때만 번호를 붙입니다.
pub fn restore(r: &Path, exact: bool) -> Result<PathBuf, String> {
    let b = read(r).ok_or("missing")?; let dir = b.from.parent().ok_or("missing")?; let name = b.from.file_name().ok_or("missing")?.to_string_lossy().into_owned();
    fs::create_dir_all(dir).map_err(|e| why(&e))?;
    let to = if exact { b.from.clone() } else { dir.join(free(dir, &name, b.dir)) };
    sys::rename_new(r, &to).map_err(|e| why(&e))?;
    let _ = fs::remove_file(info(r).unwrap()); Ok(to)
}
pub fn purge(r: &Path) -> Result<(), String> {
    let m = fs::symlink_metadata(r).map_err(|e| why(&e))?;
    if m.is_dir() { fs::remove_dir_all(r) } else { fs::remove_file(r) }.map_err(|e| why(&e))?;
    if let Some(i) = info(r) { let _ = fs::remove_file(i); } Ok(())
}
