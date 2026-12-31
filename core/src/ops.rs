//! 파일을 바꾸는 유일한 곳. 화면, 예약, 중복 정리가 모두 여기를 거칩니다.
//!
//! 지키는 것
//! 1. 이미 있는 파일 위에 그냥 쓰지 않습니다. 덮어쓰기를 골라도 앞의 파일은 휴지통으로 보냅니다.
//! 2. 다른 드라이브로 옮길 때는 복사하고, 내용이 같은지 읽어 확인한 다음에만 원본을 지웁니다.
//! 3. 무엇을 할지 먼저 적고 나서 합니다(history).
//! 4. 보호 목록과 Windows 폴더는 옮기거나 지우지 않습니다.
use crate::{bin::{self, Bin}, entry, history::Journal, jobs::Ctl, sys};
use serde::{Deserialize, Serialize};
use std::{fs, io::{self, Read}, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering::Relaxed}};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Move, Copy, Dup, Rename, Mkdir, Link, Trash, Purge, Restore, Binpurge, Undo, /** 폴더 맞추기 */ Sync, Zip, Unzip, /** PDF */ Merge, Split, Convert }
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Clash { #[default] Both, Over, Skip }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Item { /** 중복을 지울 때, 남겨 둘 똑같은 파일. 지우기 직전에 내용이 같은지 다시 확인합니다 */ #[serde(default)] pub twin: Option<PathBuf>, pub from: PathBuf, #[serde(default)] pub to: Option<PathBuf>, /** 다시 시도할 때, 비면 함께 지울 바깥 폴더 */ #[serde(default)] pub root: Option<PathBuf> }
/// name: 새 이름(이름 바꾸기, 새 폴더) 또는 뒤에 붙일 말(복제, 바로 가기)
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Ask { pub kind: Kind, #[serde(default)] pub items: Vec<Item>, #[serde(default)] pub to: Option<PathBuf>, #[serde(default)] pub name: String, #[serde(default)] pub clash: Clash, #[serde(default)] pub steps: Vec<Step>, #[serde(default)] pub of: Option<u64>, #[serde(default)] pub base: Option<Base>, /** PDF 나누기: 첫 쪽, 끝 쪽, 파일 이름 */ #[serde(default)] pub parts: Vec<(usize, usize, String)>, #[serde(default)] pub conv: Option<crate::convert::Conv>, /** 옮길 폴더가 없으면 만듭니다 */ #[serde(default)] pub make: bool, /** 예약, 규칙, 작업 묶음이 한 일이면 그 이름 */ #[serde(default)] pub auto: Option<String> }
impl Ask { pub fn new(kind: Kind, items: Vec<Item>) -> Ask { Ask { kind, items, to: None, name: String::new(), clash: Clash::Both, steps: vec![], of: None, base: None, parts: vec![], conv: None, make: false, auto: None } } }
/// 되돌리기가 원래 무슨 작업이었는지. redo면 되돌린 것을 다시 실행한 것입니다.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Base { pub kind: Kind, pub n: usize, pub name: String, pub redo: bool }

/// 실제로 한 일 하나. 거꾸로 따라가면 되돌리기가 됩니다.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Step {
    Moved { from: PathBuf, to: PathBuf }, Made { path: PathBuf }, Dir { path: PathBuf }, Rmdir { path: PathBuf },
    Trashed { from: PathBuf, bin: PathBuf }, Restored { to: PathBuf }, Purged { path: PathBuf },
    /// 복사 중인 임시 파일. 끝나면 to로 이름이 바뀝니다. 옮기는 중이면 그다음에 from을 지웁니다.
    Temp { tmp: PathBuf, from: PathBuf, to: PathBuf },
    /// 바로 앞에 적은 일이 실패해서 하지 않았음
    Void,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Fail { pub path: PathBuf, pub why: String, #[serde(default)] pub twin: Option<PathBuf>, #[serde(default)] pub to: Option<PathBuf>, #[serde(default)] pub root: Option<PathBuf>, #[serde(default)] pub step: Option<Step> }

pub const STOP: &str = "stop";
/// 화면이 말로 바꿔 보여 줄 까닭
pub fn why(e: &io::Error) -> String {
    if cfg!(windows) { if let Some(c) = e.raw_os_error() { match c { 32 | 33 => return "inuse".into(), 1235 => return STOP.into(), 111 | 206 => return "toolong".into(), 123 => return "badname".into(), 19 => return "readonly".into(), 362..=410 => return "cloud".into(), _ => {} } } }
    match e.kind() {
        io::ErrorKind::Interrupted => STOP, io::ErrorKind::PermissionDenied => "denied", io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => "missing", io::ErrorKind::AlreadyExists => "exists",
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge => "full", io::ErrorKind::ReadOnlyFilesystem => "readonly", io::ErrorKind::InvalidFilename => "toolong", _ => return format!("other {e}"),
    }.into()
}

/// 보호: 목록에 넣은 파일과 폴더, 그리고 Windows가 쓰는 폴더
#[derive(Clone, Default)]
pub struct Guard { pub list: Vec<PathBuf>, /** 안쪽까지 보호 */ pub system: Vec<PathBuf>, /** 폴더 자체만 보호(내 문서, 드라이브) */ pub fixed: Vec<PathBuf>, /** Store 버전에서 바로 아래에 새로 만든 것이 프로그램 전용 위치로 가는 곳: (폴더, 전용 위치). GitHub 버전은 비어 있음 */ pub apart: Vec<(PathBuf, PathBuf)> }
pub fn low(p: &Path) -> PathBuf { if cfg!(windows) { p.to_string_lossy().replace('/', "\\").to_lowercase().into() } else { p.into() } }
impl Guard {
    /// 이 항목을 옮기거나 지우면 안 되는지. 보호한 것이 안에 들어 있는 폴더도 막습니다.
    pub fn blocks(&self, p: &Path) -> bool {
        let p = low(p);
        self.list.iter().chain(&self.system).any(|g| { let g = low(g); p.starts_with(&g) || g.starts_with(&p) }) || self.fixed.iter().any(|g| low(g).starts_with(&p))
    }
    /// 여기에 만들면 다른 프로그램에는 보이지 않고 제거할 때 함께 지워지는지. 그런 곳에는 만들지 않습니다.
    pub fn lands(&self, to: &Path) -> Res<()> {
        if self.apart.is_empty() { return Ok(()) } let mut own = true;
        for a in to.ancestors() { if let (Some(d), Some(n)) = (a.parent(), a.file_name()) { let d = low(d); if self.apart.iter().any(|(r, m)| low(r) == d && (own || !exists(a) || exists(&m.join(n)))) && !self.apart.iter().any(|(r, _)| low(r) == low(a)) { return Err("appdata".into()) } } own = false } Ok(())
    }
}

/// Windows에서 쓸 수 있는 이름인지
pub fn good_name(n: &str) -> bool {
    let stem = n.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let dev = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.chars().count() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit() && c != '0' || "¹²³".contains(c)));
    !n.is_empty() && n != "." && n != ".." && !dev && !n.ends_with(['.', ' ']) && !n.starts_with(' ') && n.encode_utf16().count() <= 255 && !n.chars().any(|c| c < ' ' || "\\/:*?\"<>|".contains(c))
}
fn split(name: &str, dir: bool) -> (&str, &str) { match name.rfind('.') { Some(i) if i > 0 && !dir => name.split_at(i), _ => (name, "") } }
pub fn exists(p: &Path) -> bool { !matches!(fs::symlink_metadata(p), Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)) }
/// 겹치면 "이름 (2).jpg"
pub fn free(dir: &Path, name: &str, is_dir: bool) -> String {
    if !exists(&dir.join(name)) { return name.into() }
    let (a, b) = split(name, is_dir);
    (2..).map(|i| format!("{a} ({i}){b}")).find(|n| !exists(&dir.join(n))).unwrap()
}

pub struct Run<'a> { pub guard: &'a Guard, pub bin: &'a dyn Bin, pub ctl: &'a Ctl, pub log: &'a mut Journal, /** 시험용: 같은 드라이브도 다른 드라이브처럼 */ pub cross: bool, pub fails: Vec<Fail>, pub skipped: usize, /** 휴지통이 없는 드라이브에서 덮어쓰기 전의 파일을 둘 곳: (기준 폴더, 보관 폴더) */ pub keep: Option<(PathBuf, PathBuf)> }
/// 덮어쓰기 전에 치워 둔 파일
enum Old { Bin(PathBuf), Side(PathBuf) }
pub type Res<T> = Result<T, String>;
pub fn reader(p: &Path) -> Res<io::BufReader<fs::File>> { fs::File::open(p).map(io::BufReader::new).map_err(|e| why(&e)) }
/// 크기나 수정한 때가 달라졌는지
fn differs(a: &fs::Metadata, b: &fs::Metadata) -> bool { (a.len(), a.modified().ok()) != (b.len(), b.modified().ok()) }
macro_rules! io { ($e:expr) => { $e.map_err(|e| why(&e))? }; }

/// 디스크에 다 쓰일 때까지 기다립니다.
fn flush(p: &Path) -> Res<()> { if let Ok(f) = fs::OpenOptions::new().write(true).open(p) { io!(f.sync_all()) } Ok(()) }

impl Run<'_> {
    /// 항목을 하나씩 합니다. 하나가 실패해도 나머지는 계속합니다. 끝까지 갔으면 true, 중간에 취소했으면 false
    pub fn go(&mut self, ask: &Ask) -> bool {
        if ask.kind == Kind::Undo { return self.undo(&ask.steps) }
        self.ctl.total.store(ask.items.len() as u64, Relaxed);
        if ask.kind == Kind::Rename && ask.items.iter().any(|i| i.to.is_some()) { return self.renames(&ask.items) }
        if matches!(ask.kind, Kind::Zip | Kind::Merge) { return self.whole(ask) }
        if matches!(ask.kind, Kind::Copy | Kind::Move | Kind::Dup | Kind::Sync) || (ask.kind == Kind::Convert && ask.items.first().is_some_and(|i| crate::convert::is_av(&i.from))) {
            let far = |i: &Item| ask.kind != Kind::Move || self.cross || i.to.as_deref().or(ask.to.as_deref()).is_some_and(|t| !sys::same_volume(&i.from, t));
            for i in &ask.items { if self.ctl.stopped() { return false } if far(i) { self.ctl.all.fetch_add(weigh(&i.from, self.ctl), Relaxed); } }
        }
        for i in &ask.items {
            if self.ctl.gate().is_err() { return false }
            self.ctl.at(&i.from);
            let before = self.fails.len();
            match self.one(ask, i) { Err(w) if w == STOP => return false, Err(w) => { self.fail(&i.from, i.to.as_deref().or(ask.to.as_deref()), i.root.clone(), w); if let Some(f) = self.fails.last_mut() { f.twin = i.twin.clone() } } Ok(()) => {} }
            if self.fails.len() == before { self.ctl.done.fetch_add(1, Relaxed); }
        }
        true
    }
    fn fail(&mut self, p: &Path, to: Option<&Path>, root: Option<PathBuf>, w: String) { self.fails.push(Fail { path: p.into(), why: w, to: to.map(Into::into), root, twin: None, step: None }) }
    fn safe(&self, p: &Path) -> Res<()> { if self.guard.blocks(p) { Err("protected".into()) } else { Ok(()) } }

    fn one(&mut self, ask: &Ask, i: &Item) -> Res<()> {
        let p = &i.from; let name = || p.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("protected".to_string());
        let to = i.to.as_deref().or(ask.to.as_deref()); let self_ctl = self.ctl;
        match ask.kind {
            Kind::Move | Kind::Copy => {
                let to = to.ok_or("missing")?; let mv = ask.kind == Kind::Move;
                if mv { self.safe(p)? } if ask.make && fs::symlink_metadata(p).is_ok() { self.mkdirs(to)? }
                if !to.is_dir() { return Err("missing".into()) }
                self.put(p, to, &name()?, mv, ask.clash, i.root.as_deref().unwrap_or(p))?;
                // 다시 시도해서 다 옮긴 폴더는 비었을 때만 지웁니다.
                if let (true, Some(r)) = (mv, &i.root) { let mut d = p.parent(); while let Some(x) = d.filter(|x| x.starts_with(r)) { if self.rmdir(x).is_err() { break } d = x.parent() } }
                Ok(())
            }
            Kind::Dup => { let (n, d) = (name()?, p.parent().ok_or("protected")?); let dir = io!(fs::symlink_metadata(p)).is_dir(); let (a, b) = split(&n, dir); self.put(p, d, &format!("{a}{}{b}", ask.name), false, Clash::Both, p) }
            Kind::Rename => {
                self.safe(p)?; if !good_name(&ask.name) { return Err("badname".into()) }
                let to = p.with_file_name(&ask.name); if to == *p { return Ok(()) }
                self.rename(p, &to)
            }
            Kind::Mkdir => { if !good_name(&ask.name) { return Err("badname".into()) } let d = p.join(free(p, &ask.name, true)); self.guard.lands(&d)?; io!(fs::create_dir(&d)); self.log.add(Step::Dir { path: d }); Ok(()) }
            Kind::Link => { let d = to.ok_or("missing")?; let f = d.join(free(d, &format!("{}{}.lnk", name()?, ask.name), false)); self.guard.lands(&f)?; sys::shortcut(p, &f)?; self.log.add(Step::Made { path: f }); Ok(()) }
            Kind::Trash => { self.safe(p)?; if let Some(t) = &i.twin { if !t.is_file() || real(t) == real(p) || sys::file_id(t).is_some_and(|a| Some(a) == sys::file_id(p)) || !same(p, t, self.ctl)? { return Err("differs".into()) } } self.trash(p).map(|_| ()) }
            Kind::Purge => { self.safe(p)?; let m = io!(fs::symlink_metadata(p)); self.log.add(Step::Purged { path: p.clone() }); io!(if m.is_dir() { fs::remove_dir_all(p) } else { remove(p) }); Ok(()) }
            Kind::Restore | Kind::Binpurge => {
                if !bin::owns(&self.bin.dirs(), p) { return Err("missing".into()) }
                if ask.kind == Kind::Binpurge { bin::purge(p)?; self.log.add(Step::Purged { path: p.clone() }) } else { self.guard.lands(&bin::home(p).ok_or("missing")?)?; let to = bin::restore(p, false)?; self.log.add(Step::Restored { to }) } Ok(())
            }
            Kind::Sync => {
                let (to, root) = (to.ok_or("missing")?, i.root.as_ref().ok_or("missing")?); if !root.is_dir() || !to.starts_with(root) { return Err("missing".into()) }
                if self.keep.as_ref().is_none_or(|k| k.0 != *root) { self.keep = Some((root.clone(), root.join(crate::compare::OLD).join(chrono::Local::now().format("%Y-%m-%d %H%M%S").to_string()))) }
                self.mkdirs(to)?; self.put(p, to, &name()?, false, Clash::Over, p)
            }
            Kind::Unzip => self.unzip(p, to.ok_or("missing")?, &ask.name),
            Kind::Split => {
                let d = to.ok_or("missing")?; if !d.is_dir() { return Err("missing".into()) } let s = crate::pdf::Source::open(p)?; self.ctl.total.store(ask.parts.len() as u64, Relaxed); let done = self.ctl.done.load(Relaxed);
                for (k, (a, z, n)) in ask.parts.iter().enumerate() { self.ctl.gate()?; if !good_name(n) { return Err("badname".into()) } self.make(p, &d.join(free(d, n, false)), &mut |t| s.part(*a, *z, t))?; if k + 1 < ask.parts.len() { self.ctl.done.store(done + k as u64 + 1, Relaxed) } } Ok(())
            }
            Kind::Convert => {
                let c = ask.conv.as_ref().ok_or("other")?; if c.trash { self.safe(p)? } let d = to.or(p.parent()).ok_or("missing")?; if !d.is_dir() { return Err("missing".into()) }
                let n = name()?; let m = io!(fs::metadata(p)); if m.is_dir() { return Err("method".into()) } let n = format!("{}.{}", split(&n, false).0, c.fmt); let out = d.join(free(d, &n, false));
                self.make(p, &out, &mut |t| { crate::convert::run(p, t, c, self_ctl)?; if let (Ok(f), Ok(x)) = (fs::OpenOptions::new().write(true).open(t), m.modified()) { let _ = f.set_times(fs::FileTimes::new().set_modified(x)); } Ok(()) })?;
                if c.trash { let k = io!(fs::metadata(p)); if differs(&k, &m) { return Err("changed".into()) } self.trash(p)?; // 같은 형식이면 비워진 원래 이름을 이어받습니다.
                    let own = d.join(&n); if own != out && low(&own) == low(p) && !exists(&own) { self.rename(&out, &own)? } } Ok(())
            }
            Kind::Undo | Kind::Zip | Kind::Merge => unreachable!(),
        }
    }

    /// 없는 폴더를 위에서부터 만듭니다.
    fn mkdirs(&mut self, d: &Path) -> Res<()> { if d.is_dir() { return Ok(()) } if let Some(u) = d.parent() { self.mkdirs(u)? } self.guard.lands(d)?; io!(fs::create_dir(d)); self.log.add(Step::Dir { path: d.into() }); Ok(()) }
    /// 임시 이름으로 일하고, 안 되면 임시 파일을 지웁니다. 도중에 꺼져도 무엇을 하던 중인지 기록에 남습니다.
    fn temp(&mut self, from: &Path, to: &Path, f: &mut dyn FnMut(&mut Self, &Path) -> Res<()>) -> Res<()> {
        self.guard.lands(to)?; let tmp = part(to); self.log.add(Step::Temp { tmp: tmp.clone(), from: from.into(), to: to.into() });
        let r = f(self, &tmp); if r.is_err() { let _ = remove(&tmp); self.log.add(Step::Void) } r
    }
    /// 새 파일 하나를 임시 이름으로 만들고, 다 됐을 때만 제 이름을 붙입니다.
    fn make(&mut self, from: &Path, to: &Path, f: &mut dyn FnMut(&Path) -> Res<()>) -> Res<()> {
        self.temp(from, to, &mut |me, tmp| { f(tmp)?; flush(tmp)?; io!(sys::rename_new(tmp, to)); me.log.add(Step::Made { path: to.into() }); Ok(()) })
    }
    /// 여러 항목으로 파일 하나를 만드는 작업(압축, PDF 합치기)
    fn whole(&mut self, ask: &Ask) -> bool {
        let l: Vec<PathBuf> = ask.items.iter().map(|i| i.from.clone()).collect(); let first = l.first().cloned().unwrap_or_default(); let ctl = self.ctl; let mut at = first.clone();
        let r = (|| {
            let d = ask.to.as_deref().filter(|d| d.is_dir()).ok_or("missing")?; if l.is_empty() || !good_name(&ask.name) { return Err("badname".to_string()) } ctl.gate()?; let to = d.join(free(d, &ask.name, false));
            if ask.kind == Kind::Merge { let v: Vec<&Path> = l.iter().map(|p| &**p).collect(); return self.make(&first, &to, &mut |t| crate::pdf::merge(&v, t, |p| { ctl.at(p); let r = ctl.gate(); ctl.done.fetch_add(1, Relaxed); r }).map_err(|(i, w)| { at = l[i].clone(); w })) }
            ctl.all.store(l.iter().map(|p| weigh(p, ctl)).sum(), Relaxed); let ext = entry::ext(&ask.name);
            self.make(&first, &to, &mut |t| crate::archive::pack(&l, t, &ext, &mut |p| ctl.at(p), &mut |n| { ctl.bytes.fetch_add(n, Relaxed); ctl.gate().is_ok() }).map_err(|(p, w)| { at = p; w }))
        })();
        match r { Ok(()) => { ctl.done.store(l.len() as u64, Relaxed); true } Err(w) if w == STOP => false, Err(w) => { ctl.done.store(0, Relaxed); self.fail(&at, ask.to.as_deref(), None, w); true } }
    }
    fn unzip(&mut self, p: &Path, to: &Path, name: &str) -> Res<()> {
        use crate::archive::{self, Watched}; if !to.is_dir() { return Err("missing".into()) } self.guard.lands(&to.join("x"))?; let ctl = self.ctl;
        let size: u64 = archive::list(p)?.iter().map(|x| x.size).sum(); if sys::room(to).is_some_and(|r| size > r) { return Err("full".into()) } ctl.all.fetch_add(size, Relaxed);
        let base = if name.is_empty() { to.to_path_buf() } else { if !good_name(name) { return Err("badname".into()) } let d = to.join(free(to, name, true)); self.mkdirs(&d)?; d }; let mut bad = String::new();
        let r = archive::each(p, &mut |x, r| {
            ctl.gate()?; let Some(rel) = archive::safe(&x.name) else { return Ok(()) }; let full = base.join(&rel); ctl.at(&full);
            // 압축 파일 안의 폴더 이름과 같은 파일이 이미 있으면 그 항목은 풀 수 없습니다.
            if x.dir { if self.mkdirs(&full).is_err() { bad = "exists".into() } return Ok(()) }
            let (Some(d), Some(n)) = (full.parent(), full.file_name()) else { return Ok(()) }; let r = match r { Ok(r) => r, Err(w) => { bad = w; return Ok(()) } }; if self.mkdirs(d).is_err() { bad = "exists".into(); return Ok(()) }
            let target = d.join(free(d, &n.to_string_lossy(), false)); let mut r = Some(r);
            let got = self.make(p, &target, &mut |t| {
                let mut tick = |n| { ctl.bytes.fetch_add(n, Relaxed); ctl.gate().is_ok() }; let mut f = io!(fs::File::create(t)); let r = r.take().ok_or("other")?;
                // 적힌 크기보다 많이 나오면 망가졌거나 일부러 만든 압축 파일입니다.
                let k = io::copy(&mut Watched { r: r.take(x.size + 1), tick: &mut tick }, &mut f).map_err(|e| if ctl.stopped() { STOP.into() } else if e.raw_os_error().is_some() { why(&e) } else { "broken".to_string() })?; if k != x.size { return Err("broken".into()) }
                if x.time > 0 { let _ = f.set_times(fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(x.time as u64))); } Ok(())
            });
            match got { Err(w) if w == "broken" || w == "toolong" => { bad = w; Ok(()) } r => r }
        });
        // 하나도 풀지 못했으면 빈 폴더를 남기지 않습니다.
        if r.is_err() && base != to && fs::read_dir(&base).is_ok_and(|mut d| d.next().is_none()) { let _ = self.rmdir(&base); } r?;
        if bad.is_empty() { Ok(()) } else { Err(if bad == "broken" { "partly".into() } else { bad }) }
    }

    /// 여러 이름을 한꺼번에 바꿉니다. 서로의 이름을 넘겨받을 수 있도록 앞자리가 빌 때까지 뒤의 것을 먼저 바꾸고, 맞물리면 잠깐 다른 이름을 줍니다.
    fn renames(&mut self, items: &[Item]) -> bool {
        struct One { now: PathBuf, to: PathBuf, first: PathBuf, done: bool, on: bool }
        let mut l: Vec<One> = vec![];
        for i in items {
            let r = i.to.clone().ok_or("missing".to_string()).and_then(|to| { self.safe(&i.from)?; if to.parent() != i.from.parent() || !to.file_name().is_some_and(|n| good_name(&n.to_string_lossy())) { return Err("badname".into()) } Ok(to) });
            match r { Ok(to) => l.push(One { now: i.from.clone(), first: i.from.clone(), done: to == i.from, to, on: false }), Err(w) => self.fail(&i.from, i.to.as_deref(), None, w) }
        }
        // 폴더와 그 안의 파일을 함께 골랐으면 안쪽부터 바꿉니다.
        l.sort_by_key(|x| std::cmp::Reverse(x.now.components().count()));
        self.ctl.done.fetch_add(l.iter().filter(|x| x.done).count() as u64, Relaxed);
        let at: std::collections::HashMap<PathBuf, usize> = l.iter().enumerate().map(|(i, x)| (low(&x.now), i)).collect();
        let mut stop = false;
        'all: for s in 0..l.len() {
            let mut stack = vec![s]; l[s].on = true;
            while let Some(&i) = stack.last() {
                if l[i].done { stack.pop(); continue }
                if self.ctl.gate().is_err() { stop = true; break 'all }
                self.ctl.at(&l[i].first);
                match at.get(&low(&l[i].to)).copied().filter(|&j| j != i && !l[j].done && l[j].now == l[j].first) {
                    Some(j) if !l[j].on => { l[j].on = true; stack.push(j); continue }
                    Some(j) => {
                        let tmp = l[j].now.with_file_name(format!(".myfiles-{:x}-{j}.name", bin::now()));
                        match self.rename(&l[j].now.clone(), &tmp) { Ok(()) => { l[j].now = tmp; continue } Err(w) => { let (p, t) = (l[j].first.clone(), l[j].to.clone()); self.fail(&p, Some(&t), None, w); l[j].done = true; } }
                    }
                    None => {}
                }
                if l[i].done { continue }
                let (now, to, first) = (l[i].now.clone(), l[i].to.clone(), l[i].first.clone());
                match self.rename(&now, &to) { Ok(()) => { self.ctl.done.fetch_add(1, Relaxed); } Err(w) => { self.unpark(&now, &first); self.fail(&first, Some(&to), None, w) } }
                l[i].done = true;
            }
        }
        for x in l.iter().filter(|x| !x.done) { self.unpark(&x.now, &x.first) }
        !stop
    }
    /// 잠깐 준 이름을 원래대로. 그 사이 자리를 빼앗겼으면 뒤에 번호를 붙입니다.
    fn unpark(&mut self, now: &Path, first: &Path) { if now != first { if let (Some(d), Some(n)) = (first.parent(), first.file_name()) { let _ = self.rename(now, &d.join(free(d, &n.to_string_lossy(), now.is_dir()))); } } }

    /// 먼저 적고 이름을 바꿉니다. 이미 같은 이름이 있으면 실패합니다.
    fn rename(&mut self, from: &Path, to: &Path) -> Res<()> {
        self.guard.lands(to)?;
        self.log.add(Step::Moved { from: from.into(), to: to.into() });
        sys::rename_new(from, to).map_err(|e| { self.log.add(Step::Void); if e.kind() == io::ErrorKind::CrossesDevices { "cross".into() } else { why(&e) } })
    }
    fn trash(&mut self, p: &Path) -> Res<PathBuf> { io!(fs::symlink_metadata(p)); let bin = self.bin.put(p)?; self.log.add(Step::Trashed { from: p.into(), bin: bin.clone() }); Ok(bin) }
    /// 빈 폴더만 지웁니다.
    fn rmdir(&mut self, p: &Path) -> Res<()> { io!(fs::remove_dir(p)); self.log.add(Step::Rmdir { path: p.into() }); Ok(()) }

    fn put(&mut self, from: &Path, dir: &Path, name: &str, mv: bool, clash: Clash, root: &Path) -> Res<()> {
        self.ctl.gate()?;
        let m = io!(fs::symlink_metadata(from)); let mut to = dir.join(name);
        // 폴더를 자기 안으로 넣을 수는 없습니다.
        if m.is_dir() && low(&real(dir)).starts_with(low(&real(from))) { return Err("inside".into()) }
        let mut old = false;
        if exists(&to) {
            let same = real(from) == real(&to) || low(from) == low(&to);
            if same && mv { return Ok(()) }
            match if same { Clash::Both } else { clash } {
                Clash::Both => to = dir.join(free(dir, name, m.is_dir())),
                Clash::Skip => { self.skipped += 1; return Ok(()) }
                Clash::Over => {
                    let t = io!(fs::symlink_metadata(&to));
                    if m.is_dir() && t.is_dir() { return self.children(from, &to, mv, clash, root) }
                    if m.is_dir() != t.is_dir() { return Err("exists".into()) }
                    self.safe(&to)?; old = true
                }
            }
        }
        // 덮어쓸 파일을 치우기 전에 봅니다.
        self.guard.lands(&to)?;
        if mv && !self.cross {
            let was = if old { Some(self.aside(&to)?) } else { None };
            match self.rename(from, &to) { Err(w) if w == "cross" => self.back(was, &to), r => { if r.is_err() { self.back(was, &to) } return r } }
        }
        if m.file_type().is_symlink() { return Err("link".into()) }
        if m.is_dir() {
            io!(fs::create_dir(&to)); self.log.add(Step::Dir { path: to.clone() });
            let r = self.children(from, &to, mv, Clash::Both, root); if mv { let _ = sys::keep_times(&to, &m); } return r
        }
        self.copy(from, &to, &m, mv, old)
    }
    /// 덮어쓸 자리의 파일을 치웁니다. 휴지통이 없는 드라이브로 백업할 때는 보관 폴더로 옮깁니다.
    fn aside(&mut self, to: &Path) -> Res<Old> {
        match self.trash(to) { Ok(b) => Ok(Old::Bin(b)), Err(w) if w == "nobin" => { let Some((d, rel)) = self.keep.as_ref().and_then(|(r, k)| Some((k.clone(), to.strip_prefix(r).ok()?.to_path_buf()))) else { return Err(w) }; let d = d.join(rel.parent().unwrap_or(Path::new(""))); self.mkdirs(&d)?; let n = d.join(free(&d, &rel.file_name().unwrap_or_default().to_string_lossy(), false)); self.rename(to, &n)?; Ok(Old::Side(n)) } Err(w) => Err(w) }
    }
    /// 치워 둔 것을 제자리로(덮어쓰기가 실패했을 때)
    fn back(&mut self, was: Option<Old>, to: &Path) { match was { Some(Old::Bin(b)) => if let Ok(to) = bin::restore(&b, true) { self.log.add(Step::Restored { to }) }, Some(Old::Side(p)) => { let _ = self.rename(&p, to); } None => {} } }

    fn children(&mut self, from: &Path, to: &Path, mv: bool, clash: Clash, root: &Path) -> Res<()> {
        let list = io!(io!(fs::read_dir(from)).collect::<io::Result<Vec<_>>>());
        for d in list {
            let p = d.path(); self.ctl.at(&p);
            match self.put(&p, to, &d.file_name().to_string_lossy(), mv, clash, root) { Err(w) if w == STOP => return Err(w), Err(w) => self.fail(&p, Some(to), Some(root.into()), w), Ok(()) => {} }
        }
        // 남은 것이 있으면 폴더도 그대로 둡니다.
        if mv { let _ = self.rmdir(from); } Ok(())
    }

    /// 임시 이름으로 복사하고, 다 됐을 때만 제 이름을 붙입니다.
    fn copy(&mut self, from: &Path, to: &Path, m: &fs::Metadata, mv: bool, old: bool) -> Res<()> {
        self.temp(from, to, &mut |me, tmp| me.copy2(from, to, tmp, m, mv, old))
    }
    fn copy2(&mut self, from: &Path, to: &Path, tmp: &Path, m: &fs::Metadata, mv: bool, old: bool) -> Res<()> {
        let ctl = self.ctl; let start = ctl.bytes.load(Relaxed);
        io!(sys::copy(from, tmp, &mut |n| { ctl.bytes.store(start + n, Relaxed); ctl.gate().is_ok() }));
        flush(tmp)?;
        if io!(fs::symlink_metadata(tmp)).len() != m.len() { return Err("changed".into()) }
        if mv && !same(from, tmp, ctl)? { return Err("changed".into()) }
        let n = io!(fs::symlink_metadata(from));
        if differs(&n, m) { return Err("changed".into()) }
        if mv { let _ = sys::keep_times(tmp, m); }
        ctl.bytes.store(start + m.len(), Relaxed);
        let was = if old { Some(self.aside(to)?) } else { None };
        if let Err(e) = sys::rename_new(tmp, to) { self.back(was, to); return Err(why(&e)) }
        if !mv { self.log.add(Step::Made { path: to.into() }); return Ok(()) }
        // 여기서 멈춰도 원본과 확인한 새 파일이 둘 다 있습니다.
        if let Err(e) = remove(from) { if exists(from) { let _ = remove(to); self.back(was, to); return Err(why(&e)) } }
        self.log.add(Step::Moved { from: from.into(), to: to.into() }); Ok(())
    }

    /// 한 일을 뒤에서부터 거꾸로 합니다.
    fn undo(&mut self, steps: &[Step]) -> bool {
        let steps = settle(steps);
        // 새로 만든 폴더 안이 만든 그대로면 폴더째 한 번에 휴지통으로 보냅니다.
        let dirs: Vec<&PathBuf> = steps.iter().filter_map(|s| if let Step::Dir { path } = s { Some(path) } else { None }).collect();
        let made = steps.iter().filter(|s| matches!(s, Step::Made { .. })).count();
        let whole: Vec<PathBuf> = if made < 2 || steps.iter().any(|s| !matches!(s, Step::Dir { .. } | Step::Made { .. })) { vec![] } else {
            dirs.iter().filter(|d| !dirs.iter().any(|o| o != *d && d.starts_with(o))).filter(|d| count(d) == Some(steps.iter().filter(|s| matches!(s, Step::Made { path } | Step::Dir { path } if path.starts_with(d) && path != **d)).count())).map(|d| (*d).clone()).collect()
        };
        let left: Vec<Step> = steps.iter().rev().filter(|s| !matches!(s, Step::Made { path } | Step::Dir { path } if whole.iter().any(|w| path.starts_with(w)))).cloned().chain(whole.iter().map(|d| Step::Made { path: d.clone() })).collect();
        self.ctl.total.store(left.len() as u64, Relaxed);
        for s in left {
            if self.ctl.gate().is_err() { return false }
            let p = match &s { Step::Moved { to, .. } | Step::Restored { to } => to, Step::Made { path } | Step::Dir { path } | Step::Rmdir { path } | Step::Purged { path } => path, Step::Trashed { from, .. } => from, _ => continue }.clone();
            self.ctl.at(&p);
            let r = match &s {
                Step::Moved { from, to } => self.unmove(to, from),
                Step::Made { path } | Step::Restored { to: path } => self.safe(path).and_then(|_| self.trash(path)).map(|_| ()),
                Step::Dir { path } => { let _ = self.rmdir(path); Ok(()) }
                Step::Rmdir { path } => if path.is_dir() { Ok(()) } else { self.guard.lands(path).and_then(|_| fs::create_dir_all(path).map_err(|e| why(&e))).map(|_| self.log.add(Step::Dir { path: path.clone() })) },
                Step::Trashed { bin, from } => self.guard.lands(from).and_then(|_| bin::restore(bin, true)).map(|to| self.log.add(Step::Restored { to })),
                _ => Err("missing".into()),
            };
            match r { Ok(()) => { self.ctl.done.fetch_add(1, Relaxed); } Err(w) if w == STOP => return false, Err(w) => self.fails.push(Fail { path: p, why: w, to: None, root: None, twin: None, step: Some(s) }) }
        }
        true
    }
    fn unmove(&mut self, from: &Path, to: &Path) -> Res<()> {
        self.safe(from)?; let m = io!(fs::symlink_metadata(from));
        // 대문자와 소문자만 바꾼 이름은 "이미 있음"이 아닙니다.
        if exists(to) && real(from) != real(to) { return Err("exists".into()) } self.guard.lands(to)?;
        if let Some(d) = to.parent() { io!(fs::create_dir_all(d)) }
        match self.rename(from, to) { Err(w) if w == "cross" && m.is_file() => self.copy(from, to, &m, true, false), r => r }
    }
}

fn part(to: &Path) -> PathBuf { static N: AtomicU64 = AtomicU64::new(0); to.with_file_name(format!(".myfiles-{:x}-{}-{}.part", bin::now(), std::process::id(), N.fetch_add(1, Relaxed))) }
/// 하지 않은 일(Void)과 임시 파일 기록을 뺍니다.
pub fn settle(steps: &[Step]) -> Vec<Step> {
    let mut o: Vec<Step> = vec![];
    for s in steps { if *s == Step::Void { if let Some(i) = o.iter().rposition(|x| matches!(x, Step::Moved { .. } | Step::Temp { .. })) { o.remove(i); } } else { o.push(s.clone()) } }
    o.retain(|s| !matches!(s, Step::Temp { .. })); o
}
fn count(d: &Path) -> Option<usize> { let mut n = 0; for x in fs::read_dir(d).ok()? { let x = x.ok()?; n += 1; if x.file_type().ok()?.is_dir() { n += count(&x.path())? } } Some(n) }
fn weigh(p: &Path, c: &Ctl) -> u64 {
    if c.stopped() { return 0 }
    match fs::symlink_metadata(p) { Ok(m) if m.is_dir() => fs::read_dir(p).map(|r| r.flatten().map(|d| weigh(&d.path(), c)).sum()).unwrap_or(0), Ok(m) if m.is_file() => m.len(), _ => 0 }
}
/// 링크를 따라간 실제 위치. 같은 파일인지 볼 때만 씁니다.
fn real(p: &Path) -> PathBuf { fs::canonicalize(p).unwrap_or_else(|_| p.into()) }
fn remove(p: &Path) -> io::Result<()> {
    match fs::remove_file(p) {
        // 읽기 전용 파일도 파일 탐색기처럼 지웁니다. 폴더로 가는 링크는 링크만 지웁니다.
        Err(e) if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied => { let m = fs::symlink_metadata(p)?; if m.file_type().is_symlink() { return fs::remove_dir(p) } let mut a = m.permissions(); if !a.readonly() { return Err(e) }
            #[allow(clippy::permissions_set_readonly_false)] a.set_readonly(false); fs::set_permissions(p, a.clone())?; fs::remove_file(p).inspect_err(|_| { a.set_readonly(true); let _ = fs::set_permissions(p, a); }) }
        r => r,
    }
}
/// 두 파일의 내용이 같은지 끝까지 읽어 봅니다.
fn same(a: &Path, b: &Path, c: &Ctl) -> Res<bool> {
    let (mut f, mut g) = (io!(fs::File::open(a)), io!(fs::File::open(b))); let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    let fill = |f: &mut fs::File, b: &mut [u8]| -> io::Result<usize> { let mut n = 0; while n < b.len() { match f.read(&mut b[n..])? { 0 => break, k => n += k } } Ok(n) };
    loop { c.gate()?; let (n, k) = (io!(fill(&mut f, &mut x)), io!(fill(&mut g, &mut y))); if n != k || x[..n] != y[..k] { return Ok(false) } if n == 0 { return Ok(true) } }
}
/// 온라인에만 있는 파일이 들어 있는지(지우기 전에 알리려고 씁니다)
pub fn online(p: &Path) -> bool { entry::is_online(p) }

/// 한 일에서 없어진 경로와 새로 생긴 경로(파일 목록을 고칠 때 씁니다)
pub fn changes(steps: &[Step]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut gone, mut new) = (vec![], vec![]);
    for s in settle(steps) { match s { Step::Moved { from, to } => { gone.push(from); new.push(to) } Step::Made { path } | Step::Dir { path } | Step::Restored { to: path } => new.push(path), Step::Trashed { from: path, .. } | Step::Purged { path } | Step::Rmdir { path } => gone.push(path), _ => {} } }
    new.retain(|p| exists(p)); gone.retain(|p| !exists(p)); (gone, new)
}
