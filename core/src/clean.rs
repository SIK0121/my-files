//! 정리 도우미: 빈 폴더, 깨진 바로 가기, 오래된 설치 파일. 찾기만 하고, 지우기 직전에 다시 확인합니다.
use crate::{dupes::app_dir, entry, index::Index, sys, view::Item};
use serde::Serialize;
use std::{fs, path::{Path, PathBuf}};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Found { pub path: PathBuf, pub to: Option<PathBuf>, pub size: u64, pub days: i64 }
fn found(path: PathBuf) -> Found { Found { path, to: None, size: 0, days: 0 } }

/// 숨긴 파일까지 하나도 없는 폴더. 읽을 수 없으면 비었다고 보지 않습니다.
pub fn is_empty(p: &Path) -> bool { entry::one(p).is_some_and(|e| e.dir && e.flags & (entry::LINK | entry::ONLINE) == 0) && fs::read_dir(p).is_ok_and(|mut d| d.next().is_none()) }
pub fn empties(l: Vec<PathBuf>) -> Vec<Found> { let mut l: Vec<_> = l.into_iter().filter(|p| !app_dir(p) && is_empty(p)).map(found).collect(); l.sort_by(|a, b| a.path.cmp(&b.path)); l }

/// 가리키는 파일이나 폴더가 없어진 바로 가기. 연결되지 않은 드라이브나 네트워크를 가리키면 깨졌다고 보지 않습니다.
pub fn lost(p: &Path) -> Option<PathBuf> {
    let t = sys::target(p)?; if t.as_os_str().is_empty() || !t.is_absolute() || !sys::here(&t) { return None }
    matches!(fs::symlink_metadata(&t), Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory)).then_some(t)
}
fn is_link(name: &str) -> bool { entry::ext(name) == "lnk" }
/// 설치 파일로 볼 이름인지. 설치하지 않고 바로 쓰는 프로그램(.exe)이 섞이지 않도록 이름을 봅니다.
pub fn is_setup(name: &str) -> bool {
    let n = name.to_lowercase(); match &*entry::ext(&n) { "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" => true, "exe" => ["setup", "install", "설치", "セットアップ", "インストール"].iter().any(|w| n.contains(w)) && !n.starts_with("unins"), _ => false }
}
pub fn pool(ix: &Index) -> Vec<Item> { ix.under(None, false, None).into_iter().filter(|i| i.e.flags & entry::ONLINE == 0 && (is_link(&i.e.name) || is_setup(&i.e.name)) && !app_dir(&i.at)).collect() }
/// (깨진 바로 가기, 설치 파일)
pub fn files(l: Vec<Item>, now: i64) -> (Vec<Found>, Vec<Found>) {
    let (mut links, mut setups) = (vec![], vec![]);
    for i in l {
        if is_link(&i.e.name) { let p = i.path(); if let Some(t) = lost(&p) { links.push(Found { to: Some(t), ..found(p) }) } }
        else if is_setup(&i.e.name) { let p = i.path(); if let Some(e) = entry::one(&p) { setups.push(Found { size: e.size, days: (now - if e.created != 0 { e.created } else { e.modified }) / 86_400_000, ..found(p) }) } }
    }
    setups.sort_by_key(|f| std::cmp::Reverse(f.size)); links.sort_by(|a, b| a.path.cmp(&b.path)); (links, setups)
}
/// 지우기 직전의 확인
pub fn still(kind: &str, p: &Path) -> bool { let n = p.file_name().unwrap_or_default().to_string_lossy(); match kind { "empty" => is_empty(p), "broken" => is_link(&n) && lost(p).is_some(), "setup" => is_setup(&n) && p.is_file(), _ => false } }
