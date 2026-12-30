//! 작업 대기열. 맨 앞의, 일시 중지하지 않은 작업 하나만 움직이고 나머지는 기다립니다.
use crate::{bin::Bin, history::{undoable, History, Summary}, ops::{Ask, Base, Fail, Guard, Item, Kind, Run, Step, STOP}, sys};
use serde::Serialize;
use std::{panic::{catch_unwind, AssertUnwindSafe}, path::Path, sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Arc, Condvar, Mutex, MutexGuard}, thread};

#[derive(Default)]
struct Line { order: Mutex<Vec<(u64, bool)>>, wake: Condvar }
/// 한 곳이 잘못돼도 다른 곳은 계속 쓸 수 있게 합니다.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// 작업 하나의 진행 상태와 멈춤 단추
pub struct Ctl { id: u64, line: Arc<Line>, stop: AtomicBool, pub done: AtomicU64, pub total: AtomicU64, pub bytes: AtomicU64, pub all: AtomicU64, now: Mutex<String> }
impl Ctl {
    fn new(id: u64, line: Arc<Line>) -> Self { Ctl { id, line, stop: false.into(), done: 0.into(), total: 0.into(), bytes: 0.into(), all: 0.into(), now: Default::default() } }
    /// 대기열 없이 바로 실행할 때
    pub fn alone() -> Self { let l = Arc::new(Line::default()); lock(&l.order).push((0, false)); Ctl::new(0, l) }
    pub fn stopped(&self) -> bool { self.stop.load(Relaxed) }
    pub fn stop(&self) { self.stop.store(true, Relaxed); let _g = lock(&self.line.order); self.line.wake.notify_all() }
    /// 차례가 될 때까지 기다립니다. 파일 사이와 큰 파일을 복사하는 중간에 부릅니다.
    pub fn gate(&self) -> Result<(), String> {
        let mut o = lock(&self.line.order);
        loop { if self.stopped() { return Err(STOP.into()) } if o.iter().find(|x| !x.1).is_some_and(|x| x.0 == self.id) { return Ok(()) } o = self.line.wake.wait(o).unwrap_or_else(|e| e.into_inner()) }
    }
    /// 지금 내 차례인지. 기다리지 않습니다.
    pub fn turn(&self) -> bool { lock(&self.line.order).iter().find(|x| !x.1).is_some_and(|x| x.0 == self.id) }
    pub fn at(&self, p: &Path) { *lock(&self.now) = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned() }
}

struct Job { ctl: Arc<Ctl>, ask: Ask, sum: Mutex<Summary> }
#[derive(Serialize)]
#[derive(Clone)]
pub struct Shown { #[serde(flatten)] sum: Summary, total: u64, at: u64, bytes: u64, all: u64, now: String }
pub struct Queue { line: Arc<Line>, jobs: Mutex<Vec<Arc<Job>>>, pub history: History, bin: Arc<dyn Bin>, pub guard: Mutex<Guard>, start: Mutex<()> }

pub type Done = Box<dyn FnOnce(&Summary, &[Step]) + Send>;
impl Queue {
    pub fn new(history: History, bin: Arc<dyn Bin>) -> Self { Queue { line: Default::default(), jobs: Default::default(), history, bin, guard: Default::default(), start: Default::default() } }
    pub fn bins(&self) -> Vec<std::path::PathBuf> { self.bin.dirs() }

    pub fn add(self: &Arc<Self>, ask: Ask, end: Done) -> Result<u64, String> {
        let g = lock(&self.start);
        let id = lock(&self.jobs).iter().map(|j| j.ctl.id + 1).max().unwrap_or(0).max(self.history.fresh());
        let first = ask.items.first().map(|i| &i.from); let name = if ask.kind == Kind::Mkdir { ask.name.clone() } else { first.map(|p| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned()).unwrap_or_default() };
        let to = if ask.kind == Kind::Rename { ask.items.first().map(|i| i.to.clone().unwrap_or_else(|| i.from.with_file_name(&ask.name))) } else { ask.to.clone().or_else(|| ask.items.first().and_then(|i| i.to.clone())) };
        let sum = Summary { id, kind: ask.kind, n: ask.items.len().max(ask.steps.len()), name, to, state: "run".into(), done: 0, skipped: 0, bad: 0, fails: vec![], can: false, undone: false, of: ask.of, base: ask.base.clone(), auto: ask.auto.clone() };
        let mut log = self.history.begin(&sum).map_err(|e| format!("nolog {e}"))?;
        let ctl = Arc::new(Ctl::new(id, self.line.clone())); let job = Arc::new(Job { ctl: ctl.clone(), ask, sum: Mutex::new(sum) });
        lock(&self.line.order).push((id, false)); lock(&self.jobs).push(job.clone()); drop(g);
        let q = self.clone();
        thread::spawn(move || {
            let guard = lock(&q.guard).clone(); let _com = sys::Com::new();
            let mut r = Run { guard: &guard, bin: &*q.bin, ctl: &ctl, log: &mut log, cross: false, fails: vec![], skipped: 0, keep: None };
            let whole = catch_unwind(AssertUnwindSafe(|| r.go(&job.ask))).unwrap_or_else(|_| { r.fails.push(Fail { twin: None, path: Default::default(), why: "other".into(), to: None, root: None, step: None }); true });
            let (fails, skipped) = (std::mem::take(&mut r.fails), r.skipped);
            let mut s = lock(&job.sum).clone();
            s.done = ctl.done.load(Relaxed) as usize; s.skipped = skipped; s.bad = fails.len(); s.can = undoable(s.kind, &log.steps);
            s.state = if !whole { "cancel" } else if fails.is_empty() { "done" } else { "part" }.into();
            s.fails = fails; let steps = log.steps.clone();
            // 기록에는 앞의 200개만, 다시 시도할 때 쓰는 것은 모두 남깁니다.
            q.history.end(&Summary { fails: s.fails.iter().take(200).cloned().collect(), ..s.clone() }, log);
            if let Some(mut o) = s.of.and_then(|i| q.history.get(i)) { if s.can { o.undone = true; let _ = q.history.save(&o); } }
            { let mut o = lock(&q.line.order); o.retain(|x| x.0 != id); q.line.wake.notify_all(); }
            *lock(&job.sum) = s.clone();
            if s.state != "part" { lock(&q.jobs).retain(|j| j.ctl.id != id) }
            end(&s, &steps);
        });
        Ok(id)
    }
    /// 화면에 보여 줄 작업. 실행 순서대로, 실패가 남은 작업은 뒤에.
    pub fn show(&self) -> Vec<Shown> {
        let o = lock(&self.line.order).clone(); let run = o.iter().find(|x| !x.1).map(|x| x.0); let mut v: Vec<_> = lock(&self.jobs).clone(); v.sort_by_key(|j| o.iter().position(|x| x.0 == j.ctl.id).unwrap_or(usize::MAX));
        v.iter().map(|j| { let (c, mut s) = (&j.ctl, lock(&j.sum).clone()); if s.state == "run" { if let Some(x) = o.iter().find(|x| x.0 == c.id) { s.state = if x.1 { "pause" } else if run == Some(c.id) { "run" } else { "wait" }.into() } } s.fails.truncate(100);
            Shown { total: c.total.load(Relaxed), at: c.done.load(Relaxed), bytes: c.bytes.load(Relaxed), all: c.all.load(Relaxed), now: lock(&c.now).clone(), sum: s } }).collect()
    }
    pub fn live(&self) -> usize { lock(&self.line.order).len() }
    /// id가 없으면 모두
    pub fn pause(&self, id: Option<u64>, on: bool) { for x in lock(&self.line.order).iter_mut() { if id.is_none_or(|i| i == x.0) { x.1 = on } } self.line.wake.notify_all() }
    pub fn first(&self, id: u64) { let mut o = lock(&self.line.order); if let Some(i) = o.iter().position(|x| x.0 == id) { let mut x = o.remove(i); x.1 = false; o.insert(0, x) } self.line.wake.notify_all() }
    /// 하던 작업은 멈추고, 끝난 작업은 목록에서 지웁니다.
    pub fn cancel(&self, id: u64) { if lock(&self.line.order).iter().any(|x| x.0 == id) { if let Some(j) = lock(&self.jobs).iter().find(|j| j.ctl.id == id) { j.ctl.stop() } } else { lock(&self.jobs).retain(|j| j.ctl.id != id) } }
    pub fn cancel_all(&self) { for j in lock(&self.jobs).iter() { j.ctl.stop() } }
    /// 실패한 것만 다시 하는 새 작업
    pub fn again(&self, id: u64) -> Option<Ask> {
        let mut l = lock(&self.jobs); let i = l.iter().position(|j| j.ctl.id == id && lock(&j.sum).state == "part")?; let j = l.remove(i); let f = std::mem::take(&mut lock(&j.sum).fails);
        let mut a = j.ask.clone(); a.steps = f.iter().rev().filter_map(|f| f.step.clone()).collect(); a.items = f.into_iter().filter(|f| f.step.is_none()).map(|f| Item { from: f.path, to: f.to, root: f.root, twin: f.twin }).collect(); if matches!(a.kind, Kind::Zip | Kind::Merge) { a.items = j.ask.items.clone() } Some(a)
    }
    /// 가장 최근에 한, 아직 되돌리지 않은 작업. redo면 가장 최근에 되돌린 작업
    pub fn last(&self, redo: bool) -> Option<Summary> {
        let l = self.history.list(); let ok = |s: &&Summary| s.state != "run" && s.can && !s.undone;
        if !redo { return l.iter().filter(ok).find(|s| s.base.as_ref().is_none_or(|b| b.redo)).cloned() }
        // 되돌린 뒤에 새 작업을 했으면 다시 실행하지 않습니다.
        for s in l.iter().filter(ok) { match &s.base { None => return None, Some(b) if !b.redo => return Some(s.clone()), _ => {} } } None
    }
    pub fn undo_ask(&self, id: u64) -> Option<Ask> { let s = self.history.get(id).filter(|s| s.can && !s.undone && s.state != "run")?; let base = Some(match s.base { Some(b) => Base { redo: !b.redo, ..b }, None => Base { kind: s.kind, n: s.n, name: s.name, redo: false } }); Some(Ask { base, to: s.to, steps: self.history.steps(s.id), of: Some(id), ..Ask::new(Kind::Undo, vec![]) }) }
}
