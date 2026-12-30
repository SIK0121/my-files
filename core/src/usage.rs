//! 사용량 기록: 드라이브마다 하루에 한 줄. 이 PC에만 저장합니다.
use crate::{auto::today, entry::Drive, ops, settings};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, fs, path::{Path, PathBuf}};

/// 유형마다 파일 수와 크기
pub type Kinds = BTreeMap<String, (u64, u64)>;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Row { pub at: String, pub total: u64, pub free: u64, /** 스캔한 날에만 있습니다 */ #[serde(default, skip_serializing_if = "Option::is_none")] pub kinds: Option<Kinds> }
#[derive(Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct Usage(pub HashMap<String, Vec<Row>>);
impl Usage {
    pub fn load(f: &Path) -> Usage { settings::read(f) }
    pub fn save(&self, f: &Path) -> std::io::Result<()> { crate::index::write_safely(f, &serde_json::to_vec(self)?) }
    /// 오늘 기록이 모두 있는지
    pub fn done(&self, l: &[Drive], now: i64) -> bool { let d = today(now); l.iter().filter(|x| x.total > 0).all(|x| self.0.get(&x.id).and_then(|r| r.last()).is_some_and(|r| r.at >= d)) }
    /// 오늘 줄을 새로 쓰거나 고칩니다. 유형별 값은 방금 스캔한 드라이브에만 있습니다.
    pub fn note(&mut self, l: &[Drive], kinds: &mut HashMap<String, Kinds>, now: i64) {
        let at = today(now);
        for x in l.iter().filter(|x| x.total > 0) {
            let r = self.0.entry(x.id.clone()).or_default(); let was = if r.last().is_some_and(|r| r.at == at) { r.pop().and_then(|r| r.kinds) } else { None };
            // PC의 날짜를 과거로 바꾼 동안에는 적지 않아 순서를 지킵니다.
            if r.last().is_none_or(|r| r.at < at) { r.push(Row { at: at.clone(), total: x.total, free: x.free, kinds: kinds.remove(&x.id).or(was) }) }
        }
    }
}

/// 화면에 보이는 표를 CSV 파일로 저장합니다. 엑셀이 한글을 알아보도록 맨 앞에 표시(BOM)를 넣습니다.
pub fn csv(dir: &Path, name: &str, rows: &[Vec<String>]) -> Result<PathBuf, String> {
    let cell = |s: &String| if s.contains(['"', ',', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
    let text = rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n").collect::<String>();
    if !dir.is_dir() { return Err("missing".into()) } let to = dir.join(ops::free(dir, &format!("{name}.csv"), false)); fs::write(&to, format!("\u{feff}{text}")).map_err(|e| ops::why(&e))?; Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: i64 = 86_400_000;
    #[test]
    fn a_row_a_day() {
        let d = |id: &str, free| Drive { id: id.into(), path: "C:\\".into(), label: "".into(), letter: "C:".into(), kind: "fixed", fs: "NTFS".into(), total: if id == "cd" { 0 } else { 100 }, free, system: false }; let t = 1_800_000_000_000; let mut u = Usage::default();
        assert!(!u.done(&[d("a", 50)], t)); u.note(&[d("a", 50), d("cd", 0)], &mut HashMap::from([("a".into(), Kinds::from([("image".into(), (3, 30))]))]), t); assert!(u.done(&[d("a", 50), d("cd", 0)], t) && !u.done(&[d("b", 1)], t) && !u.0.contains_key("cd"));
        u.note(&[d("a", 40)], &mut HashMap::new(), t + 1000); assert_eq!((u.0["a"].len(), u.0["a"][0].free, u.0["a"][0].kinds.as_ref().unwrap()["image"]), (1, 40, (3, 30))); assert!(!u.done(&[d("a", 40)], t + DAY));
        u.note(&[d("a", 30)], &mut HashMap::new(), t + DAY); u.note(&[d("a", 99)], &mut HashMap::new(), t - DAY); assert_eq!(u.0["a"].iter().map(|r| (r.free, r.kinds.is_some())).collect::<Vec<_>>(), [(40, true), (30, false)]);
        let at = tempfile::tempdir().unwrap(); let f = at.path().join("usage.json"); u.save(&f).unwrap(); assert_eq!(Usage::load(&f).0, u.0);
    }
    #[test]
    fn csv_file() {
        let at = tempfile::tempdir().unwrap(); let r = vec![vec!["날짜".to_string(), "크기, \"GB\"".into()], vec!["2026-12-29".into(), "3.5".into()]]; let f = csv(at.path(), "사용량", &r).unwrap(); assert_eq!(fs::read_to_string(&f).unwrap(), "\u{feff}날짜,\"크기, \"\"GB\"\"\"\r\n2026-12-29,3.5\r\n");
        assert_ne!(csv(at.path(), "사용량", &r).unwrap(), f); assert_eq!(csv(&at.path().join("없음"), "a", &r).unwrap_err(), "missing");
    }
}
