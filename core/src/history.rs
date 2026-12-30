//! 작업 기록. 작업마다 요약 파일 하나와, 한 일을 한 줄씩 적는 파일 하나를 둡니다.
use crate::{bin, index::write_safely, ops::{settle, Base, Fail, Kind, Step}};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::{Path, PathBuf}};

const KEEP: usize = 300;
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Summary {
    pub id: u64, pub kind: Kind, /** 고른 항목 수 */ pub n: usize, /** 첫 항목 */ pub name: String, #[serde(default)] pub to: Option<PathBuf>,
    /// run, done, part(일부 실패), cancel, cut(프로그램이 꺼져 중단됨)
    pub state: String, pub done: usize, #[serde(default)] pub skipped: usize, #[serde(default)] pub bad: usize, #[serde(default)] pub fails: Vec<Fail>,
    /// 되돌릴 일이 있는지, 이미 되돌렸는지, 어느 작업을 되돌린 것인지
    #[serde(default)] pub can: bool, #[serde(default)] pub undone: bool, #[serde(default)] pub of: Option<u64>, #[serde(default)] pub base: Option<Base>, /** 예약, 규칙, 작업 묶음의 이름 */ #[serde(default)] pub auto: Option<String>,
}
pub struct Journal { file: Option<fs::File>, pub steps: Vec<Step> }
impl Journal {
    pub fn none() -> Self { Journal { file: None, steps: vec![] } }
    /// 바로 파일에 써서, 프로그램이 갑자기 꺼져도 앞에 적은 것이 남습니다.
    pub fn add(&mut self, s: Step) { if let (Some(f), Ok(mut b)) = (&mut self.file, serde_json::to_vec(&s)) { b.push(b'\n'); let _ = f.write_all(&b); } self.steps.push(s) }
}

pub struct History { dir: PathBuf }
impl History {
    pub fn new(dir: PathBuf) -> Self { History { dir } }
    fn at(&self, id: u64, e: &str) -> PathBuf { self.dir.join(format!("{id}.{e}")) }
    /// 기록할 수 없으면 작업을 시작하지 않습니다.
    pub fn begin(&self, s: &Summary) -> std::io::Result<Journal> { self.save(s)?; let f = fs::File::create(self.at(s.id, "jsonl"))?; f.sync_all()?; Ok(Journal { file: Some(f), steps: vec![] }) }
    pub fn end(&self, s: &Summary, j: Journal) { if let Some(f) = j.file { let _ = f.sync_all(); } let _ = self.save(s); }
    pub fn save(&self, s: &Summary) -> std::io::Result<()> { write_safely(&self.at(s.id, "json"), &serde_json::to_vec(s)?) }
    fn ids(&self) -> Vec<u64> { let mut v: Vec<u64> = fs::read_dir(&self.dir).map(|r| r.flatten().filter_map(|d| d.file_name().to_str()?.strip_suffix(".json")?.parse().ok()).collect()).unwrap_or_default(); v.sort_unstable_by(|a, b| b.cmp(a)); v }
    pub fn get(&self, id: u64) -> Option<Summary> { serde_json::from_slice(&fs::read(self.at(id, "json")).ok()?).ok() }
    /// 최근 것부터
    pub fn list(&self) -> Vec<Summary> { self.ids().into_iter().filter_map(|i| self.get(i)).collect() }
    pub fn steps(&self, id: u64) -> Vec<Step> { fs::read_to_string(self.at(id, "jsonl")).map(|t| t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()).unwrap_or_default() }
    pub fn clear(&self) { for i in self.ids() { self.drop(i) } }
    fn drop(&self, id: u64) { let _ = fs::remove_file(self.at(id, "json")); let _ = fs::remove_file(self.at(id, "jsonl")); }

    /// 시작할 때 한 번: 중간에 꺼진 작업을 찾아 임시 파일을 치우고 "중단됨"으로 남깁니다. 고친 작업의 수를 돌려줍니다.
    pub fn recover(&self) -> usize {
        let mut n = 0;
        for (i, id) in self.ids().into_iter().enumerate() {
            if i >= KEEP { self.drop(id); continue }
            let Some(mut s) = self.get(id).filter(|s| s.state == "run") else { continue };
            let raw = self.steps(id); let mut add = vec![];
            let named = matches!(raw.last(), Some(Step::Temp { tmp, .. }) if !tmp.exists());
            for x in &raw { if let Step::Temp { tmp, .. } = x { if ours(tmp) { let _ = fs::remove_file(tmp); } } }
            // 이름까지 붙였지만 적기 전에 꺼진 파일. 원본이 이미 없으면 옮긴 것으로, 남아 있으면 새로 만든 것으로 적습니다.
            if let Some(Step::Temp { from, to, .. }) = raw.last() { if named && to.is_file() { add.push(if fs::symlink_metadata(from).is_ok() { Step::Made { path: to.clone() } } else { Step::Moved { from: from.clone(), to: to.clone() } }) } }
            // 이름을 바꾸겠다고 적었지만 아직 하지 않은 것
            if let Some(Step::Moved { from, to }) = raw.last() { if fs::symlink_metadata(from).is_ok() && fs::symlink_metadata(to).is_err() { add.push(Step::Void) } }
            if let Ok(mut f) = fs::OpenOptions::new().append(true).open(self.at(id, "jsonl")) { let _ = f.write_all(b"\n"); for a in &add { if let Ok(b) = serde_json::to_vec(a) { let _ = f.write_all(&b); let _ = f.write_all(b"\n"); } } }
            s.can = undoable(s.kind, &[raw, add].concat()); s.state = "cut".into(); let _ = self.save(&s); n += 1;
        }
        n
    }
    pub fn fresh(&self) -> u64 { let t = bin::now() as u64; self.ids().first().map_or(t, |l| t.max(l + 1)) }
}
fn ours(p: &Path) -> bool { p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(".myfiles-") && n.ends_with(".part")) }
pub fn undoable(k: Kind, steps: &[Step]) -> bool { !matches!(k, Kind::Purge | Kind::Binpurge) && !settle(steps).is_empty() }
