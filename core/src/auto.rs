//! 예약, 자동 정리 규칙, 작업 묶음, 스냅샷의 저장과 계산. 파일을 바꾸는 일은 Ask로 만들어 ops에 맡깁니다.
use crate::{compare, convert::Conv, dupes::{app_dir, Find}, entry::{self, Entry}, history::Summary, info, marks::Marks, naming, ops::{low, Ask, Clash, Guard, Item, Kind, Step}, settings};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, fs, io, path::{Path, PathBuf}, time::{Duration as Span, Instant}};

/// rep: once, day, week, month. wd는 일요일이 0, md는 1~31 또는 last. skip이면 놓친 예약은 건너뜁니다.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct When { pub rep: String, pub date: String, pub wd: Vec<u32>, pub md: String, pub time: String, pub skip: bool }
/// 마지막으로 실행한 결과
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Last { pub at: i64, pub n: usize, pub bad: usize, pub why: String }
/// act: trash, move, copy, sync, convert, macro
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Plan { pub id: u64, pub on: bool, pub name: String, pub act: String, pub from: PathBuf, pub sub: bool, pub kind: String, pub days: u32, pub to: PathBuf, /** 양쪽 맞추기 */ pub both: bool, pub fmt: String, pub bundle: u64, pub when: When, /** 다음 실행 시각. 없으면 0 */ pub due: i64, pub last: Option<Last> }
/// k: kind, ext, name, big, age, shot
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Cond { pub k: String, pub v: String }
/// act: move, copy, tag, trash. into: 비면 바로 넣고, ym, y, kind면 폴더를 나눕니다.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Tidy { pub id: u64, pub on: bool, pub name: String, pub from: PathBuf, pub sub: bool, pub all: bool, /** 들어오면 바로. 아니면 하루에 한 번 */ pub now: bool, pub cond: Vec<Cond>, pub act: String, pub to: PathBuf, pub into: String, pub tag: String, /** 유형별 폴더의 이름 */ pub names: HashMap<String, String>, /** 마지막으로 돌린 날 */ pub day: String, pub last: Option<Last> }
/// k: prefix, date, resize, convert, tag, move, copy, zip
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Bundle { pub id: u64, pub name: String, pub steps: Vec<Cond> }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Link { pub path: PathBuf, pub dir: bool, pub app: String }
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Snap { pub id: u64, pub name: String, pub at: i64, pub items: Vec<Link> }
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Auto { pub plans: Vec<Plan>, pub rules: Vec<Tidy>, pub bundles: Vec<Bundle>, pub snaps: Vec<Snap>, /** 마지막으로 켜져 있던 때 */ pub seen: i64 }

/* ---------- 시각 ---------- */
fn ms(t: NaiveDateTime) -> i64 { let l = Local.from_local_datetime(&t); l.earliest().or_else(|| Local.from_local_datetime(&(t + Duration::hours(1))).earliest()).map_or(0, |t| t.timestamp_millis()) }
fn local(t: i64) -> NaiveDateTime { Local.timestamp_millis_opt(t).earliest().map(|t| t.naive_local()).unwrap_or_default() }
pub fn today(now: i64) -> String { local(now).format("%Y-%m-%d").to_string() }
impl When {
    /// 이 시각보다 뒤의 첫 실행 시각
    pub fn next(&self, now: NaiveDateTime) -> Option<NaiveDateTime> {
        let t = NaiveTime::parse_from_str(&self.time, "%H:%M").ok()?; if self.rep == "once" { return Some(NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").ok()?.and_time(t)).filter(|d| *d > now) }
        (0..800).map(|i| now.date() + Duration::days(i)).find(|d| d.and_time(t) > now && match &*self.rep {
            "day" => true, "week" => self.wd.contains(&d.weekday().num_days_from_sunday()),
            "month" => if self.md == "last" { (*d + Duration::days(1)).month() != d.month() } else { self.md.parse() == Ok(d.day()) }, _ => false }).map(|d| d.and_time(t))
    }
}
#[derive(Debug, PartialEq, Clone)]
pub enum Work { Plan(u64), /** 규칙 번호, 새로 들어온 파일(없으면 폴더 전체) */ Rules(Vec<u64>, Option<Vec<PathBuf>>) }

impl Auto {
    pub fn load(f: &Path) -> Auto { settings::read(f) }
    pub fn save(&self, f: &Path) -> io::Result<()> { settings::save(f, self) }
    /// 때가 된 일을 꺼내고 다음 시각을 정합니다. 바뀐 것이 있으면 true
    pub fn tick(&mut self, now: i64) -> (Vec<Work>, bool) {
        let (mut w, mut hit) = (vec![], false);
        for p in self.plans.iter_mut().filter(|p| p.on) {
            if p.due > now { continue } hit = true;
            if p.due > 0 && !(p.when.skip && now - p.due > 300_000) { w.push(Work::Plan(p.id)) } p.arm(now);
        }
        let d = today(now); let mut ids = vec![]; for r in self.rules.iter_mut().filter(|r| r.on && !r.now && r.day != d) { r.day = d.clone(); ids.push(r.id); hit = true } if !ids.is_empty() { w.push(Work::Rules(ids, None)) }
        (w, hit)
    }
    /// 다음에 깨어날 때까지의 시간
    pub fn rest(&self, now: i64) -> Span { let d = self.plans.iter().filter(|p| p.on && p.due > 0).map(|p| p.due - now).min().unwrap_or(i64::MAX); Span::from_millis(d.clamp(200, 30_000) as u64) }
    /// Filebrook에서 옮기거나 이름을 바꾼 폴더를 따라갑니다.
    pub fn follow(&mut self, steps: &[Step]) -> bool {
        let mut l: Vec<&mut PathBuf> = self.plans.iter_mut().flat_map(|p| [&mut p.from, &mut p.to]).chain(self.rules.iter_mut().flat_map(|r| [&mut r.from, &mut r.to])).chain(self.snaps.iter_mut().flat_map(|s| s.items.iter_mut().map(|i| &mut i.path))).collect();
        let was: Vec<PathBuf> = l.iter().map(|p| p.to_path_buf()).collect(); let to = after(&was, steps); let mut hit = false; for (p, t) in l.iter_mut().zip(to) { if **p != t && !p.as_os_str().is_empty() { **p = t; hit = true } }
        let v: Vec<PathBuf> = self.bundles.iter().flat_map(|b| &b.steps).filter(|s| s.goes()).map(|s| (&s.v).into()).collect(); let to = after(&v, steps); for (s, t) in self.bundles.iter_mut().flat_map(|b| &mut b.steps).filter(|s| s.goes()).zip(to) { if Path::new(&s.v) != t { s.v = t.to_string_lossy().into(); hit = true } } hit
    }
}
impl Cond { fn goes(&self) -> bool { matches!(&*self.k, "move" | "copy") } }
impl Plan { pub fn arm(&mut self, now: i64) { self.due = self.when.next(local(now)).map_or(0, ms); if self.due == 0 { self.on = false } } }
/// 옮긴 뒤의 위치. 순서와 수는 그대로입니다.
fn after(l: &[PathBuf], steps: &[Step]) -> Vec<PathBuf> { let mut m = Marks { favs: l.to_vec(), ..Default::default() }; m.follow(&steps.iter().filter(|s| !matches!(s, Step::Purged { .. })).cloned().collect::<Vec<_>>()); m.favs }

/* ---------- 맞는 파일 찾기 ---------- */
#[derive(Clone, Debug)]
pub struct Hit { pub path: PathBuf, /** 살펴본 폴더에서 이 파일이 든 폴더까지 */ pub rel: PathBuf, pub e: Entry }
#[derive(Default)]
pub struct Found { pub hits: Vec<Hit>, /** 시간이 다 돼서 덜 살펴봄 */ pub cut: bool }
/// 내려받는 중인 파일
fn partial(n: &str) -> bool { matches!(&*entry::ext(n), "crdownload" | "part" | "partial" | "tmp" | "download" | "opdownload" | "aria2" | "!ut") || n.starts_with("~$") || n.starts_with(".myfiles-") }
fn usable(e: &Entry) -> bool { !e.dir && e.flags & (entry::ONLINE | entry::LINK | entry::HIDDEN | entry::SYSTEM) == 0 && !partial(&e.name) }
fn inner(a: &Path, b: &Path) -> bool { let (a, b) = (low(a), low(b)); a != b && a.starts_with(b) }
struct Walk<'a> { sub: bool, skip: Option<&'a Path>, sweep: bool, until: Option<Instant>, out: Found }
impl Walk<'_> {
    fn go(&mut self, d: &Path, rel: &Path) {
        if self.until.is_some_and(|t| Instant::now() > t) { self.out.cut = true; return } if self.skip.is_some_and(|s| low(s) == low(d)) || (self.sweep && app_dir(d)) { return }
        for e in entry::list(d, false).unwrap_or_default() {
            let p = d.join(&e.name); if e.dir { if self.sub && e.flags & entry::LINK == 0 { let r = rel.join(&e.name); self.go(&p, &r) } } else if usable(&e) { self.out.hits.push(Hit { path: p, rel: rel.into(), e }) }
        }
    }
}
fn look(from: &Path, sub: bool, to: Option<&Path>, sweep: bool, until: Option<Instant>) -> Result<Found, String> {
    if from.as_os_str().is_empty() || !from.is_dir() { return Err("missing".into()) } if fs::read_dir(from).is_err() { return Err("denied".into()) }
    let mut w = Walk { sub, skip: to.filter(|t| inner(t, from)), sweep, until, out: Found::default() }; w.go(from, Path::new("")); w.out.hits.sort_by(|a, b| a.path.cmp(&b.path)); Ok(w.out)
}
fn old(e: &Entry, now: i64) -> i64 { (now - e.modified).div_euclid(86_400_000) }
fn family(fmt: &str) -> &'static str { match fmt { "mp3" | "m4a" | "wav" | "flac" | "ogg" | "opus" | "aac" | "wma" => "music", "mp4" | "mkv" | "webm" | "mov" | "avi" => "video", _ => "image" } }
fn twin(p: &Path, e: &Entry) -> bool { entry::one(p).is_some_and(|x| !x.dir && x.size == e.size && (x.modified - e.modified).abs() <= 2000) }

pub fn plan_hits(p: &Plan, g: &Guard, now: i64, until: Option<Instant>) -> Result<Found, String> {
    let sweep = matches!(&*p.act, "trash" | "move" | "macro"); let to = matches!(&*p.act, "move" | "copy").then_some(&*p.to); let mut f = look(&p.from, p.sub, to, sweep, until)?;
    f.hits.retain(|h| (p.kind.is_empty() || entry::kind(&h.e.name) == p.kind) && (p.days == 0 || old(&h.e, now) >= p.days as i64) && !(sweep && g.blocks(&h.path)) && match &*p.act {
        "move" => h.path.parent().is_none_or(|d| low(d) != low(&p.to)), "copy" => !twin(&p.to.join(&h.rel).join(&h.e.name), &h.e),
        "convert" => entry::kind(&h.e.name) == family(&p.fmt) && entry::ext(&h.e.name) != p.fmt && fs::symlink_metadata(h.path.with_extension(&p.fmt)).is_err(), _ => true });
    Ok(f)
}
impl Tidy {
    fn covers(&self, p: &Path) -> bool { let Some(d) = p.parent() else { return false }; low(d) == low(&self.from) || (self.sub && inner(d, &self.from)) }
    fn fits(&self, h: &Path, e: &Entry, now: i64) -> bool {
        use unicode_normalization::UnicodeNormalization; let nfc = |s: &str| s.nfc().collect::<String>().to_lowercase();
        let one = |c: &Cond| { let v = c.v.trim(); match &*c.k {
            "kind" => entry::kind(&e.name) == v, "ext" => { let x = entry::ext(&e.name); !x.is_empty() && v.split([',', ' ']).map(|s| s.trim_start_matches('.').to_lowercase()).any(|s| s == x) }
            "name" => !v.is_empty() && nfc(&e.name).contains(&nfc(v)), "big" => v.parse::<f64>().is_ok_and(|n| e.size as f64 >= n * 1048576.), "age" => v.parse::<i64>().is_ok_and(|n| old(e, now) >= n), "shot" => !info::shot(h).is_empty(), _ => false } };
        // 찍은 날짜는 파일을 열어 봐야 하므로 마지막에 봅니다.
        let mut l: Vec<&Cond> = self.cond.iter().collect(); l.sort_by_key(|c| c.k == "shot"); !l.is_empty() && if self.all { l.into_iter().all(one) } else { l.into_iter().any(one) }
    }
    /// 이 파일이 갈 폴더
    pub fn dest(&self, p: &Path, e: &Entry) -> PathBuf {
        let day = || { let s = info::shot(p); if s.is_empty() { entry::when(if e.created != 0 { e.created.min(e.modified) } else { e.modified }) } else { s } };
        let s = match &*self.into { "ym" => day().chars().take(7).collect(), "y" => day().chars().take(4).collect(), "kind" => { let k = entry::kind(&e.name); self.names.get(k).cloned().unwrap_or_else(|| k.into()) } _ => String::new() }; if s.is_empty() { self.to.clone() } else { self.to.join(s) }
    }
    fn done(&self, p: &Path, e: &Entry, tags: &dyn Fn(&Path) -> Vec<String>) -> bool {
        match &*self.act {
            "tag" => tags(p).contains(&self.tag), "move" => p.parent().is_some_and(|d| low(d) == low(&self.dest(p, e))),
            "copy" => { let (d, (a, b)) = (self.dest(p, e), match e.name.rfind('.') { Some(i) if i > 0 => e.name.split_at(i), _ => (&*e.name, "") }); p.parent().is_some_and(|x| low(x) == low(&d)) || (1..).map(|i| d.join(if i == 1 { e.name.clone() } else { format!("{a} ({i}){b}") })).take_while(|q| fs::symlink_metadata(q).is_ok()).any(|q| twin(&q, e)) }
            _ => false,
        }
    }
    fn takes(&self, p: &Path, e: &Entry, now: i64, g: &Guard, tags: &dyn Fn(&Path) -> Vec<String>) -> bool { let sweep = matches!(&*self.act, "move" | "trash"); usable(e) && self.covers(p) && !(inner(&self.to, &self.from) && self.act != "tag" && self.act != "trash" && (inner(p, &self.to))) && !(sweep && (g.blocks(p) || app_dir(p.parent().unwrap_or(p)))) && self.fits(p, e, now) && !self.done(p, e, tags) }
}
pub struct Env<'a> { pub guard: Guard, pub tool: PathBuf, /** 작업을 대기열에 넣고 끝날 때까지 기다립니다 */ pub send: &'a dyn Fn(Ask) -> Result<(Summary, Vec<Step>), String>, pub tag: &'a dyn Fn(&[PathBuf], &str), pub tags: &'a dyn Fn(&Path) -> Vec<String> }

/// 돌릴 규칙마다 맞는 파일. strict면 돌리지 않는 규칙이라도 위에 있고 켜져 있으면 그 규칙의 몫으로 남깁니다.
#[allow(clippy::too_many_arguments)]
pub fn rule_hits(all: &[Tidy], run: &[u64], only: Option<&[PathBuf]>, strict: bool, g: &Guard, tags: &dyn Fn(&Path) -> Vec<String>, now: i64, until: Option<Instant>) -> Vec<(u64, Result<Found, String>)> {
    let mut seen = HashSet::new(); let mut out = vec![];
    for (i, r) in all.iter().enumerate().filter(|(_, r)| run.contains(&r.id)) {
        let f = match only { None => look(&r.from, r.sub, None, false, until), Some(l) => Ok(Found { cut: false, hits: l.iter().filter_map(|p| Some(Hit { rel: PathBuf::new(), e: entry::one(p)?, path: p.clone() })).collect() }) };
        out.push((r.id, f.map(|mut f| { f.hits.retain(|h| { if until.is_some_and(|t| Instant::now() > t + Span::from_secs(2)) { return false } r.takes(&h.path, &h.e, now, g, tags) && !all[..i].iter().any(|u| if strict { u.on && !run.contains(&u.id) && u.takes(&h.path, &h.e, now, g, tags) } else { false }) && seen.insert(low(&h.path)) }); f })));
    }
    out
}

/// 이 규칙이 살펴볼 폴더에서, 이때보다 뒤에 만들어진 파일
pub fn born(r: &Tidy, since: i64) -> Vec<PathBuf> { look(&r.from, r.sub, None, false, None).map(|f| f.hits.into_iter().filter(|h| h.e.created > since).map(|h| h.path).collect()).unwrap_or_default() }

/* ---------- 실행 ---------- */
fn item(p: PathBuf) -> Item { Item { from: p, ..Default::default() } }
fn tally(l: &mut Last, r: Result<(Summary, Vec<Step>), String>) -> bool { match r { Ok((s, _)) => { l.n += s.done; l.bad += s.bad; if let Some(f) = s.fails.first() { l.why = f.why.clone() } if s.state == "cancel" { l.why = "stop".into() } s.state != "cancel" } Err(w) => { l.why = w; false } } }
fn ask(name: &str, kind: Kind, l: Vec<PathBuf>) -> Ask { Ask { auto: Some(name.into()), ..Ask::new(kind, l.into_iter().map(item).collect()) } }

pub fn run_plan(p: &Plan, bundles: &[Bundle], v: &Env, now: i64) -> Last {
    let mut last = Last { at: now, ..Default::default() };
    if p.act == "sync" {
        let (l, r) = (&p.from, &p.to); let f = match compare::compare(l, r, &Find::default()) { Ok(Some(f)) => f, Ok(None) => return last, Err(w) => { last.why = w; return last } };
        let items: Vec<Item> = f.rows.iter().filter(|c| !c.online).filter_map(|c| {
            let right = match c.st { "left" => true, "right" if p.both => false, "diff" => { let (a, b) = (c.l.as_ref()?.at, c.r.as_ref()?.at); if p.both && (a - b).abs() <= 2000 { return None } !p.both || a > b } _ => return None };
            let (a, b) = if right { (l, r) } else { (r, l) }; Some(Item { from: a.join(&c.rel), to: b.join(&c.rel).parent().map(Into::into), root: Some(b.clone()), twin: None }) }).collect();
        if !items.is_empty() { let mut a = ask(&p.name, Kind::Sync, vec![]); a.items = items; a.to = (!p.both).then(|| r.clone()); tally(&mut last, (v.send)(a)); } return last;
    }
    let f = match plan_hits(p, &v.guard, now, None) { Ok(f) => f.hits, Err(w) => { last.why = w; return last } }; if f.is_empty() { return last } let l: Vec<PathBuf> = f.iter().map(|h| h.path.clone()).collect();
    let a = match &*p.act {
        "trash" => ask(&p.name, Kind::Trash, l), "move" => Ask { to: Some(p.to.clone()), ..ask(&p.name, Kind::Move, l) },
        "copy" => { if !p.to.is_dir() { last.why = "missing".into(); return last } let mut a = ask(&p.name, Kind::Sync, vec![]); a.items = f.into_iter().map(|h| Item { to: Some(p.to.join(&h.rel)), root: Some(p.to.clone()), from: h.path, twin: None }).collect(); a.to = Some(p.to.clone()); a }
        "convert" => { let c = Conv { fmt: p.fmt.clone(), tool: v.tool.clone(), ..Default::default() }; if family(&p.fmt) != "image" && !v.tool.is_file() { last.why = "notool".into(); return last } Ask { conv: Some(c), ..ask(&p.name, Kind::Convert, l) } }
        "macro" => return match bundles.iter().find(|b| b.id == p.bundle) { Some(b) => run_bundle(b, l, v, now), None => { last.why = "nobundle".into(); last } }, _ => return last,
    };
    tally(&mut last, (v.send)(a)); last
}

/// 규칙별로 (번호, 결과)
pub fn run_rules(all: &[Tidy], run: &[u64], only: Option<&[PathBuf]>, strict: bool, v: &Env, now: i64) -> Vec<(u64, Last)> {
    rule_hits(all, run, only, strict, &v.guard, v.tags, now, None).into_iter().map(|(id, f)| {
        let r = all.iter().find(|r| r.id == id).unwrap(); let mut last = Last { at: now, ..Default::default() }; let f = match f { Ok(f) => f.hits, Err(w) => { last.why = w; return (id, last) } }; if f.is_empty() { return (id, last) }
        match &*r.act {
            "tag" => { let l: Vec<PathBuf> = f.into_iter().map(|h| h.path).collect(); (v.tag)(&l, &r.tag); last.n = l.len() } "trash" => { tally(&mut last, (v.send)(ask(&r.name, Kind::Trash, f.into_iter().map(|h| h.path).collect()))); }
            k => if !r.to.is_dir() { last.why = "missing".into() } else {
                let mut a = ask(&r.name, if k == "move" { Kind::Move } else { Kind::Copy }, vec![]); a.make = true; a.to = Some(r.to.clone()); a.clash = Clash::Both; a.items = f.into_iter().map(|h| Item { to: Some(r.dest(&h.path, &h.e)), from: h.path, ..Default::default() }).collect(); tally(&mut last, (v.send)(a)); }
        } (id, last)
    }).collect()
}

/// 작업 묶음: 앞 작업에서 이름이나 자리가 바뀐 파일을 따라가며 차례로 합니다. 실패한 파일은 다음 작업에서 뺍니다.
pub fn run_bundle(b: &Bundle, mut l: Vec<PathBuf>, v: &Env, now: i64) -> Last {
    let mut last = Last { at: now, ..Default::default() }; let all = l.len();
    for s in &b.steps {
        if l.is_empty() { break } let pics = |l: &[PathBuf]| l.iter().filter(|p| p.is_file() && entry::kind(&p.file_name().unwrap_or_default().to_string_lossy()) == "image").cloned().collect::<Vec<_>>(); let ext = |p: &Path| entry::ext(&p.to_string_lossy());
        let asks: Vec<Ask> = match &*s.k {
            "tag" => { (v.tag)(&l, &s.v); continue }
            "prefix" | "date" => {
                let r = if s.k == "prefix" { naming::Rule { text_on: true, text: s.v.clone(), sep: String::new(), ..Default::default() } } else { naming::Rule { date_on: true, date: s.v.clone(), ..Default::default() } };
                let l = naming::look(&l, &r, &mut |p, _| info::shot(p)); vec![Ask { items: naming::items(l), ..ask(&b.name, Kind::Rename, vec![]) }] }
            // 크기를 줄일 때는 형식을 그대로 두고, 쓸 수 없는 형식(HEIC 등)은 JPG로 만듭니다.
            "resize" => { let px: u32 = s.v.parse().unwrap_or(1920); let big: Vec<PathBuf> = pics(&l).into_iter().filter(|p| imagesize::size(p).map_or(true, |d| d.width.max(d.height) > px as usize)).collect();
                let mut m: std::collections::BTreeMap<String, Vec<PathBuf>> = Default::default(); for p in big { let e = ext(&p); m.entry(match &*e { "png" | "webp" | "bmp" | "gif" => e, _ => "jpg".into() }).or_default().push(p) }
                m.into_iter().map(|(fmt, l)| Ask { conv: Some(Conv { fmt, px, trash: true, ..Default::default() }), ..ask(&b.name, Kind::Convert, l) }).collect() }
            "convert" => { let l: Vec<PathBuf> = pics(&l).into_iter().filter(|p| { let e = ext(p); e != s.v && !(e == "jpeg" && s.v == "jpg") }).collect(); vec![Ask { conv: Some(Conv { fmt: s.v.clone(), trash: true, ..Default::default() }), ..ask(&b.name, Kind::Convert, l) }] }
            "move" | "copy" => vec![Ask { to: Some(PathBuf::from(&s.v)), ..ask(&b.name, if s.k == "move" { Kind::Move } else { Kind::Copy }, l.clone()) }],
            "zip" => vec![Ask { to: l[0].parent().map(Into::into), name: format!("{}.zip", s.v), ..ask(&b.name, Kind::Zip, l.clone()) }], _ => vec![],
        };
        for a in asks.into_iter().filter(|a| !a.items.is_empty()) {
            let kind = a.kind; let r = (v.send)(a); let go = matches!(&r, Ok((s, _)) if s.state != "cancel");
            if let Ok((s, steps)) = &r {
                if kind != Kind::Copy && kind != Kind::Zip { if kind == Kind::Convert { let mut src = HashMap::new(); for s in steps { match s { Step::Temp { from, to, .. } => { src.insert(to.clone(), from.clone()); } Step::Made { path } => if let Some(f) = src.get(path) { for x in &mut l { if x == f { *x = path.clone() } } }, _ => {} } } } l = after(&l, steps) }
                if kind != Kind::Zip { let bad: HashSet<PathBuf> = s.fails.iter().map(|f| low(&f.path)).collect(); l.retain(|p| !bad.contains(&low(p))) }
            }
            let bad = last.bad; tally(&mut last, r); last.n = 0; if kind == Kind::Zip && last.bad > bad { last.bad = bad + 1 } if !go { return last }
        }
    }
    last.n = l.len(); last.bad = last.bad.max(all - l.len()); last
}
