//! 설정과 태그 백업: Filebrook에서 만든 것만 파일 하나에 담습니다. 사용자의 파일은 들어가지 않습니다.
use crate::{auto::{Auto, Bundle, Link, Plan, Snap, Tidy}, index::write_safely, links::Ident, marks::{Group, Marks}, ops::low};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

pub const EXT: &str = "mfbackup";
/// 이 컴퓨터에만 맞는 설정은 담지도 가져오지도 않습니다.
const LOCAL: [&str; 9] = ["drives", "last", "lastTo", "scanned", "tray_text", "multi", "autobk", "cmp", "bkto"];
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Pack {
    pub app: String, pub v: u32, pub at: i64, pub pc: String, /** 만든 컴퓨터의 개인 폴더 위치. 다른 컴퓨터에서 경로를 바꿔 읽습니다 */ pub known: Vec<(String, PathBuf)>,
    pub set: Option<Value>, pub names: Option<Vec<String>>, pub tags: Vec<(PathBuf, Vec<String>)>, pub favs: Option<Vec<PathBuf>>, pub groups: Vec<Group>, pub prot: Option<Vec<PathBuf>>, pub snaps: Option<Vec<Snap>>, pub rules: Option<Vec<Tidy>>, pub plans: Vec<Plan>, pub bundles: Option<Vec<Bundle>>,
    /// 표시한 파일의 크기와 날짜. 위치가 달라졌을 때 다시 찾습니다.
    pub ids: Vec<Ident>,
}
#[derive(Clone, Default)]
pub struct Own { pub set: Value, pub marks: Marks, pub prot: Vec<PathBuf>, pub auto: Auto }

/// parts: set, tag, fav, prot, snap, auto, bundle
pub fn pack(o: &Own, ids: &[Ident], parts: &[String], known: Vec<(String, PathBuf)>, pc: String, at: i64) -> Pack {
    let has = |k: &str| parts.iter().any(|p| p == k); let mut set = o.set.clone(); if let Some(m) = set.as_object_mut() { m.retain(|k, _| !LOCAL.contains(&&**k)) }
    let mut p = Pack { app: "My Files".into(), v: 1, at, pc, known, set: has("set").then_some(set), names: has("tag").then(|| o.marks.names.clone()), tags: if has("tag") { o.marks.tags.clone() } else { vec![] }, favs: has("fav").then(|| o.marks.favs.clone()), groups: if has("fav") { o.marks.groups.clone() } else { vec![] }, prot: has("prot").then(|| o.prot.clone()), snaps: has("snap").then(|| o.auto.snaps.clone()),
        rules: has("auto").then(|| o.auto.rules.clone()), plans: if has("auto") { o.auto.plans.clone() } else { vec![] }, bundles: has("bundle").then(|| o.auto.bundles.clone()), ids: vec![] };
    let l: std::collections::HashSet<PathBuf> = p.paths().iter().map(|p| low(p)).collect(); p.ids = ids.iter().filter(|i| l.contains(&low(&i.path))).map(|i| Ident { id: (0, 0), ..i.clone() }).collect(); p
}
/// 이름이 겹치면 번호를 붙입니다. 있던 백업을 덮어쓰지 않습니다.
pub fn write(p: &Pack, dir: &Path, name: &str) -> Result<PathBuf, String> {
    if !dir.is_dir() { return Err("missing".into()) } let to = (1..1000).map(|i| dir.join(if i == 1 { format!("{name}.{EXT}") } else { format!("{name} ({i}).{EXT}") })).find(|p| fs::symlink_metadata(p).is_err()).ok_or("exists")?;
    write_safely(&to, &serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?).map_err(|e| crate::ops::why(&e))?; Ok(to)
}
pub fn read(f: &Path) -> Result<Pack, String> {
    let m = fs::metadata(f).map_err(|e| crate::ops::why(&e))?; if m.len() > 64 << 20 { return Err("nobackup".into()) } let p: Pack = serde_json::from_slice(&fs::read(f).map_err(|e| crate::ops::why(&e))?).map_err(|_| "nobackup")?;
    if p.app != "My Files" { return Err("nobackup".into()) } if p.v > 1 { return Err("newer".into()) } Ok(p)
}
impl Pack {
    fn paths(&self) -> Vec<&PathBuf> { self.tags.iter().map(|t| &t.0).chain(self.favs.iter().flatten()).chain(self.prot.iter().flatten()).chain(self.snaps.iter().flatten().flat_map(|s| &s.items).map(|i| &i.path)).collect() }
    /// 화면에 보일 개수. 담지 않은 것은 나오지 않습니다.
    pub fn counts(&self) -> Value {
        let mut m = serde_json::Map::new(); let mut put = |k: &str, n: Option<usize>| if let Some(n) = n { m.insert(k.into(), json!(n)); };
        put("set", self.set.as_ref().map(|_| 0)); put("tag", self.names.as_ref().map(Vec::len)); put("fav", self.favs.as_ref().map(Vec::len)); put("prot", self.prot.as_ref().map(Vec::len)); put("snap", self.snaps.as_ref().map(Vec::len)); put("auto", self.rules.as_ref().map(|r| r.len() + self.plans.len())); put("bundle", self.bundles.as_ref().map(Vec::len)); Value::Object(m)
    }
    /// 개인 폴더의 위치가 다르면(사용자 이름이 다른 컴퓨터) 이 컴퓨터의 위치로 바꿉니다.
    fn settle(&mut self, now: &[(String, PathBuf)]) {
        let mut pairs: Vec<(PathBuf, PathBuf)> = self.known.iter().filter_map(|(k, a)| now.iter().find(|n| n.0 == *k).map(|n| (a.clone(), n.1.clone()))).filter(|(a, b)| low(a) != low(b) && !a.as_os_str().is_empty()).collect(); pairs.sort_by_key(|p| std::cmp::Reverse(p.0.components().count()));
        let go = |p: &mut PathBuf| { let k = low(p); if let Some((a, b)) = pairs.iter().find(|(a, _)| k.starts_with(low(a))) { let rest: PathBuf = p.components().skip(a.components().count()).collect(); *p = if rest.as_os_str().is_empty() { b.clone() } else { b.join(rest) } } };
        self.tags.iter_mut().for_each(|t| go(&mut t.0)); self.favs.iter_mut().flatten().for_each(go); self.groups.iter_mut().flat_map(|g| &mut g.items).for_each(go); self.prot.iter_mut().flatten().for_each(go); self.ids.iter_mut().for_each(|i| go(&mut i.path)); self.snaps.iter_mut().flatten().flat_map(|s| &mut s.items).for_each(|i| go(&mut i.path));
        self.rules.iter_mut().flatten().for_each(|r| { go(&mut r.from); go(&mut r.to) }); self.plans.iter_mut().for_each(|p| { go(&mut p.from); go(&mut p.to) });
        self.bundles.iter_mut().flatten().flat_map(|b| &mut b.steps).filter(|s| matches!(&*s.k, "move" | "copy")).for_each(|s| { let mut p = PathBuf::from(&s.v); go(&mut p); s.v = p.to_string_lossy().into() })
    }
    /// over면 담긴 종류를 통째로 바꾸고, 아니면 없는 것만 더합니다. 예약은 지금부터 다시 시각을 셉니다.
    pub fn take(mut self, o: &mut Own, over: bool, known: &[(String, PathBuf)], now: i64) -> Vec<Ident> {
        self.settle(known); let mut top = [o.auto.plans.iter().map(|x| x.id).max(), o.auto.rules.iter().map(|x| x.id).max(), o.auto.bundles.iter().map(|x| x.id).max(), o.auto.snaps.iter().map(|x| x.id).max()].into_iter().flatten().max().unwrap_or(0).max(now.max(0) as u64); let mut id = || { top += 1; top };
        if let Some(Value::Object(m)) = self.set { let s = o.set.as_object_mut(); if let Some(s) = s { if over { s.retain(|k, _| LOCAL.contains(&&**k)) } for (k, v) in m { if !LOCAL.contains(&&*k) && (over || !s.contains_key(&k)) { s.insert(k, v); } } } }
        if let Some(n) = self.names { if over { o.marks.names.clear(); o.marks.tags.clear() } for (p, t) in &self.tags { o.marks.tag(std::slice::from_ref(p), t, &[], None) } for x in n { if !o.marks.names.contains(&x) { o.marks.names.push(x) } } }
        if let Some(l) = self.favs {
            if over { o.marks.favs.clear(); o.marks.groups.clear() } o.marks.fav(&l, true);
            // 이름이 같은 그룹에는 항목만 더합니다. 이미 다른 그룹에 있는 항목은 앞의 그룹에 남습니다.
            let mut all = o.marks.groups.clone(); for g in self.groups { match all.iter_mut().find(|x| x.name.to_lowercase() == g.name.to_lowercase()) { Some(x) => x.items.extend(g.items), None => all.push(g) } } o.marks.group(all)
        }
        if let Some(l) = self.prot { if over { o.prot.clear() } for p in l { if !o.prot.iter().any(|q| low(q) == low(&p)) { o.prot.push(p) } } }
        if let Some(l) = self.snaps { if over { o.auto.snaps.clear() } let items = |s: &Snap| s.items.iter().map(|i: &Link| low(&i.path)).collect::<Vec<_>>(); for mut s in l { if !o.auto.snaps.iter().any(|x| x.name == s.name && items(x) == items(&s)) { s.id = id(); o.auto.snaps.push(s) } } }
        // 예약이 가리키는 작업 묶음의 번호도 새 번호로 바꿉니다.
        let mut map: HashMap<u64, u64> = HashMap::new();
        if let Some(l) = self.bundles { if over { o.auto.bundles.clear() } let steps = |b: &Bundle| b.steps.iter().map(|s| (s.k.clone(), s.v.clone())).collect::<Vec<_>>(); for mut b in l { let was = b.id; b.id = match o.auto.bundles.iter().find(|x| x.name == b.name && steps(x) == steps(&b)) { Some(x) => x.id, None => { let n = id(); o.auto.bundles.push(Bundle { id: n, ..b.clone() }); n } }; map.insert(was, b.id); } }
        if let Some(l) = self.rules {
            if over { o.auto.rules.clear(); o.auto.plans.clear() }
            let bare = |r: &Tidy| json!(Tidy { id: 0, on: true, day: String::new(), last: None, names: Default::default(), ..r.clone() }); for mut r in l { if !o.auto.rules.iter().any(|x| bare(x) == bare(&r)) { r.id = id(); r.last = None; r.day = crate::auto::today(now); o.auto.rules.push(r) } }
            for mut p in self.plans { p.bundle = map.get(&p.bundle).copied().unwrap_or(0); let bare = |p: &Plan| json!(Plan { id: 0, on: true, due: 0, last: None, ..p.clone() }); if !o.auto.plans.iter().any(|x| bare(x) == bare(&p)) { p.id = id(); p.last = None; p.due = 0; if p.on { p.arm(now) } o.auto.plans.push(p) } }
        }
        self.ids
    }
}
