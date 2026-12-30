//! 첫 스캔: 이름, 크기, 날짜만 모아 이 컴퓨터에 저장하는 파일 목록
use crate::{entry::{self, Entry}, view::Item};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Arc, Condvar, Mutex}, thread};
use unicode_normalization::UnicodeNormalization;

const NONE: u32 = u32::MAX;
const VERSION: u32 = 1;
/// 목록에서 지운 폴더 표시. 다음 스캔 때 완전히 사라집니다.
const DEAD: u8 = 128;

#[derive(Serialize, Deserialize, Clone, Copy)]
struct Name(u32, u16);
#[derive(Serialize, Deserialize)]
struct Dir { up: u32, name: Name, flags: u8 }
#[derive(Serialize, Deserialize)]
struct File { dir: u32, name: Name, flags: u8, size: u64, modified: i64, created: i64 }

/// 이름을 한 덩어리로 모아 두어 메모리를 아낍니다.
#[derive(Serialize, Deserialize, Default)]
pub struct Index { version: u32, pub made: i64, names: String, dirs: Vec<Dir>, files: Vec<File> }

#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Total { pub files: u64, pub dirs: u64, pub size: u64 }

/// 저장소 분석의 조건별 탭에서 고른 조건. from과 to는 밀리초이고, 그 시각도 들어갑니다.
#[derive(Deserialize)]
pub struct When { pub path: Option<PathBuf>, pub by: By, pub from: Option<i64>, pub to: Option<i64>, pub kinds: Vec<String>, /** 빈 글자는 확장명이 없는 파일 */ pub ext: Option<String> }
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum By { All, Made, Mod, /** from부터 수정하지 않은 파일 */ Old }

/// 개요에 보여 줄 드라이브 하나의 파일 구성. 묶음은 모두 (파일 수, 크기)입니다.
#[derive(Serialize, Default, Debug)]
pub struct Sum {
    pub id: String, pub files: u64, pub dirs: u64, pub size: u64, /** 드라이브의 일부만 스캔함 */ pub part: bool, pub kinds: crate::usage::Kinds, /** 큰 것부터 10개 */ pub exts: Vec<(String, u64, u64)>, /** 수정한 연도. 첫 칸(0)은 그보다 오래된 파일 */ pub years: Vec<(i32, u64, u64)>,
    /** 최근 30일 동안 추가됨 */ pub fresh: (u64, u64), /** 1년 이상 수정하지 않음 */ pub old: (u64, u64), pub big: Option<Big>, pub tops: Vec<Big>,
}
#[derive(Serialize, Default, Debug)]
pub struct Big { pub path: PathBuf, pub files: u64, pub size: u64 }

impl Index {
    fn name(&self, n: Name) -> &str { &self.names[n.0 as usize..n.0 as usize + n.1 as usize] }
    fn put(&mut self, s: &str) -> Option<Name> { let n = Name(self.names.len().try_into().ok()?, s.len().try_into().ok()?); self.names.push_str(s); Some(n) }
    pub fn count(&self) -> usize { self.files.len() }

    fn path(&self, mut d: u32) -> PathBuf {
        let mut parts = vec![];
        while d != NONE { let x = &self.dirs[d as usize]; parts.push(self.name(x.name)); d = x.up }
        parts.iter().rev().collect()
    }

    /// 이름으로 찾기. 대문자와 소문자를 가리지 않고, Mac에서 온 풀어 쓴 한글 이름도 찾습니다.
    pub fn search(&self, q: &str, hidden: bool) -> Vec<Item> {
        let q: String = q.trim().to_lowercase().nfc().collect();
        if q.is_empty() { return vec![] }
        let hit = |n: &str| if n.is_ascii() { q.is_ascii() && n.len() >= q.len() && n.as_bytes().windows(q.len()).any(|w| w.eq_ignore_ascii_case(q.as_bytes())) } else { n.to_lowercase().nfc().collect::<String>().contains(&q) };
        let hid = self.hid();
        let mut at: HashMap<u32, Arc<Path>> = HashMap::new();
        let mut out = vec![];
        for (i, d) in self.dirs.iter().enumerate() {
            if d.up == NONE || d.flags & DEAD != 0 || (!hidden && hid[i]) || !hit(self.name(d.name)) { continue }
            let p = at.entry(d.up).or_insert_with(|| self.path(d.up).into()).clone();
            out.push(Item::new(p, Entry { name: self.name(d.name).into(), dir: true, size: 0, modified: 0, created: 0, flags: d.flags }));
        }
        for f in &self.files {
            if (!hidden && (hid[f.dir as usize] || entry::is_hidden(f.flags))) || !hit(self.name(f.name)) { continue }
            let p = at.entry(f.dir).or_insert_with(|| self.path(f.dir).into()).clone();
            out.push(self.item(p, f));
        }
        out
    }

    fn item(&self, at: Arc<Path>, f: &File) -> Item { Item::new(at, Entry { name: self.name(f.name).into(), dir: false, size: f.size, modified: f.modified, created: f.created, flags: f.flags }) }
    /// 모든 폴더의 전체 경로. 위 폴더가 항상 먼저 나옵니다.
    fn paths(&self) -> Vec<PathBuf> { let mut l: Vec<PathBuf> = Vec::with_capacity(self.dirs.len()); for d in &self.dirs { let n = self.name(d.name); l.push(if d.up == NONE { n.into() } else { l[d.up as usize].join(n) }) } l }
    /// 숨긴 폴더 안의 항목도 함께 숨깁니다. 위 폴더가 항상 먼저 나오므로 한 번에 계산됩니다.
    fn hid(&self) -> Vec<bool> { let mut h = vec![false; self.dirs.len()]; for (i, d) in self.dirs.iter().enumerate() { h[i] = d.up != NONE && (h[d.up as usize] || entry::is_hidden(d.flags)) } h }
    /// 폴더 하나(하위 폴더까지) 또는 전체의 파일. top이 있으면 가장 큰 것부터 그만큼만
    pub fn under(&self, root: Option<&Path>, hidden: bool, top: Option<usize>) -> Vec<Item> { self.pick(root, hidden, top, |_| true).0 }
    /// 저장소 분석의 조건별 목록과 제외한 숨긴 파일의 수. 개요와 같은 기준으로 세므로, 온라인에만 있는 파일은 뺍니다.
    pub fn when(&self, w: &When, hidden: bool) -> (Vec<Item>, usize) {
        let ok = |d: i64| w.from.is_none_or(|x| d >= x) && w.to.is_none_or(|x| d <= x);
        self.pick(w.path.as_deref(), hidden, None, |f| f.flags & entry::ONLINE == 0
            && match w.by { By::All => true, By::Made => ok(f.created), By::Mod => ok(f.modified), By::Old => f.modified != 0 && w.from.is_some_and(|x| f.modified < x) }
            && (w.kinds.is_empty() || w.kinds.iter().any(|k| k == entry::kind(self.name(f.name)))) && w.ext.as_ref().is_none_or(|e| *e == entry::ext(self.name(f.name))))
    }
    /// 가장 큰 파일 n개와, 숨긴 파일이어서 여기에서 빠진 수
    pub fn biggest(&self, root: Option<&Path>, hidden: bool, n: usize) -> (Vec<Item>, usize) { self.pick(root, hidden, Some(n), |_| true) }
    fn pick(&self, root: Option<&Path>, hidden: bool, top: Option<usize>, ok: impl Fn(&File) -> bool) -> (Vec<Item>, usize) {
        let mut inside = vec![root.is_none(); self.dirs.len()]; let hid = self.hid(); let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
        // 스캔한 자리가 root보다 아래면 모두 넣고(드라이브의 일부만 스캔한 경우), 그 밖에는 폴더의 이름이 맞을 때만 전체 경로를 만들어 비교합니다.
        if let Some(r) = root { let (want, last) = (low(r), r.file_name().map(|n| n.to_string_lossy().to_lowercase())); for (i, d) in self.dirs.iter().enumerate() { inside[i] = if d.up == NONE { low(&self.path(i as u32)).starts_with(&want) } else { inside[d.up as usize] || (last.as_deref() == Some(&*self.name(d.name).to_lowercase()) && low(&self.path(i as u32)) == want) } } }
        let secret = |f: &File| hid[f.dir as usize] || entry::is_hidden(f.flags); let mut l: Vec<&File> = self.files.iter().filter(|f| inside[f.dir as usize] && self.dirs[f.dir as usize].flags & DEAD == 0 && ok(f)).collect();
        if let Some(n) = top { if !hidden { let mut open: Vec<u64> = l.iter().filter(|f| !secret(f)).map(|f| f.size).collect(); if open.len() > n { let (_, least, _) = open.select_nth_unstable_by_key(n - 1, |s| std::cmp::Reverse(*s)); let least = *least; l.retain(|f| !secret(f) || f.size > least) } } }
        let all = l.len(); if !hidden { l.retain(|f| !secret(f)) } let out = all - l.len();
        if let Some(n) = top { if l.len() > n { l.select_nth_unstable_by_key(n, |f| std::cmp::Reverse(f.size)); l.truncate(n) } }
        let mut at: HashMap<u32, Arc<Path>> = HashMap::new();
        (l.into_iter().map(|f| { let p = at.entry(f.dir).or_insert_with(|| self.path(f.dir).into()).clone(); self.item(p, f) }).collect(), out)
    }
    /// 크기와 수정한 날짜가 같은 파일(2초까지는 같은 것으로 봅니다)
    pub fn twins(&self, size: u64, modified: i64) -> Vec<PathBuf> { self.files.iter().filter(|f| f.size == size && crate::links::near(f.modified, modified) && self.dirs[f.dir as usize].flags & DEAD == 0).map(|f| self.path(f.dir).join(self.name(f.name))).collect() }
    /// 목록에 파일도 폴더도 없는 폴더. 스캔한 자리와 숨긴 폴더는 뺍니다.
    pub fn hollow(&self) -> Vec<PathBuf> {
        let mut full = vec![false; self.dirs.len()]; let hid = self.hid(); for f in &self.files { full[f.dir as usize] = true } for d in &self.dirs { if d.up != NONE && d.flags & DEAD == 0 { full[d.up as usize] = true } }
        self.dirs.iter().enumerate().filter(|(i, d)| !full[*i] && !hid[*i] && d.up != NONE && d.flags & (DEAD | entry::LINK) == 0).map(|(i, _)| self.path(i as u32)).collect()
    }
    /// 저장소 분석의 첫 화면: 스캔한 자리와, 드라이브 전체를 스캔했으면 그 안의 폴더들
    pub fn tops(&self) -> Vec<PathBuf> { self.firsts().map(|(i, _)| self.path(i as u32)).collect() }
    fn firsts(&self) -> impl Iterator<Item = (usize, &Dir)> {
        let root = |i: u32| self.dirs[i as usize].up == NONE; let whole = |i: u32| self.path(i).parent().is_none();
        self.dirs.iter().enumerate().filter(move |(i, d)| d.flags & DEAD == 0 && if root(*i as u32) { !whole(*i as u32) } else { root(d.up) && whole(d.up) })
    }

    /// 폴더마다 하위 폴더까지 더한 파일 수와 크기
    pub fn totals(&self) -> HashMap<String, Total> {
        let mut t = vec![Total::default(); self.dirs.len()];
        for f in &self.files { let x = &mut t[f.dir as usize]; x.files += 1; x.size += f.size }
        for i in (0..self.dirs.len()).rev() { let (up, x) = (self.dirs[i].up, t[i]); if up != NONE && self.dirs[i].flags & DEAD == 0 { let u = &mut t[up as usize]; u.files += x.files; u.size += x.size; u.dirs += x.dirs + 1 } }
        self.paths().into_iter().map(|p| p.to_string_lossy().into_owned()).zip(t).zip(&self.dirs).filter(|(_, d)| d.flags & DEAD == 0).map(|(x, _)| x).collect()
    }

    /// 개요: 스캔한 드라이브마다 파일 구성을 셉니다. 온라인에만 있는 파일은 이 PC의 공간을 쓰지 않으므로 뺍니다.
    pub fn overview(&self, drives: &[entry::Drive], now: i64) -> Vec<Sum> {
        use chrono::{Datelike, Local, TimeZone};
        const DAY: i64 = 86_400_000; let add = |a: &mut (u64, u64), f: &File| { a.0 += 1; a.1 += f.size }; let low = |p: &Path| p.to_string_lossy().to_lowercase();
        let year = Local.timestamp_millis_opt(now).earliest().map_or(1970, |t| t.year()); let since: Vec<i64> = (year - 6..=year).map(|y| Local.with_ymd_and_hms(y, 1, 1, 0, 0, 0).earliest().map_or(0, |t| t.timestamp_millis())).collect();
        let mut out: Vec<Sum> = drives.iter().map(|d| Sum { id: d.id.clone(), part: true, years: std::iter::once(0).chain(year - 6..=year).map(|y| (y, 0, 0)).collect(), ..Default::default() }).collect();
        // 폴더마다 어느 드라이브에 있는지. 위 폴더가 항상 먼저 나옵니다.
        let (mut on, mut any) = (vec![usize::MAX; self.dirs.len()], vec![false; drives.len()]);
        for (i, d) in self.dirs.iter().enumerate() {
            on[i] = if d.up != NONE { on[d.up as usize] } else { let p = low(&self.path(i as u32)); drives.iter().position(|v| p.starts_with(&v.path.to_lowercase())).unwrap_or(usize::MAX) }; if d.flags & DEAD != 0 { continue }
            let Some(x) = out.get_mut(on[i]) else { continue }; any[on[i]] = true; if d.up == NONE && low(&self.path(i as u32)) == drives[on[i]].path.to_lowercase() { x.part = false } else { x.dirs += 1 }
        }
        let (mut at, mut exts, mut big) = (HashMap::<String, usize>::new(), Vec::<(&'static str, Vec<(u64, u64)>)>::new(), vec![None::<&File>; drives.len()]); let mut t = vec![(0u64, 0u64); self.dirs.len()];
        for f in &self.files {
            let v = on[f.dir as usize]; if v == usize::MAX || f.flags & entry::ONLINE != 0 || self.dirs[f.dir as usize].flags & DEAD != 0 { continue } let (x, n) = (&mut out[v], self.name(f.name)); x.files += 1; x.size += f.size; add(&mut t[f.dir as usize], f);
            let e = entry::ext(n); let i = match at.get(&e) { Some(i) => *i, None => { exts.push((entry::kind(n), vec![(0, 0); drives.len()])); at.insert(e, exts.len() - 1); exts.len() - 1 } }; add(&mut exts[i].1[v], f);
            let y = &mut x.years[since.partition_point(|s| *s <= f.modified)]; y.1 += 1; y.2 += f.size;
            if f.created > now - 30 * DAY { add(&mut x.fresh, f) } if f.modified != 0 && f.modified < now - 365 * DAY { add(&mut x.old, f) } if big[v].is_none_or(|b| f.size > b.size) { big[v] = Some(f) }
        }
        for (e, i) in at { for (v, n) in exts[i].1.iter().enumerate().filter(|x| x.1.0 > 0) { let k = out[v].kinds.entry(exts[i].0.into()).or_default(); k.0 += n.0; k.1 += n.1; out[v].exts.push((e.clone(), n.0, n.1)) } }
        for i in (0..self.dirs.len()).rev() { let d = &self.dirs[i]; if d.up != NONE && d.flags & DEAD == 0 { let x = t[i]; let u = &mut t[d.up as usize]; u.0 += x.0; u.1 += x.1 } }
        for (i, _) in self.firsts() { if let Some(x) = out.get_mut(on[i]).filter(|_| t[i].1 > 0) { x.tops.push(Big { path: self.path(i as u32), files: t[i].0, size: t[i].1 }) } }
        for (x, b) in out.iter_mut().zip(big) { x.exts.sort_by(|a, b| (b.2, &a.0).cmp(&(a.2, &b.0))); x.exts.truncate(10); x.tops.sort_by_key(|f| std::cmp::Reverse(f.size)); x.tops.truncate(5); x.big = b.map(|f| Big { path: self.path(f.dir).join(self.name(f.name)), files: 1, size: f.size }) }
        out.into_iter().zip(any).filter(|x| x.1).map(|x| x.0).collect()
    }

    /// 파일 작업이 끝난 뒤 바뀐 곳만 고칩니다. gone은 없어진 경로, new는 새로 생긴 경로입니다.
    pub fn patch(&mut self, gone: Vec<PathBuf>, new: Vec<PathBuf>) {
        let low = |p: &Path| p.to_string_lossy().to_lowercase();
        let (gone, new) = (outermost(gone), outermost(new));
        let paths = self.paths();
        let mut at: HashMap<String, u32> = paths.iter().enumerate().filter(|(i, _)| self.dirs[*i].flags & DEAD == 0).map(|(i, p)| (low(p), i as u32)).collect();
        // 새로 생긴 자리에 앞의 기록이 있으면 함께 지우고 다시 읽습니다.
        let (mut dead, mut lost) = (vec![false; self.dirs.len()], std::collections::HashSet::new());
        for p in gone.iter().chain(&new) { if let Some(i) = at.get(&low(p)).filter(|i| self.dirs[**i as usize].up != NONE) { dead[*i as usize] = true } else if let (Some(d), Some(n)) = (p.parent().and_then(|d| at.get(&low(d))), p.file_name()) { lost.insert((*d, n.to_string_lossy().to_lowercase())); } }
        for i in 0..self.dirs.len() { let up = self.dirs[i].up; if up != NONE && dead[up as usize] { dead[i] = true } if dead[i] { self.dirs[i].flags |= DEAD; at.remove(&low(&paths[i])); } }
        let names = std::mem::take(&mut self.names);
        self.files.retain(|f| !dead[f.dir as usize] && !(!lost.is_empty() && lost.contains(&(f.dir, names[f.name.0 as usize..f.name.0 as usize + f.name.1 as usize].to_lowercase()))));
        self.names = names;
        // 스캔하지 않는 곳에 생긴 것은 넣지 않습니다.
        for p in new { let Some(&up) = p.parent().and_then(|d| at.get(&low(d))) else { continue }; if let Some(e) = entry::one(&p) { self.learn(up, &p, e) } }
    }
    fn learn(&mut self, up: u32, p: &Path, e: Entry) {
        if e.dir && skip(&e, false) { return }
        let Some(n) = self.put(&e.name) else { return };
        if !e.dir { self.files.push(File { dir: up, name: n, flags: e.flags, size: e.size, modified: e.modified, created: e.created }); return }
        self.dirs.push(Dir { up, name: n, flags: e.flags }); let i = self.dirs.len() as u32 - 1;
        for x in entry::list(p, true).unwrap_or_default() { let q = p.join(&x.name); self.learn(i, &q, x) }
    }

    pub fn save(&self, to: &Path) -> io::Result<()> { write_safely(to, &postcard::to_stdvec(self).map_err(io::Error::other)?) }
    pub fn load(from: &Path) -> Option<Index> {
        let x: Index = postcard::from_bytes(&fs::read(from).ok()?).ok()?;
        // 망가진 파일이면 버리고 다시 스캔합니다.
        let ok = |n: &Name| self::ok(&x.names, n);
        (x.version == VERSION && x.dirs.iter().enumerate().all(|(i, d)| ok(&d.name) && (d.up == NONE || (d.up as usize) < i)) && x.files.iter().all(|f| ok(&f.name) && (f.dir as usize) < x.dirs.len())).then_some(x)
    }
}
fn ok(names: &str, n: &Name) -> bool { names.get(n.0 as usize..n.0 as usize + n.1 as usize).is_some() }

/// 쓰다가 꺼져도 앞의 파일이 남도록 옆에 쓴 다음 바꿉니다.
pub fn write_safely(to: &Path, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    if let Some(d) = to.parent() { fs::create_dir_all(d)? }
    let tmp = to.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?; f.write_all(data)?; f.sync_all()?; drop(f);
    fs::rename(tmp, to)
}

/// 겹치는 폴더는 위쪽 하나만 남깁니다. 문서 폴더를 D:로 옮긴 경우처럼 두 번 세지 않으려는 것입니다.
pub fn outermost(mut roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    roots.sort_by_key(|p| p.components().count());
    let mut out: Vec<PathBuf> = vec![];
    for r in roots { if !out.iter().any(|o| low(&r).starts_with(low(o))) { out.push(r) } }
    out
}

/// 스캔 진행 상태. 화면은 이 값을 읽기만 합니다.
#[derive(Default)]
pub struct Progress { pub files: AtomicU64, pub dirs: AtomicU64, pub bytes: AtomicU64, pub denied: AtomicU64, pub stop: AtomicBool, pause: Mutex<bool>, wake: Condvar, now: Mutex<String> }
impl Progress {
    pub fn pause(&self, on: bool) { *self.pause.lock().unwrap() = on; self.wake.notify_all() }
    pub fn paused(&self) -> bool { *self.pause.lock().unwrap() }
    pub fn cancel(&self) { self.stop.store(true, Relaxed); self.pause(false) }
    pub fn now(&self) -> String { self.now.lock().unwrap().clone() }
    fn wait(&self) { let mut p = self.pause.lock().unwrap(); while *p && !self.stop.load(Relaxed) { p = self.wake.wait(p).unwrap() } }
}

struct Work { list: Vec<(u32, PathBuf)>, busy: usize }

/// 멈추면 None을 돌려주고 앞서 저장한 목록을 그대로 둡니다.
pub fn scan(roots: Vec<PathBuf>, p: &Progress) -> Option<Index> {
    let mut ix = Index { version: VERSION, ..Default::default() };
    let mut list = vec![];
    for r in outermost(roots) { let n = ix.put(&r.to_string_lossy())?; ix.dirs.push(Dir { up: NONE, name: n, flags: 0 }); list.push((ix.dirs.len() as u32 - 1, r)) }
    let (ix, work, more) = (Mutex::new(ix), Mutex::new(Work { list, busy: 0 }), Condvar::new());
    let n = thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(2, 4);
    thread::scope(|s| for _ in 0..n { s.spawn(|| loop {
        p.wait();
        let (id, path) = {
            let mut w = work.lock().unwrap();
            loop {
                if p.stop.load(Relaxed) { more.notify_all(); return }
                if let Some(x) = w.list.pop() { w.busy += 1; break x }
                if w.busy == 0 { more.notify_all(); return }
                w = more.wait(w).unwrap();
            }
        };
        if let Ok(mut now) = p.now.try_lock() { *now = path.to_string_lossy().into_owned() }
        let all = entry::list(&path, true);
        let mut subs = vec![];
        match all {
            Err(_) => { p.denied.fetch_add(1, Relaxed); }
            Ok(all) => {
                let (mut files, mut bytes) = (0, 0);
                let mut x = ix.lock().unwrap();
                for e in all {
                    if e.dir && skip(&e, x.dirs[id as usize].up == NONE) { continue }
                    let Some(n) = x.put(&e.name) else { continue };
                    if e.dir { x.dirs.push(Dir { up: id, name: n, flags: e.flags }); subs.push((x.dirs.len() as u32 - 1, path.join(&e.name))) }
                    else { files += 1; bytes += e.size; x.files.push(File { dir: id, name: n, flags: e.flags, size: e.size, modified: e.modified, created: e.created }) }
                }
                drop(x);
                p.files.fetch_add(files, Relaxed); p.bytes.fetch_add(bytes, Relaxed); p.dirs.fetch_add(1, Relaxed);
            }
        }
        let mut w = work.lock().unwrap(); w.list.append(&mut subs); w.busy -= 1; drop(w); more.notify_all();
    }); });
    if p.stop.load(Relaxed) { return None }
    let mut ix = ix.into_inner().unwrap();
    ix.made = chrono::Utc::now().timestamp_millis();
    ix.names.shrink_to_fit(); ix.files.shrink_to_fit(); ix.dirs.shrink_to_fit();
    Some(ix)
}
fn skip(e: &Entry, top: bool) -> bool { e.flags & entry::LINK != 0 || (top && ["$recycle.bin", "system volume information", "$winreagent", "recovery"].contains(&e.name.to_lowercase().as_str())) }
