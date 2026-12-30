//! 즐겨찾기와 태그. 파일에는 아무것도 쓰지 않고, Filebrook에서 옮기거나 이름을 바꾸면 따라갑니다.
use crate::{settings, ops::{low, settle, Step}};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, io, path::{Path, PathBuf}};

/// 즐겨찾기의 그룹. 한 항목은 한 그룹에만 들어갑니다.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Group { pub name: String, /** 중요 표시 */ pub hot: bool, /** 접힘 */ pub shut: bool, pub items: Vec<PathBuf> }
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Marks { pub favs: Vec<PathBuf>, pub groups: Vec<Group>, /** 만든 태그. 붙인 곳이 없어도 남습니다 */ pub names: Vec<String>, pub tags: Vec<(PathBuf, Vec<String>)> }
fn is(a: &Path, b: &Path) -> bool { low(a) == low(b) }

impl Marks {
    pub fn load(f: &Path) -> Marks { settings::read(f) }
    pub fn save(&self, f: &Path) -> io::Result<()> { settings::save(f, self) }

    pub fn fav(&mut self, paths: &[PathBuf], on: bool) { self.favs.retain(|p| on || !paths.iter().any(|q| is(p, q))); if on { for q in paths { if !self.favs.iter().any(|p| is(p, q)) { self.favs.push(q.clone()) } } } self.tidy() }
    /// 그룹 전체를 바꿉니다. 이름이 없거나 겹치는 그룹은 뺍니다.
    pub fn group(&mut self, l: Vec<Group>) {
        let mut seen = HashSet::new(); self.groups = l.into_iter().map(|g| Group { name: g.name.trim().into(), ..g }).filter(|g| !g.name.is_empty() && seen.insert(g.name.to_lowercase())).collect(); self.tidy()
    }
    /// 그룹에는 즐겨찾기인 항목만 한 번씩 남깁니다.
    fn tidy(&mut self) { if self.groups.is_empty() { return } let mut left: HashSet<PathBuf> = self.favs.iter().map(|p| low(p)).collect(); for g in &mut self.groups { g.items.retain(|p| left.remove(&low(p))) } }
    /// 항목이 들어 있는 그룹의 이름
    pub fn grouped(&self) -> HashMap<PathBuf, &str> { self.groups.iter().flat_map(|g| g.items.iter().map(|p| (low(p), &*g.name))).collect() }
    pub fn of(&self, p: &Path) -> &[String] { self.tags.iter().find(|t| is(&t.0, p)).map(|t| &*t.1).unwrap_or(&[]) }
    /// names는 남길 태그 전체 목록이고, 거기 없는 태그는 모든 항목에서 사라집니다.
    pub fn tag(&mut self, paths: &[PathBuf], on: &[String], off: &[String], names: Option<Vec<String>>) {
        for p in paths {
            let i = self.tags.iter().position(|t| is(&t.0, p)).unwrap_or_else(|| { self.tags.push((p.clone(), vec![])); self.tags.len() - 1 }); let l = &mut self.tags[i].1;
            l.retain(|t| !off.contains(t)); for t in on { if !l.contains(t) { l.push(t.clone()) } }
        }
        if let Some(n) = names { self.names = n; let n = &self.names; for t in &mut self.tags { t.1.retain(|x| n.contains(x)) } }
        for t in on { if !self.names.contains(t) { self.names.push(t.clone()) } }
        self.tags.retain(|t| !t.1.is_empty());
    }
    /// 이 태그가 붙은 항목. 고른 태그가 없으면 태그가 하나라도 붙은 것 전부
    pub fn find(&self, want: &[String], all: bool) -> Vec<PathBuf> { self.tags.iter().filter(|(_, t)| want.is_empty() || if all { want.iter().all(|w| t.contains(w)) } else { want.iter().any(|w| t.contains(w)) }).map(|t| t.0.clone()).collect() }

    fn rebase(&mut self, from: &Path, to: &Path) -> bool {
        let f = low(from); let n = from.components().count(); let mut hit = false;
        for p in self.favs.iter_mut().chain(self.groups.iter_mut().flat_map(|g| &mut g.items)).chain(self.tags.iter_mut().map(|t| &mut t.0)) { if low(p).starts_with(&f) { let rest: PathBuf = p.components().skip(n).collect(); *p = if rest.as_os_str().is_empty() { to.into() } else { to.join(rest) }; hit = true } }
        if hit { self.join() } hit
    }
    /// 옮긴 자리에 이미 표시가 있으면 하나로 합칩니다.
    fn join(&mut self) {
        let mut seen = HashSet::new(); self.favs.retain(|p| seen.insert(low(p))); self.tidy();
        let mut at: HashMap<PathBuf, usize> = HashMap::new(); for (p, t) in std::mem::take(&mut self.tags) { match at.get(&low(&p)) { Some(&i) => for x in t { let l = &mut self.tags[i].1; if !l.contains(&x) { l.push(x) } }, None => { at.insert(low(&p), self.tags.len()); self.tags.push((p, t)) } } }
    }
    /// 연결 정보를 지웁니다. 태그 이름은 남습니다.
    pub fn forget(&mut self, p: &Path) { self.favs.retain(|x| !is(x, p)); self.tidy(); self.tags.retain(|x| !is(&x.0, p)) }
    /// 작업이 끝난 뒤 옮긴 곳을 따라갑니다. 휴지통에 간 것은 복원할 수 있으니 그대로 둡니다. 바뀐 것이 있으면 true
    pub fn follow(&mut self, steps: &[Step]) -> bool {
        if self.favs.is_empty() && self.tags.is_empty() { return false }
        let (mut hit, mut dirs) = (false, HashMap::new());
        for s in settle(steps) { match s {
            Step::Moved { from, to } => {
                // 다른 드라이브로 옮긴 폴더는 파일마다 옮긴 기록만 있어서, 바깥 폴더의 짝을 찾아 둡니다.
                let (mut a, mut b) = (from.as_path(), to.as_path());
                while let (Some(x), Some(y)) = (a.parent(), b.parent()) { if a.file_name() != b.file_name() || dirs.contains_key(&low(x)) { break } dirs.insert(low(x), y.to_path_buf()); (a, b) = (x, y) }
                hit |= self.rebase(&from, &to)
            }
            Step::Rmdir { path } => if let Some(to) = dirs.get(&low(&path)).cloned() { hit |= self.rebase(&path, &to) },
            Step::Purged { path } => { let p = low(&path); let n = self.favs.len() + self.tags.len(); self.favs.retain(|x| !low(x).starts_with(&p)); self.tidy(); self.tags.retain(|x| !low(&x.0).starts_with(&p)); hit |= n != self.favs.len() + self.tags.len() }
            _ => {}
        } }
        hit
    }
}
