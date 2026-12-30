//! 다른 프로그램에서 옮긴 파일을 다시 찾아 즐겨찾기, 태그, 보호, 스냅샷을 이어 줍니다.
//! 표시를 붙인 파일마다 Windows가 매긴 번호와 크기, 날짜를 적어 두었다가, 파일이 사라지면 그것으로 찾습니다.
use crate::{entry, index::{write_safely, Index}, ops::{exists, low}, sys};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io, path::{Path, PathBuf}};

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Ident { pub path: PathBuf, pub dir: bool, pub size: u64, pub modified: i64, pub created: i64, /** 드라이브 번호와 파일 번호. 다른 컴퓨터에서 온 것은 0 */ pub id: (u64, u64) }
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Found { pub from: PathBuf, pub to: PathBuf, pub at: i64 }
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Links { pub ids: Vec<Ident>, /** 최근에 다시 연결한 것. 새것이 앞 */ pub found: Vec<Found> }

pub fn ident(p: &Path) -> Option<Ident> { let e = entry::one(p)?; Some(Ident { path: p.into(), dir: e.dir, size: e.size, modified: e.modified, created: e.created, id: sys::ident(p).unwrap_or_default() }) }
/// 드라이브는 연결되어 있는데 그 자리에 없는지. 떼어 둔 드라이브와 권한이 없는 곳은 사라진 것이 아닙니다.
pub fn gone(p: &Path) -> bool { !exists(p) && p.ancestors().last().is_some_and(|r| r != p && r.exists()) }

impl Links {
    pub fn load(f: &Path) -> Links { fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, f: &Path) -> io::Result<()> { write_safely(f, &serde_json::to_vec(self)?) }
    pub fn of(&self, p: &Path) -> Option<&Ident> { let k = low(p); self.ids.iter().find(|i| low(&i.path) == k) }
    /// 지금 있는 것은 새로 적고, 사라진 것은 적어 둔 것을 지킵니다. 바뀐 것이 있으면 true
    pub fn remember(&mut self, want: &[PathBuf]) -> bool {
        let mut old: HashMap<PathBuf, Ident> = std::mem::take(&mut self.ids).into_iter().map(|i| (low(&i.path), i)).collect(); let (n, mut hit) = (old.len(), false);
        for p in want { let k = low(p); if self.ids.iter().any(|i| low(&i.path) == k) { continue } let was = old.remove(&k); let new = ident(p).or_else(|| was.clone()); hit |= new != was; self.ids.extend(new) }
        hit || self.ids.len() != n
    }
    /// 같은 드라이브 안에서 옮기거나 이름을 바꾼 것은 번호가 그대로라 틀림없이 찾습니다. 휴지통에 있는 것은 뺍니다.
    pub fn moved(&self, p: &Path) -> Option<PathBuf> {
        let i = self.of(p)?; if i.id.1 == 0 { return None } let to = sys::by_id(p, i.id)?; let e = entry::one(&to)?;
        // 번호는 지운 뒤 다른 파일이 물려받을 수 있어 만든 날짜도 봅니다.
        (e.dir == i.dir && e.created == i.created && low(&to) != low(p) && !to.components().any(|c| c.as_os_str().eq_ignore_ascii_case("$recycle.bin"))).then_some(to)
    }
    /// 틀림없다고 할 수는 없지만 비슷한 것. (위치, 이름도 같은지)
    pub fn alike(&self, p: &Path, x: &Index) -> Option<(PathBuf, bool)> {
        let i = self.of(p)?; let name = p.file_name()?.to_string_lossy().to_lowercase(); let same = |q: &Path| q.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == name);
        if i.dir { let l: Vec<PathBuf> = x.search(&name, true).into_iter().filter(|e| e.e.dir).map(|e| e.path()).filter(|q| same(q) && low(q) != low(p) && q.is_dir()).take(2).collect(); return (l.len() == 1).then(|| (l[0].clone(), true)) }
        if i.size == 0 { return None } let l: Vec<PathBuf> = x.twins(i.size, i.modified).into_iter().filter(|q| low(q) != low(p) && entry::one(q).is_some_and(|e| e.size == i.size && near(e.modified, i.modified))).collect();
        l.iter().find(|q| same(q)).map(|q| (q.clone(), true)).or_else(|| (l.len() == 1 && entry::ext(&l[0].to_string_lossy()) == entry::ext(&name)).then(|| (l[0].clone(), false)))
    }
    pub fn note(&mut self, from: &Path, to: &Path, at: i64) { self.found.insert(0, Found { from: from.into(), to: to.into(), at }); self.found.truncate(30) }
}
/// USB(FAT)는 날짜를 2초 단위로 적습니다.
pub fn near(a: i64, b: i64) -> bool { (a - b).abs() <= 2000 }
