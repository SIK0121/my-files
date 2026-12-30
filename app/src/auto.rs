//! 알림 영역에서 도는 부분: 예약 시각 지키기, 새로 들어온 파일 알아채기, 규칙과 작업 묶음 실행. 그리고 스냅샷, 빠른 검색, 우클릭 메뉴
use crate::{enqueue_then, lock, show, App, Res};
use myfiles_core::{auto::{self, Auto, Bundle, Env, Last, Link, Plan, Snap, Tidy, Work}, bin::now, convert, entry, history::Summary, index::{self, Index}, ops::{self, Kind, Step}, store, sys};
use notify::{event::{EventKind, ModifyKind, RenameMode}, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{atomic::{AtomicU64, Ordering::Relaxed}, mpsc, Arc, Condvar, Mutex}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// by: 사람이 "지금 실행"을 눌렀으면 true
enum Do { Auto(Work, bool), Bundle(u64, Vec<PathBuf>) }
#[derive(Default)]
struct Bell { on: Mutex<bool>, ring: Condvar }
type Fresh = Arc<Mutex<HashMap<PathBuf, Instant>>>;
pub struct Robot { /** 자동 작업이 도는 동안 잡고 있습니다. 업데이트가 잡으면 새로 시작하지 않습니다 */ pub gate: Mutex<()>, pub data: Mutex<Auto>, file: PathBuf, bell: Arc<Bell>, send: Mutex<mpsc::Sender<Do>>, /** 실행 취소와 자동 작업으로 생긴 파일. 규칙이 다시 건드리지 않습니다 */ skip: Mutex<HashMap<PathBuf, Instant>>, /** 우클릭 메뉴에서 넘어온 일 */ shell: Mutex<Option<(String, Vec<PathBuf>)>>, seq: AtomicU64 }
impl Robot {
    fn ring(&self) { *lock(&self.bell.on) = true; self.bell.ring.notify_all() }
    fn save(&self, a: &Auto) -> Res<()> { a.save(&self.file).map_err(crate::why) }
    /// 통째로 바꿉니다(백업 가져오기, 다시 연결).
    pub fn put(&self, a: Auto) -> Res<()> { let mut d = lock(&self.data); self.save(&a)?; *d = a; drop(d); self.ring(); Ok(()) }
    /// 마지막으로 켜져 있던 때를 적어 둡니다.
    pub fn bye(&self) { let mut a = lock(&self.data); if !a.rules.is_empty() { a.seen = now(); let _ = self.save(&a); } }
    /// 작업이 끝날 때마다: 옮긴 폴더를 따라가고, 우리가 만든 변화는 새 파일로 보지 않습니다.
    pub fn after(&self, app: &AppHandle, s: &Summary, steps: &[Step]) {
        if s.kind == Kind::Undo || s.auto.is_some() { let mut k = lock(&self.skip); let t = Instant::now(); k.retain(|_, x| t.duration_since(*x) < Duration::from_secs(3600)); for s in steps { match s { Step::Moved { to: p, .. } | Step::Restored { to: p } | Step::Made { path: p } => { k.insert(ops::low(p), t); } _ => {} } } }
        let mut a = lock(&self.data); if a.follow(steps) { let _ = self.save(&a); drop(a); self.ring(); let _ = app.emit("auto", ()); }
    }
}

pub fn start(app: &AppHandle, dir: &Path) {
    let file = dir.join("auto.json"); let (tx, rx) = mpsc::channel::<Do>(); let (fresh, bell) = (Fresh::default(), Arc::<Bell>::default());
    app.manage(Robot { gate: Default::default(), data: Mutex::new(Auto::load(&file)), file, bell: bell.clone(), send: Mutex::new(tx), skip: Default::default(), shell: Default::default(), seq: 0.into() });
    let a = app.clone(); thread::spawn(move || { let _com = sys::Com::new(); for d in rx { let r = a.state::<Robot>(); let _hold = lock(&r.gate); let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&a, d))); } });
    let a = app.clone(); thread::spawn(move || clock(&a, fresh, bell));
}

/* ---------- 시계와 새 파일 ---------- */
fn clock(app: &AppHandle, fresh: Fresh, bell: Arc<Bell>) {
    let r = app.state::<Robot>(); let (f, b) = (fresh.clone(), bell.clone());
    let mut eye: Option<RecommendedWatcher> = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
        let Ok(e) = e else { return }; let l: Vec<PathBuf> = match e.kind { EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(RenameMode::To)) => e.paths, EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => e.paths.into_iter().skip(1).collect(), _ => return };
        let mut m = lock(&f); let was = m.is_empty(); for p in l { m.insert(p, Instant::now()); } if was && !m.is_empty() { *lock(&b.on) = true; b.ring.notify_all() }
    }).ok();
    let mut seen: HashMap<PathBuf, bool> = HashMap::new(); let mut note = Instant::now(); let mut first = true; let mut had: Vec<u64> = vec![];
    loop {
        let t = now(); let (jobs, rest, rules, was) = { let mut a = lock(&r.data); let (w, hit) = a.tick(t); let was = a.seen; let on: Vec<u64> = a.rules.iter().filter(|r| r.on).map(|r| r.id).collect(); let new = on != had; had = on; if hit || (new && !had.is_empty()) || (note.elapsed().as_secs() > 300 && !a.rules.is_empty()) { note = Instant::now(); a.seen = t; let _ = r.save(&a); } (w, a.rest(t), a.rules.iter().filter(|r| r.on && r.now).cloned().collect::<Vec<Tidy>>(), was) };
        if !jobs.is_empty() { let _ = app.emit("auto", ()); } for w in jobs { let _ = lock(&r.send).send(Do::Auto(w, false)); }
        // 규칙이 살펴볼 폴더만 지켜봅니다. 떼었다 다시 붙인 드라이브도 다음 차례에 이어집니다.
        let mut want: HashMap<PathBuf, bool> = HashMap::new(); for x in rules.iter().filter(|r| r.from.is_dir()) { *want.entry(x.from.clone()).or_default() |= x.sub }
        if want != seen { if let Some(e) = &mut eye { for p in seen.keys() { let _ = e.unwatch(p); } want.retain(|p, sub| e.watch(p, if *sub { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive }).is_ok()); } seen = want }
        // 꺼져 있는 동안 새로 생긴 파일
        if first && was > 0 { let mut m = lock(&fresh); for x in &rules { for p in auto::born(x, was) { m.insert(p, Instant::now()); } } } first = false;
        let waiting = !lock(&fresh).is_empty(); if waiting && app.state::<App>().queue.live() == 0 { settle(&r, &fresh, &rules) }
        let mut on = lock(&bell.on); if !*on { on = bell.ring.wait_timeout(on, if waiting { rest.min(Duration::from_secs(1)) } else { rest }).unwrap_or_else(|e| e.into_inner()).0 } let rang = std::mem::take(&mut *on); drop(on); if rang && waiting { thread::sleep(Duration::from_millis(200)) }
    }
}
/// 다 들어온 파일만 규칙에 넘깁니다. 아직 쓰는 중이면 더 기다립니다.
fn settle(r: &Robot, fresh: &Fresh, rules: &[Tidy]) {
    let old: Vec<PathBuf> = lock(fresh).iter().filter(|x| x.1.elapsed() > Duration::from_secs(3)).map(|x| x.0.clone()).collect(); let (mut l, mut dirs) = (vec![], vec![]);
    for p in old {
        if p.is_file() && sys::busy(&p) { lock(fresh).insert(p, Instant::now()); continue } lock(fresh).remove(&p); if lock(&r.skip).remove(&ops::low(&p)).is_some() { continue }
        if p.is_dir() { dirs.push(p) } else if p.is_file() { l.push(p) }
    }
    for d in dirs { for x in rules.iter().filter(|x| x.sub) { if ops::low(&d).starts_with(ops::low(&x.from)) { l.extend(auto::born(&Tidy { from: d.clone(), ..x.clone() }, 0)) } } } l.sort(); l.dedup(); { let mut k = lock(&r.skip); l.retain(|p| k.remove(&ops::low(p)).is_none()); }
    if !l.is_empty() { let _ = lock(&r.send).send(Do::Auto(Work::Rules(rules.iter().map(|r| r.id).collect(), Some(l)), false)); }
}

/* ---------- 실행 ---------- */
fn env<T>(app: &AppHandle, f: impl FnOnce(&Env) -> T) -> T {
    let st = app.state::<App>(); let guard = lock(&st.queue.guard).clone();
    f(&Env { guard, tool: convert::tool(&st.dir), send: &|a| { let (tx, rx) = mpsc::channel(); enqueue_then(app, a, Some(tx))?; rx.recv().map_err(|_| "other".to_string()) },
        tag: &|l, t| { let mut m = lock(&st.marks); m.tag(l, &[t.into()], &[], None); let _ = m.save(&st.dir.join("marks.json")); let _ = app.emit("marks", &*m); }, tags: &|p| lock(&st.marks).of(p).to_vec() })
}
fn work(app: &AppHandle, d: Do) {
    let r = app.state::<Robot>(); let a = lock(&r.data).clone(); let tell = |what: &str, id: u64, name: &str, l: &Last, by: bool| { let _ = app.emit("auto-done", json!({ "what": what, "id": id, "name": name, "n": l.n, "bad": l.bad, "why": l.why, "by": by })); };
    match d {
        Do::Auto(Work::Plan(id), by) => { let Some(p) = a.plans.iter().find(|p| p.id == id) else { return }; let l = env(app, |v| auto::run_plan(p, &a.bundles, v, now())); { let mut a = lock(&r.data); if let Some(p) = a.plans.iter_mut().find(|p| p.id == id) { p.last = Some(l.clone()) } let _ = r.save(&a); } tell("plan", id, &p.name, &l, by) }
        Do::Auto(Work::Rules(ids, only), by) => { let l = env(app, |v| auto::run_rules(&a.rules, &ids, only.as_deref(), !by, v, now())); let mut w = lock(&r.data);
            for (id, l) in l { if only.is_some() && l.n + l.bad == 0 && l.why.is_empty() { continue } let Some(x) = w.rules.iter_mut().find(|r| r.id == id) else { continue }; x.last = Some(l.clone()); tell("rule", id, &x.name, &l, by) } let _ = r.save(&w); }
        Do::Bundle(id, l) => { let Some(b) = a.bundles.iter().find(|b| b.id == id) else { return }; let l = env(app, |v| auto::run_bundle(b, l, v, now())); tell("bundle", id, &b.name, &l, true) }
    }
    let _ = app.emit("auto", ());
}

/* ---------- 화면이 부르는 명령 ---------- */
fn shown(a: &Auto) -> Value {
    let last = |l: &Option<Last>| l.as_ref().map(|l| json!({ "at": entry::when(l.at), "n": l.n, "bad": l.bad, "why": l.why }));
    json!({ "plans": a.plans.iter().map(|p| { let mut v = json!(p); v["next"] = json!(if p.on { entry::when(p.due) } else { String::new() }); v["last"] = json!(last(&p.last)); v }).collect::<Vec<_>>(), "rules": a.rules.iter().map(|p| { let mut v = json!(p); v["last"] = json!(last(&p.last)); v }).collect::<Vec<_>>(), "bundles": a.bundles })
}
#[tauri::command(async)]
pub fn auto_get(r: State<Robot>) -> Value { shown(&lock(&r.data)) }
fn fresh_id(a: &Auto) -> u64 { a.plans.iter().map(|x| x.id).chain(a.rules.iter().map(|x| x.id)).chain(a.bundles.iter().map(|x| x.id)).chain(a.snaps.iter().map(|x| x.id)).max().unwrap_or(0).max(now() as u64) + 1 }
fn put<T>(l: &mut Vec<T>, x: T, id: u64, of: fn(&T) -> u64) { match l.iter().position(|y| of(y) == id) { Some(i) => l[i] = x, None => l.push(x) } }
fn change(r: &Robot, f: impl FnOnce(&mut Auto) -> Res<()>) -> Res<Value> { let v = { let mut a = lock(&r.data); let was = a.clone(); if let Err(e) = f(&mut a).and_then(|_| r.save(&a)) { *a = was; return Err(e) } shown(&a) }; r.ring(); Ok(v) }
fn bad<E: std::fmt::Display>(e: E) -> String { format!("other {e}") }
#[tauri::command(async)]
pub fn auto_put(r: State<Robot>, what: String, value: Value) -> Res<Value> {
    change(&r, |a| { let id = value["id"].as_u64().filter(|i| *i > 0).unwrap_or_else(|| fresh_id(a)); match &*what {
        "plan" => { let mut p: Plan = serde_json::from_value(value).map_err(bad)?; p.id = id; p.on = true; p.arm(now()); if !p.on { return Err("past".into()) } p.last = a.plans.iter().find(|x| x.id == id).and_then(|x| x.last.clone()); put(&mut a.plans, p, id, |x| x.id) }
        "rule" => { let mut p: Tidy = serde_json::from_value(value).map_err(bad)?; p.id = id; p.day = auto::today(now()); p.last = a.rules.iter().find(|x| x.id == id).and_then(|x| x.last.clone()); put(&mut a.rules, p, id, |x| x.id) }
        "bundle" => { let mut p: Bundle = serde_json::from_value(value).map_err(bad)?; p.id = id; put(&mut a.bundles, p, id, |x| x.id) } _ => return Err("other".into()) } Ok(()) })
}
/// 켜고 끄기, 지우기, 순서 올리기
#[tauri::command(async)]
pub fn auto_do(r: State<Robot>, what: String, id: u64) -> Res<Value> {
    change(&r, |a| { match &*what {
        "plan-on" => if let Some(p) = a.plans.iter_mut().find(|p| p.id == id) { if p.on { p.on = false } else { p.on = true; p.arm(now()); if !p.on { return Err("past".into()) } } }, "plan-del" => a.plans.retain(|p| p.id != id),
        "rule-on" => if let Some(p) = a.rules.iter_mut().find(|p| p.id == id) { p.on = !p.on; p.day = auto::today(now()) }, "rule-del" => a.rules.retain(|p| p.id != id), "rule-up" => if let Some(i) = a.rules.iter().position(|p| p.id == id).filter(|i| *i > 0) { a.rules.swap(i, i - 1) },
        "bundle-del" => a.bundles.retain(|p| p.id != id), _ => return Err("other".into()) } Ok(()) })
}
#[tauri::command(async)]
pub fn auto_run(r: State<Robot>, what: String, id: u64, paths: Vec<PathBuf>) -> Res<()> { lock(&r.send).send(match &*what { "plan" => Do::Auto(Work::Plan(id), true), "rule" => Do::Auto(Work::Rules(vec![id], None), true), _ => Do::Bundle(id, paths) }).map_err(bad) }
/// 저장하기 전의 미리 보기. 시간이 걸리면 살펴본 데까지만 보여 줍니다.
#[tauri::command(async)]
pub fn plan_look(st: State<App>, plan: Plan) -> Value {
    let mut p = plan; p.on = true; p.arm(now()); let next = if p.on { entry::when(p.due) } else { String::new() }; if p.act == "sync" { return json!({ "next": next, "n": 0 }) } let g = lock(&st.queue.guard).clone();
    match auto::plan_hits(&p, &g, now(), Some(Instant::now() + Duration::from_secs(2))) { Ok(f) => json!({ "next": next, "n": f.hits.len(), "cut": f.cut }), Err(w) => json!({ "next": next, "n": 0, "why": w }) }
}
#[tauri::command(async)]
pub fn rule_look(app: AppHandle, r: State<Robot>, rule: Option<Tidy>) -> Value {
    let one = rule.is_some(); let l = match rule { Some(mut x) => { x.id = 1; vec![x] } None => lock(&r.data).rules.clone() }; let ids: Vec<u64> = l.iter().map(|x| x.id).collect();
    env(&app, |v| Value::Array(auto::rule_hits(&l, &ids, None, false, &v.guard, v.tags, now(), Some(Instant::now() + Duration::from_secs(2))).into_iter().map(|(id, f)| match f {
        Ok(f) => { let x = l.iter().find(|x| x.id == id).unwrap(); json!({ "id": id, "n": f.hits.len(), "cut": f.cut, "rows": if one { f.hits.iter().take(200).map(|h| json!({ "name": h.e.name, "kind": entry::kind(&h.e.name), "to": if matches!(&*x.act, "move" | "copy") { x.dest(&h.path, &h.e) } else { PathBuf::new() } })).collect() } else { vec![] } }) } Err(w) => json!({ "id": id, "n": 0, "why": w, "rows": [] }) }).collect()))
}

/* 스냅샷 */
#[tauri::command(async)]
pub fn opened() -> Vec<Value> { let mut l = sys::opened(); l.sort_by_key(|o| std::cmp::Reverse(o.at)); l.into_iter().map(|o| json!({ "path": o.path, "dir": o.dir, "app": o.app, "at": entry::when(o.at), "kind": kind(&o.path, o.dir) })).collect() }
fn kind(p: &Path, dir: bool) -> &'static str { if dir { "folder" } else { entry::kind(&p.file_name().unwrap_or_default().to_string_lossy()) } }
fn snaps_of(a: &Auto) -> Vec<Value> { a.snaps.iter().map(|s| json!({ "id": s.id, "name": s.name, "at": entry::when(s.at), "items": s.items.iter().map(|i| json!({ "path": i.path, "dir": i.dir, "app": i.app, "kind": kind(&i.path, i.dir), "gone": std::fs::symlink_metadata(&i.path).is_err() })).collect::<Vec<_>>() })).collect() }
#[tauri::command(async)]
pub fn snaps(r: State<Robot>) -> Vec<Value> { let a = lock(&r.data).clone(); snaps_of(&a) }
/// new: 새로 저장, add: 항목 넣기, name: 이름 바꾸기, cut: 항목 빼기, del: 지우기
#[tauri::command(async)]
pub fn snap_do(r: State<Robot>, what: String, id: u64, name: String, items: Vec<Link>) -> Res<Vec<Value>> {
    change(&r, |a| { if what == "new" { let id = fresh_id(a); a.snaps.insert(0, Snap { id, name, at: now(), items }); return Ok(()) } if what == "del" { a.snaps.retain(|s| s.id != id); return Ok(()) }
        let s = a.snaps.iter_mut().find(|s| s.id == id).ok_or("missing")?; match &*what { "add" => for i in items { if !s.items.iter().any(|x| ops::low(&x.path) == ops::low(&i.path)) { s.items.push(i) } }, "name" => s.name = name, "cut" => s.items.retain(|x| !items.iter().any(|i| i.path == x.path)), _ => return Err("other".into()) } Ok(()) })?;
    let a = lock(&r.data).clone(); Ok(snaps_of(&a))
}
/// 붙여 넣은 경로를 하나씩 확인합니다.
#[tauri::command(async)]
pub fn paths_look(paths: Vec<PathBuf>) -> Vec<Value> { paths.into_iter().map(|p| { let e = p.is_absolute().then(|| std::fs::metadata(&p)); match e { None => json!({ "path": p, "why": "badpath" }), Some(Err(e)) => json!({ "path": p, "why": ops::why(&e) }), Some(Ok(m)) => json!({ "path": p, "dir": m.is_dir(), "kind": kind(&p, m.is_dir()) }) } }).collect() }

/* 빠른 검색 */
pub fn hotkey(app: &AppHandle, key: &str) -> Res<()> { let g = app.global_shortcut(); let _ = g.unregister_all(); if key.is_empty() { return Ok(()) } g.on_shortcut(key, |a, _, e| if e.state == ShortcutState::Pressed { quick_open(a) }).map_err(|_| "taken".into()) }
/// 설정에 적힌 단축키. 껐으면 빈 글자
pub fn key_of(set: &Value) -> String { if set["hot"] == json!(false) { String::new() } else { set["hotkey"].as_str().unwrap_or("Ctrl+Alt+Space").into() } }
#[tauri::command(async)]
pub fn hot_set(app: AppHandle, key: String) -> Res<()> { hotkey(&app, &key) }
fn quick_open(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") { let _ = w.close(); return }
    crate::web::window(app, "quick", "quick.html", |b| b.inner_size(640.0, 500.0).resizable(false).maximizable(false).minimizable(false).always_on_top(true).skip_taskbar(true).focused(true), |_| {});
}
#[tauri::command(async)]
pub fn quick_show(app: AppHandle) { quick_open(&app) }
#[tauri::command(async)]
pub fn quick(st: State<App>, r: State<Robot>, q: String) -> Value {
    let my = r.seq.fetch_add(1, Relaxed) + 1; let q = q.trim().to_lowercase(); if q.is_empty() { return json!({ "rows": [] }) } let hidden = lock(&st.set)["hidden"] == json!(true);
    let mut ix = lock(&st.index); if r.seq.load(Relaxed) != my { return Value::Null } if ix.is_none() { *ix = Index::load(&st.dir.join("index.bin")) } let Some(x) = ix.as_ref() else { return json!({ "rows": [], "noindex": true }) };
    let mut l: Vec<(PathBuf, bool, i64)> = x.search(&q, hidden).into_iter().map(|i| (i.path(), i.e.dir, i.e.modified)).collect(); drop(ix);
    let m = lock(&st.marks).clone(); let tagged = |p: &Path| m.of(p).iter().any(|t| t.to_lowercase().contains(&q)); let mut have: HashSet<PathBuf> = l.iter().map(|x| ops::low(&x.0)).collect();
    for (p, _) in m.tags.iter().filter(|x| tagged(&x.0)) { if have.insert(ops::low(p)) { if let Some(e) = entry::one(p) { l.push((p.clone(), e.dir, e.modified)) } } }
    // 이름이 찾는 말로 시작하는 것, 즐겨찾기, 최근에 고친 것 순서
    let all = l.len(); let mut l: Vec<_> = l.into_iter().map(|x| { let n = x.0.file_name().unwrap_or_default().to_string_lossy().to_lowercase(); let fav = m.favs.iter().any(|f| ops::low(f) == ops::low(&x.0)); ((!n.starts_with(&q), !fav, !n.contains(&q), -x.2), x) }).collect(); if l.len() > 7 { l.select_nth_unstable_by(6, |a, b| a.0.cmp(&b.0)); l.truncate(7) } l.sort_by(|a, b| a.0.cmp(&b.0));
    json!({ "n": all, "rows": l.into_iter().map(|(_, (p, dir, _))| json!({ "path": p, "name": p.file_name().unwrap_or_default().to_string_lossy(), "dir": dir, "kind": kind(&p, dir), "gone": std::fs::symlink_metadata(&p).is_err() })).collect::<Vec<_>>() })
}
/// 폴더와 "위치 열기"는 My Files에서, 파일은 그 파일의 프로그램에서 엽니다.
#[tauri::command(async)]
pub fn quick_go(app: AppHandle, path: PathBuf, dir: bool, reveal: bool) -> Res<()> { if dir || reveal { hand(&app, if dir && !reveal { "open" } else { "reveal" }, vec![path]) } else { sys::open(&path)? } if let Some(w) = app.get_webview_window("quick") { let _ = w.close(); } Ok(()) }

/* 파일 탐색기 우클릭 메뉴, 자동 실행 */
fn hand(app: &AppHandle, what: &str, l: Vec<PathBuf>) { *lock(&app.state::<Robot>().shell) = Some((what.into(), l)); show(app); let _ = app.emit("shell", ()); }
/// 여러 파일을 고르면 파일마다 한 번씩 불리므로 잠깐 모았다가 넘깁니다.
pub fn args(app: &AppHandle, l: &[String]) -> bool {
    let Some(i) = l.iter().position(|a| a == "--do") else { return false }; let (Some(what), Some(p)) = (l.get(i + 1), l.get(i + 2..).filter(|p| !p.is_empty())) else { return false }; if !["open", "tag", "rename", "convert", "zip", "prot"].contains(&&**what) { return false }
    let r = app.state::<Robot>(); let my = r.seq.fetch_add(1, Relaxed) + 1; { let mut s = lock(&r.shell); match &mut *s { Some((w, l)) if w == what => l.extend(p.iter().map(PathBuf::from)), _ => *s = Some((what.clone(), p.iter().map(PathBuf::from).collect())) } }
    let a = app.clone(); thread::spawn(move || { thread::sleep(Duration::from_millis(400)); let r = a.state::<Robot>(); if r.seq.load(Relaxed) == my && lock(&r.shell).is_some() { show(&a); let _ = a.emit("shell", ()); } }); true
}
#[tauri::command(async)]
pub fn shell_take(r: State<Robot>) -> Option<(String, Vec<PathBuf>)> { lock(&r.shell).take() }
/// 바뀐 것이 있을 때만 Windows 설정에 적습니다. Store 버전의 메뉴(shell)는 menu.txt를 읽어 보여 줍니다: 첫 줄은 제목, 다음 줄부터 "하는 일<탭>보일 말"
#[tauri::command(async)]
pub fn menu_set(st: State<App>, title: String, items: Vec<(String, String)>) -> Res<()> {
    if store::ON { let s: String = std::iter::once(title).chain(items.iter().map(|(a, b)| format!("{a}\t{b}"))).map(|x| x.replace(['\r', '\n'], " ") + "\n").collect(); let f = st.dir.join("menu.txt"); return if std::fs::read_to_string(&f).is_ok_and(|x| x == s) { Ok(()) } else { index::write_safely(&f, s.as_bytes()).map_err(|e| ops::why(&e)) } }
    let f = st.dir.join("menu.json"); let now = json!([std::env::current_exe().ok(), title, items]).to_string(); if std::fs::read_to_string(&f).is_ok_and(|s| s == now) || (items.is_empty() && !f.exists()) { return Ok(()) } sys::menu_set(&title, &items)?; if items.is_empty() { let _ = std::fs::remove_file(&f); } else { let _ = std::fs::write(&f, now); } Ok(()) }
/// 시작 작업에는 실행 인수를 줄 수 없으므로, 창 없이 시작할지는 설정 폴더에 적습니다(Store 버전).
pub fn boot_quiet(dir: &Path) -> bool { myfiles_core::settings::load(&dir.join("boot.json"))["quiet"] != json!(false) }
#[tauri::command(async)]
pub fn boot_get(st: State<App>) -> (bool, bool) { if store::ON { (store::boot_get(), boot_quiet(&st.dir)) } else { sys::boot_get() } }
#[tauri::command(async)]
pub fn boot_set(st: State<App>, on: bool, quiet: bool) -> Res<()> { if !store::ON { return sys::boot_set(on, quiet) } store::boot_set(on)?; myfiles_core::settings::save(&st.dir.join("boot.json"), &json!({ "quiet": quiet })).map_err(|e| ops::why(&e)) }
