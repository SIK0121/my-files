#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! 창, 알림 영역, 화면이 부르는 명령. 실제 일은 core가 합니다.
mod about;
mod auto;
mod drive;
mod more;
#[cfg_attr(feature = "store", path = "update_store.rs")]
mod update;
mod web;
use filebrook_core::{archive, bin, clean, compare, convert, dupes::{self, Find, Group}, entry, history::{History, Summary}, index::{self, Index, Progress, Total}, info, jobs::{lock, Queue, Shown}, marks::{Group as FavGroup, Marks}, naming::{self, Plan, Rule}, ops::{self, Ask, Guard, Kind, Res, Step}, pdf, place, settings, store, sys, text::{self, Memo}, view::{Item, Row, Shots, View}};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::HashMap, io::ErrorKind, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread, time::Duration};
use tauri::{http::Response, menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, AppHandle, Emitter, Manager, State, WindowEvent};

#[derive(Default)]
struct Now { seq: u64, view: View, shot: bool }
struct App {
    /// 설정, 파일 목록을 두는 곳
    dir: PathBuf,
    set: Mutex<Value>, /** 나란히 보기의 왼쪽과 오른쪽 */ now: [Mutex<Now>; 2], shots: Mutex<Shots>,
    /// 창이 열려 있을 때만 메모리에 둡니다.
    index: Mutex<Option<Index>>, totals: Mutex<HashMap<String, Total>>,
    scan: Mutex<Option<Arc<Progress>>>,
    /// 파일을 바꾸는 일은 모두 이 대기열을 거칩니다. dirty는 파일 목록을 고쳤지만 아직 저장하지 않았다는 표시입니다.
    queue: Arc<Queue>, prot: Mutex<Vec<PathBuf>>, dirty: AtomicBool,
    /// 즐겨찾기와 태그
    marks: Mutex<Marks>,
    /// 중복 파일과 비슷한 사진을 찾은 결과
    dups: [Mutex<Dup>; 2],
    /// 문서 속 단어 찾기
    text: Mutex<Text>, memo: Memo,
    /// 폴더 비교. 하나만 돌고, 새로 시작하면 앞의 것은 멈춥니다.
    cmp: Mutex<Option<Arc<Find>>>,
    /// FFmpeg를 내려받는 중이면 그 진행 상태
    tool: Mutex<Option<Arc<Find>>>,
}
#[derive(Default)]
struct Text { run: Option<Arc<Find>>, query: String, hits: Vec<Item> }
#[derive(Default)]
struct Dup { run: Option<Arc<Find>>, list: Vec<Group>, made: String, dirs: Vec<PathBuf> }
/// 지난번에 중간에 꺼진 작업의 수. 화면에 한 번만 알립니다.
struct Cut(std::sync::atomic::AtomicUsize);
fn why(e: std::io::Error) -> String { match e.kind() { ErrorKind::PermissionDenied => "denied", ErrorKind::NotFound | ErrorKind::NotADirectory => "missing", _ => "other" }.into() }

/// 설정의 언어 목록 순서. 여기에 없는 언어는 뒤에 붙습니다.
const LANGS: [&str; 6] = ["ko", "en", "ja", "th", "es", "id"];
#[tauri::command(async)]
fn boot(app: AppHandle, st: State<App>, cut: State<Cut>) -> Value {
    for n in &st.now { lock(n).seq = 0 }
    // 언어 파일은 lang 폴더에 넣기만 하면 목록에 나옵니다.
    let mut langs: Vec<(String, String)> = app.asset_resolver().iter().filter_map(|(k, _)| {
        let id = k.trim_start_matches('/').strip_prefix("lang/")?.strip_suffix(".json")?.to_string();
        let v: Value = serde_json::from_slice(&app.asset_resolver().get(format!("lang/{id}.json"))?.bytes).ok()?;
        Some((id, v["_name"].as_str()?.to_string()))
    }).collect();
    langs.sort_by_key(|(id, _)| (LANGS.iter().position(|x| x == id).unwrap_or(LANGS.len()), id.clone()));
    json!({ "settings": *lock(&st.set), "drives": sys::drives(), "known": sys::known(), "cloud": sys::cloud_roots(), "langs": langs, "system": sys::language(), "version": update::mine(&app), "store": store::ON, "scan": state(&st), "prot": *lock(&st.prot), "marks": *lock(&st.marks), "jobs": st.queue.show(), "cut": cut.0.swap(0, Relaxed) })
}

#[tauri::command(async)]
fn load_index(st: State<App>) -> Option<Value> {
    if lock(&st.index).is_none() { let x = Index::load(&st.dir.join("index.bin"))?; *lock(&st.totals) = x.totals(); *lock(&st.index) = Some(x) }
    lock(&st.index).as_ref().map(|x| json!({ "files": x.count(), "made": entry::when(x.made) }))
}

#[tauri::command(async)]
fn drives() -> Value { json!({ "drives": sys::drives(), "known": sys::known() }) }

#[derive(Serialize)]
struct Sub { name: String, path: PathBuf, more: bool, hidden: bool }
#[tauri::command(async)]
fn subdirs(path: PathBuf, hidden: bool) -> Res<Vec<Sub>> {
    let mut v: Vec<(sys::SortKey, Sub)> = entry::list(&path, hidden).map_err(why)?.into_iter().filter(|e| e.dir).map(|e| { let p = path.join(&e.name); (sys::sort_key(&e.name), Sub { more: entry::has_subdir(&p, hidden), hidden: entry::is_hidden(e.flags), path: p, name: e.name }) }).collect();
    v.sort_by(|a, b| sys::compare(&a.0, &b.0));
    Ok(v.into_iter().map(|x| x.1).collect())
}

#[derive(Serialize)]
struct Opened { count: usize, dirs: usize, files: usize, size: u64, max: u64, rows: Vec<Row>, /** 모아보기의 유형 고르기에 나올 갈래 */ kinds: Vec<&'static str>, /** 저장소 분석에서 제외한 숨긴 파일의 수 */ hid: usize }
#[derive(serde::Deserialize)]
struct Want { seq: u64, path: PathBuf, query: String, key: String, asc: bool, month: bool, hidden: bool, shot: bool, start: usize, #[serde(default)] src: Option<From>, #[serde(default)] kind: String, #[serde(default)] pane: usize, /** 문서 속에서 찾은 것도 함께 */ #[serde(default)] text: bool }
/// 폴더 하나가 아닌 목록. 정렬, 선택, 스크롤은 폴더 화면과 똑같이 합니다.
#[derive(serde::Deserialize)]
#[serde(tag = "of", rename_all = "lowercase")]
enum From { /** kind: file, dir, 비어 있으면 전체. grp면 그룹으로 묶고, shut은 "그룹 없음"이 접혔는지입니다 */ Favs { #[serde(default)] kind: String, #[serde(default)] grp: bool, #[serde(default)] shut: bool }, Tags { tags: Vec<String>, all: bool }, Multi { paths: Vec<PathBuf>, deep: bool }, Under { path: PathBuf }, Big { path: Option<PathBuf> }, When(index::When) }
fn gather(st: &App, ask: &Want, f: &From, hid: &mut usize) -> Res<Vec<Item>> {
    let one = |p: PathBuf| { let at: Arc<Path> = p.parent().unwrap_or(&p).into(); entry::one(&p).map(|e| Item::new(at, e)) };
    Ok(match f {
        // 찾을 수 없는 즐겨찾기도 보여 주어야 지울 수 있습니다.
        From::Favs { kind, .. } => { let l = lock(&st.marks).favs.clone(); l.into_iter().filter_map(|p| one(p.clone()).or_else(|| Some(Item::new(p.parent()?.into(), entry::Entry { name: p.file_name()?.to_string_lossy().into(), dir: false, size: 0, modified: 0, created: 0, flags: entry::GONE })))).filter(|i| kind.is_empty() || i.e.dir == (kind == "dir")).collect() }
        From::Tags { tags, all } => { let l = lock(&st.marks).find(tags, *all); l.into_iter().filter_map(one).collect() }
        From::Multi { paths, deep } => {
            let go = || lock(&st.now[ask.pane.min(1)]).seq == ask.seq; let mut out = vec![]; let roots = if *deep { index::outermost(paths.clone()) } else { paths.clone() };
            for p in roots { entry::walk(&p, *deep, ask.hidden, &go, &mut out) } out.into_iter().map(|(a, e)| Item::new(a, e)).collect()
        }
        From::Under { path } => lock(&st.index).as_ref().ok_or("noindex")?.under(Some(path), ask.hidden, None),
        From::Big { path } => { let x = lock(&st.index).as_ref().ok_or("noindex")?.biggest(path.as_deref(), ask.hidden, 1000); *hid = x.1; x.0 }
        From::When(w) => { let x = lock(&st.index).as_ref().ok_or("noindex")?.when(w, ask.hidden); *hid = x.1; x.0 }
    })
}

/// 폴더를 열거나 검색합니다. 늦게 끝난 앞의 요청은 버립니다(None).
#[tauri::command(async)]
fn open(st: State<App>, ask: Want) -> Res<Option<Opened>> {
    let now = &st.now[ask.pane.min(1)]; { let mut n = lock(now); if ask.seq < n.seq { return Ok(None) } n.seq = ask.seq }
    let (mut kinds, mut hid) = (vec![], 0);
    let items = if let Some(f) = &ask.src {
        let mut l = gather(&st, &ask, f, &mut hid)?; if matches!(f, From::Multi { .. }) { kinds = l.iter().map(|i| entry::kind(&i.e.name)).collect::<std::collections::BTreeSet<_>>().into_iter().collect() }
        let q = ask.query.to_lowercase(); l.retain(|i| (ask.kind.is_empty() || entry::kind(&i.e.name) == ask.kind) && (q.is_empty() || i.e.name.to_lowercase().contains(&q))); l
    } else if ask.query.is_empty() {
        let at: Arc<Path> = ask.path.clone().into();
        entry::list(&ask.path, ask.hidden).map_err(why)?.into_iter().map(|e| Item::new(at.clone(), e)).collect()
    } else {
        let mut l = lock(&st.index).as_ref().ok_or("noindex")?.search(&ask.query, ask.hidden);
        if ask.text { let x = lock(&st.text); if x.query == ask.query { let have: std::collections::HashSet<PathBuf> = l.iter().map(Item::path).collect(); l.extend(x.hits.iter().filter(|i| !have.contains(&i.path())).map(|i| Item::new(i.at.clone(), i.e.clone()))) } } l
    };
    let mut v = View::new(items); let fav = if let Some(From::Favs { grp, shut, .. }) = &ask.src { Some((lock(&st.marks).clone(), *grp, *shut)) } else { None };
    if let Some(f) = &fav { v.grouped(&f.0) }
    v.arrange(&ask.key, ask.asc, ask.month, &mut lock(&st.shots));
    if let Some((m, true, shut)) = &fav { v.fold(&m.groups, *shut) }
    let (mut dirs, mut files, mut size, mut max) = (0, 0, 0, 0); for i in v.shown() { if i.e.dir { dirs += 1 } else { files += 1 } size += i.e.size; max = max.max(i.e.size) }
    let mut n = lock(now);
    if ask.seq != n.seq { return Ok(None) }
    let r = Opened { count: v.len(), dirs, files, size, max, rows: v.rows(ask.start, 60, ask.shot, &mut lock(&st.shots)), kinds, hid };
    n.view = v; n.shot = ask.shot;
    Ok(Some(r))
}
#[tauri::command(async)]
fn rows(st: State<App>, seq: u64, start: usize, count: usize) -> Option<Vec<Row>> {
    st.now.iter().find_map(|n| { let mut n = lock(n); if n.seq != seq { return None } let shot = n.shot; Some(n.view.rows(start, count.min(500), shot, &mut lock(&st.shots))) })
}
#[tauri::command(async)]
fn keys(st: State<App>, seq: u64, from: usize, to: usize) -> Option<Vec<(usize, String, u64, &'static str)>> { st.now.iter().find_map(|n| { let n = lock(n); (n.seq == seq).then(|| n.view.keys(from, to)) }) }

#[tauri::command(async)]
fn details(path: PathBuf, online: bool, lang: String) -> Value {
    if online { return json!({}) }
    let name = path.to_string_lossy(); let kind = entry::kind(&name);
    match kind { "image" | "video" => { let (shot, at) = info::taken(&path); json!({ "dim": if kind == "image" { info::dimensions(&path) } else { None }, "shot": shot, "place": at.map(|(lat, lon)| place::find(lat, lon, &lang)) }) }, "text" => json!({ "text": info::text_head(&path) }), _ => json!({}) }
}
#[tauri::command(async)]
fn total(st: State<App>, path: String) -> Option<Total> { lock(&st.totals).get(&path).copied() }
#[tauri::command(async)]
fn sizes(st: State<App>, paths: Vec<String>) -> Vec<Option<u64>> { let t = lock(&st.totals); paths.iter().map(|p| t.get(p).map(|t| t.size)).collect() }
#[tauri::command(async)]
fn run_file(path: PathBuf) -> Res<()> { sys::open(&path) }

#[tauri::command(async)]
fn save(st: State<App>, value: Value) -> Res<()> { let mut s = lock(&st.set); *s = value; settings::save(&st.dir.join("settings.json"), &*s).map_err(why) }

/* 첫 스캔: 창을 닫아도 알림 영역에서 계속합니다. */
fn state(st: &App) -> Value { match &*lock(&st.scan) { Some(p) => json!({ "phase": if p.paused() { "pause" } else { "run" }, "files": p.files.load(Relaxed), "bytes": p.bytes.load(Relaxed), "now": p.now() }), None => json!({ "phase": "idle" }) } }
#[tauri::command(async)]
fn scan_start(app: AppHandle, st: State<App>, ids: Vec<String>) -> Res<()> {
    let p = Arc::new(Progress::default());
    { let mut s = lock(&st.scan); if s.is_some() { return Ok(()) } *s = Some(p.clone()) }
    // Windows가 설치된 드라이브는 개인 폴더만, 다른 드라이브는 전체를 읽습니다.
    let mut roots = vec![];
    for d in sys::drives().into_iter().filter(|d| ids.contains(&d.id)) { if d.system { roots.extend(sys::known().into_iter().map(|k| k.1)); roots.extend(sys::cloud_roots()) } else { roots.push(PathBuf::from(d.path)) } }
    let (a, q) = (app.clone(), p.clone());
    thread::spawn(move || { while lock(&a.state::<App>().scan).as_ref().is_some_and(|s| Arc::ptr_eq(s, &q)) { let _ = a.emit("scan", state(&a.state::<App>())); thread::sleep(Duration::from_millis(250)) } });
    thread::spawn(move || {
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| index::scan(roots, &p))).ok().flatten();
        let st = app.state::<App>();
        let mut end = json!({ "phase": "stopped" });
        if let Some(x) = done {
            let saved = x.save(&st.dir.join("index.bin")).is_ok();
            end = json!({ "phase": "done", "files": x.count(), "denied": p.denied.load(Relaxed), "made": entry::when(x.made), "saved": saved });
            st.dirty.store(false, Relaxed); drive::scanned(&app, &x);
            if app.get_webview_window("main").is_some() { *lock(&st.totals) = x.totals(); *lock(&st.index) = Some(x) }
        }
        *lock(&st.scan) = None;
        let _ = app.emit("scan", end);
    });
    Ok(())
}
#[tauri::command]
fn scan_pause(st: State<App>, on: bool) { if let Some(p) = &*lock(&st.scan) { p.pause(on) } }
#[tauri::command]
fn scan_stop(st: State<App>) { if let Some(p) = &*lock(&st.scan) { p.cancel() } }

/* 파일 작업 */
/// 작업이 끝나면 파일 목록을 고치고 화면에 알립니다.
fn finished(app: &AppHandle, s: &Summary, steps: &[Step]) {
    let st = app.state::<App>(); let (gone, new) = ops::changes(steps);
    if !gone.is_empty() || !new.is_empty() {
        let mut ix = lock(&st.index);
        if let Some(x) = ix.as_mut() { x.patch(gone, new); st.dirty.store(true, Relaxed); *lock(&st.totals) = x.totals() }
        else { let f = st.dir.join("index.bin"); if let Some(mut x) = Index::load(&f) { x.patch(gone, new); let _ = x.save(&f); } }
    }
    { let mut m = lock(&st.marks); if m.follow(steps) { let _ = m.save(&st.dir.join("marks.json")); let _ = app.emit("marks", &*m); } }
    app.state::<auto::Robot>().after(app, s, steps);
    if steps.iter().any(|s| matches!(s, Step::Trashed { .. } | Step::Restored { .. } | Step::Purged { .. })) { sys::bin_changed() }
    let mut s = s.clone(); s.fails.truncate(100);
    let _ = app.emit("job-done", &s); let _ = app.emit("jobs", st.queue.show());
}
fn keep_index(st: &App) { if st.dirty.swap(false, Relaxed) { if let Some(x) = lock(&st.index).as_ref() { let _ = x.save(&st.dir.join("index.bin")); } } }
fn start(app: &AppHandle, kind: Kind, items: Vec<ops::Item>) -> Res<u64> { if items.is_empty() { return Err("missing".into()) } enqueue(app, Ask::new(kind, items)) }
fn enqueue(app: &AppHandle, ask: Ask) -> Res<u64> { enqueue_then(app, ask, None) }
fn enqueue_then(app: &AppHandle, ask: Ask, end: Option<std::sync::mpsc::Sender<(Summary, Vec<Step>)>>) -> Res<u64> {
    let st = app.state::<App>(); let first = st.queue.live() == 0; let a = app.clone();
    let id = st.queue.add(ask, Box::new(move |s, l| { finished(&a, s, l); if let Some(e) = end { let _ = e.send((s.clone(), l.to_vec())); } }))?;
    if first { let a = app.clone(); thread::spawn(move || loop { thread::sleep(Duration::from_millis(150)); let q = &a.state::<App>().queue; if q.live() == 0 { return } let _ = a.emit("jobs", q.show()); }); }
    Ok(id)
}
#[tauri::command(async)]
fn job_add(app: AppHandle, mut ask: Ask) -> Res<u64> {
    if ask.kind == ops::Kind::Undo { return Err("other".into()) } if let Some(c) = &mut ask.conv { c.tool = convert::tool(&app.state::<App>().dir); if !c.tool.is_file() && ask.items.iter().any(|i| convert::is_av(&i.from)) { return Err("notool".into()) } } enqueue(&app, ask) }
#[tauri::command(async)]
fn job_undo(app: AppHandle, id: Option<u64>, redo: bool) -> Res<Option<Summary>> {
    let q = &app.state::<App>().queue; let Some(s) = (match id { Some(i) => q.history.get(i), None => q.last(redo) }) else { return Ok(None) };
    let Some(a) = q.undo_ask(s.id) else { return Ok(None) }; enqueue(&app, a)?; Ok(Some(s))
}
#[tauri::command(async)]
fn job_do(app: AppHandle, what: String, id: Option<u64>) -> Res<Vec<Shown>> {
    let q = &app.state::<App>().queue;
    match (what.as_str(), id) { ("pause", _) => q.pause(id, true), ("resume", _) => q.pause(id, false), ("first", Some(i)) => q.first(i), ("cancel", Some(i)) => q.cancel(i), ("retry", Some(i)) => if let Some(a) = q.again(i) { enqueue(&app, a)?; }, _ => {} }
    Ok(q.show())
}
#[tauri::command(async)]
fn logs(st: State<App>) -> Vec<Value> { st.queue.history.list().into_iter().map(|s| { let mut v = json!(s); v["at"] = json!(entry::when(s.id as i64)); v }).collect() }
#[tauri::command(async)]
fn logs_clear(st: State<App>) -> Res<()> { if st.queue.live() > 0 { return Err("busy".into()) } st.queue.history.clear(); Ok(()) }
#[tauri::command(async)]
fn log_steps(st: State<App>, id: u64) -> Value { let l = ops::settle(&st.queue.history.steps(id)); json!({ "n": l.len(), "steps": l.into_iter().take(200).collect::<Vec<_>>() }) }

#[tauri::command(async)]
fn bin_list(st: State<App>) -> Vec<Value> { bin::list(&st.queue.bins()).into_iter().map(|b| { let n = b.from.file_name().unwrap_or_default().to_string_lossy().into_owned(); json!({ "bin": b.bin, "name": n, "from": b.from.parent(), "size": b.size, "at": entry::when(b.at), "dir": b.dir, "kind": if b.dir { "folder" } else { entry::kind(&n) }, "typ": sys::type_name(&if b.dir { "/".into() } else { entry::ext(&n) }) }) }).collect() }

/// 보호 목록을 저장하고, 하고 있는 작업 다음부터 바로 지킵니다.
#[tauri::command(async)]
fn prot_set(st: State<App>, add: Vec<PathBuf>, remove: Vec<PathBuf>) -> Res<Vec<PathBuf>> {
    let mut l = lock(&st.prot); let mut v = l.clone(); let is = |a: &Path, b: &Path| ops::low(a) == ops::low(b);
    v.retain(|p| !remove.iter().any(|r| is(r, p))); for a in add { if !v.iter().any(|p| is(p, &a)) { v.push(a) } }
    index::write_safely(&st.dir.join("protect.json"), &serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| ops::why(&e))?;
    lock(&st.queue.guard).list = v.clone(); *l = v.clone(); Ok(v)
}
/* 즐겨찾기와 태그 */
fn mark(st: &App, f: impl FnOnce(&mut Marks)) -> Res<Marks> { let mut m = lock(&st.marks); let mut n = m.clone(); f(&mut n); n.save(&st.dir.join("marks.json")).map_err(|e| ops::why(&e))?; *m = n.clone(); Ok(n) }
#[tauri::command(async)]
fn fav_set(st: State<App>, paths: Vec<PathBuf>, on: bool) -> Res<Marks> { mark(&st, |m| m.fav(&paths, on)) }
#[tauri::command(async)]
fn fav_groups(st: State<App>, groups: Vec<FavGroup>) -> Res<Marks> { mark(&st, |m| m.group(groups)) }
#[tauri::command(async)]
fn tag_set(st: State<App>, paths: Vec<PathBuf>, on: Vec<String>, off: Vec<String>, names: Option<Vec<String>>) -> Res<Marks> { mark(&st, |m| m.tag(&paths, &on, &off, names)) }

/* 일괄 이름 바꾸기. 화면에 보여 준 것과 같은 계산을 실행할 때 다시 합니다. */
fn plan(st: &App, paths: &[PathBuf], rule: &Rule) -> Vec<Plan> { let mut shots = lock(&st.shots); naming::look(paths, rule, &mut |p, e| shots.of(p, e)) }
#[tauri::command(async)]
fn rename_plan(st: State<App>, paths: Vec<PathBuf>, rule: Rule) -> Value { let l = plan(&st, &paths, &rule); let n = l.iter().filter(|p| p.from != p.to).count(); json!({ "n": n, "all": l.len(), "rows": l.into_iter().take(500).collect::<Vec<_>>() }) }
#[tauri::command(async)]
fn rename_go(app: AppHandle, paths: Vec<PathBuf>, rule: Rule) -> Res<u64> {
    start(&app, Kind::Rename, naming::items(plan(&app.state::<App>(), &paths, &rule)))
}
/* 중복 파일(0)과 비슷한 사진(1) */
fn dup_state(d: &Dup) -> Value { match &d.run { Some(f) => json!({ "run": true, "done": f.done.load(Relaxed), "all": f.all.load(Relaxed) }), None => json!({ "run": false }) } }
#[tauri::command(async)]
fn dup_find(app: AppHandle, st: State<App>, photo: bool, dirs: Vec<PathBuf>) -> Res<()> {
    let l = if dirs.is_empty() { Some(dupes::pool(lock(&st.index).as_ref().ok_or("noindex")?, photo)) } else { None }; let (k, f) = (photo as usize, Arc::new(Find::default()));
    { let mut d = lock(&st.dups[k]); if d.run.is_some() { return Ok(()) } d.run = Some(f.clone()) }
    let a = app.clone();
    thread::spawn(move || loop { let v = dup_state(&lock(&a.state::<App>().dups[k])); if v["run"] == false { return } let _ = a.emit("dupes", json!({ "photo": photo, "state": v })); thread::sleep(Duration::from_millis(250)) });
    thread::spawn(move || {
        let st = app.state::<App>(); let file = st.dir.join(if photo { "photos.bin" } else { "hashes.bin" });
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let part = l.is_none(); let l = match l { Some(l) => l, None => dupes::pool_in(dirs.clone(), photo, &f)? }; let mut c = dupes::Cache::load(&file);
            let r = if photo { dupes::similar(l, &mut c, &f, &|p: &Path| sys::pixels(p, 96)) } else { dupes::same(l, &mut c, &f) }?; if part { c.keep(dupes::Cache::load(&file)) } let _ = c.save(&file); Some(r)
        })).ok().flatten();
        let ok = r.is_some(); { let mut d = lock(&st.dups[k]); d.run = None; if let Some(l) = r { d.list = l; d.made = entry::when(bin::now()); d.dirs = dirs } }
        let _ = app.emit("dupes", json!({ "photo": photo, "state": { "run": false, "ok": ok } }));
    });
    Ok(())
}
#[tauri::command(async)]
fn dup_stop(st: State<App>, photo: bool) { if let Some(f) = &lock(&st.dups[photo as usize]).run { f.cancel() } }
/// 확보할 용량이 큰 묶음부터 최대 3,000개. 그사이 바뀐 파일은 뺍니다.
#[tauri::command(async)]
fn dup_list(st: State<App>, photo: bool) -> Value {
    let (l, made, dirs, state) = { let d = lock(&st.dups[photo as usize]); (d.list.clone(), d.made.clone(), d.dirs.clone(), dup_state(&d)) }; let l = dupes::fresh(&l);
    json!({ "state": state, "made": made, "dirs": dirs, "n": l.len(), "groups": l.iter().take(3000).map(|(i, g)| json!({ "id": i, "keep": g.keep, "why": g.why, "gain": dupes::gain(g), "kind": entry::kind(&g.files[g.keep].path.to_string_lossy()), "files": g.files })).collect::<Vec<_>>() })
}
#[tauri::command(async)]
fn dup_info(st: State<App>, paths: Vec<PathBuf>) -> Vec<Value> {
    paths.into_iter().map(|p| match entry::one(&p) { Some(e) => { let k = entry::kind(&e.name); let (made, modified) = (entry::when(e.created), entry::when(e.modified)); json!({ "made": made, "mod": modified, "dim": if k == "image" { info::dimensions(&p) } else { None }, "shot": if matches!(k, "image" | "video") { lock(&st.shots).of(&p, e) } else { String::new() } }) } None => json!({}) }).collect()
}
/// 고른 파일을 휴지통으로 보냅니다. 묶음마다 하나는 남는지 여기서 다시 확인합니다.
#[tauri::command(async)]
fn dup_trash(app: AppHandle, photo: bool, paths: Vec<PathBuf>) -> Res<u64> {
    let want: std::collections::HashSet<PathBuf> = paths.into_iter().collect(); let l = dupes::fresh(&lock(&app.state::<App>().dups[photo as usize]).list.clone()); let mut items = vec![];
    for (_, g) in l { let (del, keep): (Vec<_>, Vec<_>) = g.files.iter().partition(|f| want.contains(&f.path)); if del.is_empty() { continue } let k = if want.contains(&g.files[g.keep].path) { keep.first().ok_or("keepone")?.path.clone() } else { g.files[g.keep].path.clone() }; items.extend(del.into_iter().map(|f| ops::Item { from: f.path.clone(), twin: (!photo).then(|| k.clone()), ..Default::default() })) }
    start(&app, Kind::Trash, items)
}
/* 문서 속 단어 찾기. 찾는 대로 화면에 알리고, 새 단어를 찾으면 앞의 것은 멈춥니다. */
#[tauri::command(async)]
fn text_find(app: AppHandle, st: State<App>, query: String, hidden: bool) -> Res<()> {
    let l = text::pool(lock(&st.index).as_ref().ok_or("noindex")?, hidden); let f = Arc::new(Find::default());
    { let mut x = lock(&st.text); if let Some(o) = &x.run { o.stop.store(true, Relaxed) } *x = Text { run: Some(f.clone()), query: query.clone(), hits: vec![] } }
    let show = |f: &Find, q: &str, run: bool| json!({ "query": q, "run": run, "done": f.done.load(Relaxed), "all": f.all.load(Relaxed), "found": f.found.load(Relaxed) });
    let (a, g, q) = (app.clone(), f.clone(), query.clone()); let mine = |st: &App, f: &Arc<Find>| lock(&st.text).run.as_ref().is_some_and(|r| Arc::ptr_eq(r, f));
    thread::spawn(move || while mine(&a.state::<App>(), &g) { let _ = a.emit("text", show(&g, &q, true)); thread::sleep(Duration::from_millis(400)) });
    thread::spawn(move || {
        let st = app.state::<App>(); let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| text::find(l, &query, &st.memo, &f, &|i| { let mut x = lock(&st.text); if x.run.as_ref().is_some_and(|r| Arc::ptr_eq(r, &f)) && x.hits.len() < 20_000 { x.hits.push(i) } })));
        { let mut x = lock(&st.text); if !x.run.as_ref().is_some_and(|r| Arc::ptr_eq(r, &f)) { return } x.run = None } let _ = app.emit("text", show(&f, &query, false));
    });
    Ok(())
}
#[tauri::command(async)]
fn text_stop(st: State<App>) { if let Some(f) = &lock(&st.text).run { f.stop.store(true, Relaxed) } }

/* 정리 도우미 */
#[tauri::command(async)]
fn clean_list(st: State<App>) -> Res<Value> {
    let _com = sys::Com::new(); let now = bin::now();
    // 목록을 붙잡은 채 디스크를 읽지 않도록 후보만 먼저 꺼냅니다.
    let (hollow, pick) = { let x = lock(&st.index); let x = x.as_ref().ok_or("noindex")?; (x.hollow(), clean::pool(x)) };
    let g = lock(&st.queue.guard).clone(); let (links, setups) = clean::files(pick, now); let ok = |l: Vec<clean::Found>| l.into_iter().filter(|f| !g.blocks(&f.path)).collect::<Vec<_>>();
    Ok(json!({ "empty": ok(clean::empties(hollow)), "broken": ok(links), "setup": ok(setups) }))
}
#[tauri::command(async)]
fn clean_go(app: AppHandle, kind: String, paths: Vec<PathBuf>) -> Res<u64> {
    let _com = sys::Com::new(); let items: Vec<_> = paths.into_iter().filter(|p| clean::still(&kind, p)).map(|p| ops::Item { from: p, ..Default::default() }).collect();
    start(&app, Kind::Trash, items)
}
/// 폴더 비교. 멈췄으면 null
#[tauri::command(async)]
fn cmp_go(app: AppHandle, st: State<App>, left: PathBuf, right: PathBuf) -> Res<Option<compare::Found>> {
    let f = Arc::new(Find::default()); if let Some(o) = lock(&st.cmp).replace(f.clone()) { o.stop.store(true, Relaxed) }
    let (g, end) = (f.clone(), Arc::new(AtomicBool::new(false))); let e = end.clone(); thread::spawn(move || while !e.load(Relaxed) { let _ = app.emit("cmp", g.done.load(Relaxed)); thread::sleep(Duration::from_millis(250)) });
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compare::compare(&left, &right, &f))).unwrap_or_else(|_| Err("other".into())); end.store(true, Relaxed); r
}
#[tauri::command(async)]
fn cmp_stop(st: State<App>) { if let Some(f) = &*lock(&st.cmp) { f.stop.store(true, Relaxed) } }
/// 압축 파일에 들어 있는 것
#[tauri::command(async)]
fn zip_list(path: PathBuf) -> Res<Value> { let mut l = archive::list(&path)?; l.retain(|x| !x.dir); Ok(json!({ "n": l.len(), "size": l.iter().map(|x| x.size).sum::<u64>(), "rows": l.iter().take(500).map(|x| json!({ "name": x.name, "size": x.size, "kind": entry::kind(&x.name) })).collect::<Vec<_>>() })) }
#[tauri::command(async)]
fn pdf_info(paths: Vec<PathBuf>) -> Vec<Value> { paths.iter().map(|p| match pdf::pages(p) { Ok(n) => json!({ "n": n }), Err(e) => json!({ "err": e }) }).collect() }
/// 음악과 동영상을 변환할 때 쓰는 FFmpeg가 있는지, 내려받는 중인지
#[tauri::command(async)]
fn tool_state(st: State<App>) -> Value { json!({ "ready": convert::tool(&st.dir).is_file(), "run": lock(&st.tool).is_some(), "size": convert::TOOL_SIZE }) }
/// 내려받기가 끝날 때까지 기다립니다.
#[tauri::command(async)]
fn tool_get(app: AppHandle, st: State<App>) -> Res<()> {
    if store::ON { return Err("notool".into()) } let f = Arc::new(Find::default()); { let mut t = lock(&st.tool); if t.is_some() { return Err("busy".into()) } *t = Some(f.clone()) } let mut last = std::time::Instant::now();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| convert::install(&st.dir, convert::TOOL_URL, convert::TOOL_SHA, &mut |n| { if last.elapsed() > Duration::from_millis(200) { last = std::time::Instant::now(); let _ = app.emit("tool", n); } !f.stop.load(Relaxed) }))).unwrap_or_else(|_| Err("other".into())); *lock(&st.tool) = None; r
}
#[tauri::command(async)]
fn tool_stop(st: State<App>) { if let Some(f) = &*lock(&st.tool) { f.stop.store(true, Relaxed) } }
/// 저장소 분석의 폴더 목록
#[tauri::command(async)]
fn usage_dirs(st: State<App>) -> Res<Vec<Value>> { let l = lock(&st.index).as_ref().ok_or("noindex")?.tops(); let t = lock(&st.totals); Ok(l.into_iter().map(|p| { let x = t.get(&*p.to_string_lossy()).copied().unwrap_or_default(); json!({ "path": p, "files": x.files, "size": x.size }) }).collect()) }
/// 보호 목록 화면에 보일 정보. 없는 항목은 gone입니다.
#[tauri::command(async)]
fn about(st: State<App>, paths: Vec<PathBuf>) -> Vec<Value> {
    let t = lock(&st.totals);
    paths.iter().map(|p| match entry::one(p) { Some(e) => { let x = t.get(&*p.to_string_lossy()); json!({ "path": p, "name": e.name, "dir": e.dir, "made": entry::when(e.created), "mod": entry::when(e.modified), "size": if e.dir { x.map(|x| x.size) } else { Some(e.size) }, "files": x.map(|x| x.files), "online": e.flags & entry::ONLINE != 0, "kind": if e.dir { "folder" } else { entry::kind(&e.name) }, "typ": sys::type_name(&if e.dir { "/".into() } else { entry::ext(&e.name) }) }) } None => json!({ "path": p, "name": p.file_name().unwrap_or(p.as_os_str()).to_string_lossy(), "gone": true, "kind": "file", "typ": "" }) }).collect()
}
/// 보호 항목을 고르는 창에 보일 폴더 내용
#[tauri::command(async)]
fn names(path: PathBuf, hidden: bool) -> Res<Vec<Value>> { let mut v = entry::list(&path, hidden).map_err(why)?; v.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase())); Ok(v.into_iter().take(2000).map(|e| json!({ "path": path.join(&e.name), "kind": if e.dir { "folder" } else { entry::kind(&e.name) }, "dir": e.dir, "size": e.size, "name": e.name })).collect()) }
/// 옮기거나 지울 수 없는 항목
#[tauri::command(async)]
fn blocked(st: State<App>, paths: Vec<PathBuf>) -> Vec<PathBuf> { let g = lock(&st.queue.guard).clone(); paths.into_iter().filter(|p| g.blocks(p)).collect() }
/// 대상 폴더에 이미 있는 이름
#[tauri::command(async)]
fn clashes(paths: Vec<PathBuf>, to: PathBuf) -> Vec<String> { paths.iter().filter(|p| p.parent() != Some(&*to)).filter_map(|p| p.file_name()).filter(|n| to.join(n).symlink_metadata().is_ok()).map(|n| n.to_string_lossy().into_owned()).collect() }
/// 클립보드는 창이 있는 쪽에서 다룹니다.
#[tauri::command]
fn clip_set(paths: Vec<PathBuf>, cut: bool) -> Res<()> { sys::clip_set(&paths, cut) }
#[tauri::command]
fn clip_get() -> Option<(Vec<PathBuf>, bool)> { sys::clip_get() }

#[tauri::command(async)]
fn quit(app: AppHandle) { leave(&app) }
/// 하던 작업은 파일 하나를 마치거나 되돌린 자리에서 멈추고 끝냅니다. 그 전에 꺼져도 다음 실행 때 정리합니다.
fn leave(app: &AppHandle) { tidy_up(app); app.exit(0) }
fn tidy_up(app: &AppHandle) {
    let st = app.state::<App>(); st.queue.cancel_all(); for _ in 0..60 { if st.queue.live() == 0 { break } thread::sleep(Duration::from_millis(50)) }
    keep_index(&st); app.state::<auto::Robot>().bye()
}
#[tauri::command]
fn tray_text(app: AppHandle, open: String, quit: String) -> Res<()> { tray_menu(&app, &open, &quit).map_err(|e| e.to_string()) }
fn tray_menu(app: &AppHandle, open: &str, quit: &str) -> tauri::Result<()> {
    let m = Menu::with_items(app, &[&MenuItem::with_id(app, "open", open, true, None::<&str>)?, &MenuItem::with_id(app, "quit", quit, true, None::<&str>)?])?;
    if let Some(t) = app.tray_by_id("tray") { t.set_menu(Some(m))? }
    Ok(())
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); return }
    // 작은 화면에서는 화면 밖으로 나가지 않는 크기로 엽니다.
    let (w, h) = app.primary_monitor().ok().flatten().map(|m| { let a = m.work_area().size.to_logical::<f64>(m.scale_factor()); (a.width.min(1360.0), a.height.min(880.0)) }).unwrap_or((1360.0, 880.0));
    web::window(app, "main", "index.html", move |b| b.inner_size(w, h).min_inner_size(720.0, 480.0).disable_drag_drop_handler(), |_w| { #[cfg(windows)] if let Ok(h) = _w.hwnd() { sys::window_icon(h.0 as isize) } });
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes(); let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() { if b[i] == b'%' { o.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?); i += 3 } else { o.push(b[i]); i += 1 } }
    String::from_utf8(o).ok()
}
/// http://thumb.localhost/크기/경로
fn thumb(uri: &str) -> Option<Vec<u8>> {
    let (size, path) = uri.trim_start_matches('/').split_once('/')?;
    let path = PathBuf::from(decode(path)?);
    sys::thumbnail(&path, size.parse::<u32>().ok()?.clamp(16, 2048), entry::is_online(&path))
}

fn main() {
    let hidden = std::env::args().any(|a| a == "--hidden"); sys::no_reports();
    if store::ON && tauri::webview_version().is_err() { return web::missing() }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, l, _| if !auto::args(app, &l) { show(app) }))
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(tauri_plugin_window_state::StateFlags::SIZE | tauri_plugin_window_state::StateFlags::POSITION | tauri_plugin_window_state::StateFlags::MAXIMIZED).with_denylist(&["quick"]).build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());
    #[cfg(not(feature = "store"))] let app = app.plugin(tauri_plugin_updater::Builder::new().build());
    app
        .register_asynchronous_uri_scheme_protocol("thumb", |_, req, res| {
            let p = req.uri().path().to_string();
            tauri::async_runtime::spawn_blocking(move || res.respond(match thumb(&p) {
                Some(b) => Response::builder().header("Content-Type", "image/png").header("Cache-Control", "max-age=600").body(b).unwrap(),
                None => Response::builder().status(404).body(vec![]).unwrap(),
            }));
        })
        .invoke_handler(tauri::generate_handler![drive::overview, drive::disks, drive::disk_told, drive::usage_log, drive::usage_save, about::net_list, about::net_clear, about::web_open, about::pc_info, update::news_check, more::lost, more::relink, more::before, more::backup_make, more::backup_list, more::backup_look, more::backup_take, update::news_get, update::news_open, update::news_skip, update::up_start, update::up_stop, update::up_go, more::using, more::use_ask, more::cloud_set, auto::auto_get, auto::auto_put, auto::auto_do, auto::auto_run, auto::plan_look, auto::rule_look, auto::opened, auto::snaps, auto::snap_do, auto::paths_look, auto::hot_set, auto::quick_show, auto::quick, auto::quick_go, auto::shell_take, auto::menu_set, auto::boot_get, auto::boot_set, tool_state, tool_get, tool_stop, cmp_go, cmp_stop, zip_list, pdf_info, text_find, text_stop, clean_list, clean_go, dup_find, dup_stop, dup_list, dup_info, dup_trash, boot, load_index, drives, subdirs, open, rows, keys, details, total, sizes, run_file, save, scan_start, scan_pause, scan_stop, quit, tray_text, job_add, job_undo, job_do, logs, logs_clear, log_steps, bin_list, prot_set, about, names, blocked, clashes, clip_set, clip_get, fav_set, fav_groups, tag_set, rename_plan, rename_go, usage_dirs])
        .setup(move |app| {
            let h = app.handle(); let dir = app.path().app_local_data_dir()?;
            let set = settings::load(&dir.join("settings.json"));
            let word = |i: usize, d: &str| set["tray_text"][i].as_str().unwrap_or(d).to_string();
            let (o, q) = (word(0, "Filebrook 열기"), word(1, "종료"));
            let history = History::new(dir.join("history")); let cut = history.recover();
            let prot: Vec<PathBuf> = match std::fs::read(dir.join("protect.json")) { Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| { let _ = std::fs::rename(dir.join("protect.json"), dir.join("protect.bad")); vec![] }), Err(_) => vec![] };
            let queue = Arc::new(Queue::new(history, Arc::new(bin::Real))); let (system, fixed) = sys::system_dirs();
            *lock(&queue.guard) = Guard { list: prot.clone(), system, fixed: fixed.into_iter().chain([dir.clone()]).collect(), apart: store::apart() };
            app.manage(Cut(cut.into()));
            let key = auto::key_of(&set); let at = dir.clone();
            app.manage(App { tool: Default::default(), cmp: Default::default(), text: Default::default(), memo: Default::default(), dups: Default::default(), marks: Mutex::new(Marks::load(&dir.join("marks.json"))), queue, prot: Mutex::new(prot), dirty: false.into(), dir, set: Mutex::new(set), now: Default::default(), shots: Default::default(), index: Default::default(), totals: Default::default(), scan: Default::default() });
            TrayIconBuilder::with_id("tray").icon(app.default_window_icon().unwrap().clone()).tooltip("Filebrook").show_menu_on_left_click(false)
                .on_menu_event(|a, e| if e.id.as_ref() == "quit" { let a = a.clone(); thread::spawn(move || leave(&a)); } else { show(a) })
                .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { show(t.app_handle()) })
                .build(app)?;
            tray_menu(h, &o, &q)?;
            auto::start(h, &at); more::start(h); drive::start(h); let hidden = update::start(h) || hidden || (store::booted() && auto::boot_quiet(&at)); let _ = auto::hotkey(h, &key);
            if !auto::args(h, &std::env::args().collect::<Vec<_>>()) && !hidden { show(h) }
            Ok(())
        })
        .on_window_event(|w, e| {
            let st = w.state::<App>();
            // 빠른 검색 창은 다른 곳을 누르면 닫히고, 큰 창이 없으면 파일 목록을 메모리에서 내립니다.
            if w.label() == "quick" { match e { WindowEvent::Focused(false) => { let _ = w.close(); } WindowEvent::Destroyed if w.app_handle().get_webview_window("main").is_none() => { keep_index(&st); *lock(&st.index) = None } _ => {} } return }
            match e {
                WindowEvent::CloseRequested { api, .. } => { let c = lock(&st.set)["close"].as_str().unwrap_or("").to_string(); match c.as_str() { "tray" => {} "quit" if st.queue.live() == 0 => { keep_index(&st); w.state::<auto::Robot>().bye(); w.app_handle().exit(0) } _ => { api.prevent_close(); let _ = w.emit("ask-close", ()); } } }
                // 알림 영역에 남을 때는 화면과 파일 목록을 메모리에서 내립니다.
                WindowEvent::Destroyed => { keep_index(&st); *lock(&st.index) = None; *lock(&st.totals) = HashMap::new(); for n in &st.now { *lock(n) = Now::default() } { let mut x = lock(&st.text); if let Some(f) = &x.run { f.stop.store(true, Relaxed) } *x = Text::default() } st.memo.clear(); *lock(&st.shots) = Shots::default(); }
                _ => {}
            }
        })
        .build(tauri::generate_context!()).expect("Filebrook을 시작하지 못했습니다")
        .run(|_, e| if let tauri::RunEvent::ExitRequested { code: None, api, .. } = e { api.prevent_exit() });
}
