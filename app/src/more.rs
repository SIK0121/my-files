//! 옮겨진 파일 다시 연결, 설정과 태그 백업, 사용 중인 파일, OneDrive 표시
use crate::{auto::Robot, enqueue, lock, App, Res};
use filebrook_core::{backup::{self, Own}, bin::{self, now}, entry, index, links::{self, Links}, marks::Marks, ops::{self, Ask, Kind, Step}, settings, sys};
use serde_json::{json, Value};
use std::{collections::HashSet, path::{Path, PathBuf}, sync::Mutex, thread, time::Duration};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct More { links: Mutex<Links>, /** 다시 연결하거나 가져오기 직전의 상태. 바로 되돌릴 때 씁니다 */ before: Mutex<Option<Own>> }
fn is(a: &Path, b: &Path) -> bool { ops::low(a) == ops::low(b) }

/// 표시를 붙인 모든 것: 즐겨찾기, 태그, 보호, 스냅샷
fn wanted(o: &Own) -> Vec<PathBuf> { let mut seen = HashSet::new(); o.marks.favs.iter().chain(o.marks.tags.iter().map(|t| &t.0)).chain(&o.prot).chain(o.auto.snaps.iter().flat_map(|s| &s.items).map(|i| &i.path)).filter(|p| seen.insert(ops::low(p))).cloned().collect() }
fn own(app: &AppHandle) -> Own { let st = app.state::<App>(); let r = app.state::<Robot>(); let o = Own { set: lock(&st.set).clone(), marks: lock(&st.marks).clone(), prot: lock(&st.prot).clone(), auto: lock(&r.data).clone() }; o }
/// 모두 저장한 다음에 바꿉니다. 하나라도 저장하지 못하면 앞의 것도 되돌립니다.
fn put(app: &AppHandle, o: Own) -> Res<()> {
    let st = app.state::<App>(); let r = app.state::<Robot>(); let was = own(app);
    let save = |o: &Own| -> Res<()> { let e = |e: std::io::Error| ops::why(&e); o.marks.save(&st.dir.join("marks.json")).map_err(e)?; index::write_safely(&st.dir.join("protect.json"), &serde_json::to_vec_pretty(&o.prot).map_err(|e| e.to_string())?).map_err(e)?; settings::save(&st.dir.join("settings.json"), &o.set).map_err(e)?; r.put(o.auto.clone()) };
    if let Err(e) = save(&o) { let _ = save(&was); return Err(e) }
    *lock(&st.marks) = o.marks; lock(&st.queue.guard).list = o.prot.clone(); *lock(&st.prot) = o.prot; *lock(&st.set) = o.set; tell(app); Ok(())
}
fn tell(app: &AppHandle) { let st = app.state::<App>(); let _ = app.emit("marks", &*lock(&st.marks)); let _ = app.emit("prot", &*lock(&st.prot)); let _ = app.emit("auto", ()); }
fn keep(app: &AppHandle) { let st = app.state::<App>(); let o = own(app); let mut l = lock(&app.state::<More>().links).clone(); if l.remember(&wanted(&o)) { let _ = l.save(&st.dir.join("links.json")); *lock(&app.state::<More>().links) = l } }
/// 옮긴 곳을 모든 표시에 적용합니다.
fn follow(o: &mut Own, from: &Path, to: &Path) {
    let s = [Step::Moved { from: from.into(), to: to.into() }]; o.marks.follow(&s); o.auto.follow(&s); let mut p = Marks { favs: std::mem::take(&mut o.prot), ..Default::default() }; p.follow(&s); o.prot = p.favs;
}
/// 번호가 같은 것은 묻지 않고 이어 줍니다. 이어 준 수를 돌려줍니다.
fn heal(app: &AppHandle) -> usize {
    let mut o = own(app); let l = lock(&app.state::<More>().links).clone(); let mut hit = vec![];
    for p in wanted(&o).into_iter().filter(|p| links::gone(p)) { if let Some(to) = l.moved(&p) { hit.push((p, to)) } }
    // 바깥 폴더를 옮겼으면 안의 것도 함께 따라가므로 짧은 것부터 합니다.
    hit.sort_by_key(|h| h.0.components().count()); let n = hit.len(); if n > 0 { for (a, b) in &hit { follow(&mut o, a, b) } if put(app, o).is_ok() { let m = app.state::<More>(); let mut l = lock(&m.links); for (a, b) in hit { l.note(&a, &b, now()) } } }
    keep(app); n
}
/// 찾지 못한 항목과 최근에 이어 준 항목
#[tauri::command(async)]
pub fn lost(app: AppHandle) -> Value {
    heal(&app); let st = app.state::<App>(); let o = own(&app); let l = lock(&app.state::<More>().links).clone(); let gone: Vec<PathBuf> = wanted(&o).into_iter().filter(|p| links::gone(p)).collect();
    let bins = if gone.is_empty() { vec![] } else { bin::list(&st.queue.bins()) }; let x = lock(&st.index);
    let rows: Vec<Value> = gone.iter().map(|p| { let i = l.of(p); let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let hit = x.as_ref().and_then(|x| l.alike(p, x));
        json!({ "path": p, "name": n, "kind": if i.is_some_and(|i| i.dir) { "folder" } else { entry::kind(&n) }, "fav": o.marks.favs.iter().any(|q| is(p, q)), "tags": o.marks.of(p), "prot": o.prot.iter().any(|q| is(p, q)), "snap": o.auto.snaps.iter().any(|s| s.items.iter().any(|i| is(p, &i.path))), "hit": hit.as_ref().map(|h| &h.0), "sure": hit.as_ref().is_some_and(|h| h.1), "bin": bins.iter().find(|b| is(&b.from, p)).map(|b| &b.bin) }) }).collect();
    json!({ "lost": rows, "found": l.found.iter().map(|f| json!({ "from": f.from, "to": f.to, "at": entry::when(f.at) })).collect::<Vec<_>>() })
}
#[derive(serde::Deserialize)]
pub struct Fix { path: PathBuf, how: String, #[serde(default)] to: Option<PathBuf> }
/// how: link(to에 연결), back(휴지통에서 복원), drop(연결 정보 지우기)
#[tauri::command(async)]
pub fn relink(app: AppHandle, items: Vec<Fix>) -> Res<usize> {
    let mut o = own(&app); let was = o.clone(); let (mut back, mut done) = (vec![], vec![]); let mut n = 0;
    for f in &items { match (&*f.how, &f.to) {
        ("link", Some(to)) if entry::one(to).is_some() => { follow(&mut o, &f.path, to); done.push((f.path.clone(), to.clone())); n += 1 } ("back", Some(b)) => { back.push(ops::Item { from: b.clone(), ..Default::default() }); n += 1 }
        ("drop", _) => { o.marks.forget(&f.path); o.prot.retain(|p| !is(p, &f.path)); for s in &mut o.auto.snaps { s.items.retain(|i| !is(&i.path, &f.path)) } o.auto.snaps.retain(|s| !s.items.is_empty()); n += 1 } _ => {}
    } }
    if back.len() < n { put(&app, o)?; *lock(&app.state::<More>().before) = Some(was) } { let m = app.state::<More>(); let mut l = lock(&m.links); for (a, b) in done { l.note(&a, &b, now()) } } if !back.is_empty() { enqueue(&app, Ask::new(Kind::Restore, back))?; } keep(&app); Ok(n)
}
/// 다시 연결하거나 백업을 가져오기 직전으로 되돌립니다.
#[tauri::command(async)]
pub fn before(app: AppHandle) -> Res<()> { let o = lock(&app.state::<More>().before).take().ok_or("missing")?; put(&app, o)?; keep(&app); Ok(()) }

/* 백업 */
fn known() -> Vec<(String, PathBuf)> { sys::known().into_iter().map(|k| (k.0.to_string(), k.1)).collect() }
fn make(app: &AppHandle, dir: &Path, name: &str, parts: &[String]) -> Res<PathBuf> { keep(app); let ids = lock(&app.state::<More>().links).ids.clone(); backup::write(&backup::pack(&own(app), &ids, parts, known(), sys::pc(), now()), dir, name) }
#[tauri::command(async)]
pub fn backup_make(app: AppHandle, to: PathBuf, name: String, parts: Vec<String>) -> Res<PathBuf> { lock(&app.state::<App>().queue.guard).lands(&to.join(&name))?; make(&app, &to, &name, &parts) }
fn head(p: &Path) -> Res<Value> { let b = backup::read(p)?; Ok(json!({ "path": p, "at": entry::when(b.at), "pc": b.pc, "mine": b.pc == sys::pc(), "n": b.counts() })) }
/// 백업을 두던 폴더와 문서 폴더에 있는 백업. 새것이 앞에 옵니다.
#[tauri::command(async)]
pub fn backup_list(app: AppHandle) -> Vec<Value> {
    let st = app.state::<App>(); let mut dirs: Vec<PathBuf> = known().into_iter().filter(|k| k.0 == "documents" || k.0 == "downloads").map(|k| k.1).collect(); if let Some(d) = lock(&st.set)["bkto"].as_str() { dirs.push(d.into()) } dirs.push(st.dir.join("before")); let mut seen = HashSet::new();
    let mut l: Vec<Value> = dirs.iter().filter(|d| seen.insert(ops::low(d))).flat_map(|d| entry::list(d, true).unwrap_or_default().into_iter().filter(|e| !e.dir && e.flags & entry::ONLINE == 0 && entry::ext(&e.name) == backup::EXT).map(|e| d.join(e.name)).collect::<Vec<_>>()).filter_map(|p| head(&p).ok()).collect(); l.sort_by_key(|v| std::cmp::Reverse(v["ms"].as_i64())); l.truncate(50); l
}
#[tauri::command(async)]
pub fn backup_look(path: PathBuf) -> Res<Value> { head(&path) }
/// 가져오기 전에 지금 상태를 한 벌 남겨 둡니다. 그것도 목록에 나오므로 나중에라도 되돌릴 수 있습니다.
#[tauri::command(async)]
pub fn backup_take(app: AppHandle, path: PathBuf, over: bool, name: String) -> Res<()> {
    let p = backup::read(&path)?; let st = app.state::<App>(); let d = st.dir.join("before"); std::fs::create_dir_all(&d).map_err(|e| ops::why(&e))?; make(&app, &d, &name, &["set", "tag", "fav", "prot", "snap", "auto", "bundle"].map(String::from))?;
    let was = own(&app); let mut o = was.clone(); let ids = p.take(&mut o, over, &known(), now()); put(&app, o)?; *lock(&app.state::<More>().before) = Some(was);
    { let m = app.state::<More>(); let mut l = lock(&m.links); for i in ids { if l.of(&i.path).is_none() { l.ids.push(i) } } } heal(&app); Ok(())
}
/// 정해 둔 간격이 지났으면 백업합니다. 가장 최근의 자동 백업 파일을 보고 정하므로 껐다 켜도 이어집니다.
fn auto_backup(app: &AppHandle) {
    let c = lock(&app.state::<App>().set)["autobk"].clone(); let days = match c["every"].as_str() { Some("day") => 1, Some("week") => 7, Some("month") => 30, _ => return }; let (Some(to), Some(name)) = (c["to"].as_str().map(PathBuf::from), c["name"].as_str()) else { return };
    let parts: Vec<String> = serde_json::from_value(c["parts"].clone()).unwrap_or_default(); let Ok(l) = entry::list(&to, true) else { return }; let old = name.replace("Filebrook", "MyFiles"); let last = l.iter().filter(|e| (e.name.starts_with(name) || e.name.starts_with(&old)) && entry::ext(&e.name) == backup::EXT).map(|e| e.modified).max().unwrap_or(0);
    if !parts.is_empty() && now() - last > days * 86_400_000 - 3_600_000 { let _ = make(app, &to, &format!("{name} {}", filebrook_core::auto::today(now())), &parts); }
}

/* 사용 중인 파일 */
/// 고른 것(폴더는 안의 파일까지)과, 열려 있는 것으로 보이는 파일 가운데 실제로 붙잡혀 있는 것
#[tauri::command(async)]
pub fn using(paths: Vec<PathBuf>) -> Value {
    let mut l = vec![]; for p in &paths { match entry::one(p) { Some(e) if e.dir => { let n = std::cell::Cell::new(0); let mut v = vec![]; entry::walk(p, true, true, &|| { n.set(n.get() + 1); n.get() < 3000 }, &mut v); l.extend(v.into_iter().take(5000).map(|(a, e)| a.join(&e.name))) } Some(_) => l.push(p.clone()), None => {} } }
    let mine = sys::using(&l); let rest: Vec<PathBuf> = sys::opened().into_iter().filter(|o| !o.dir && !l.iter().any(|p| is(p, &o.path))).map(|o| o.path).collect(); let row = |u: sys::Using| json!({ "path": u.path, "kind": entry::kind(&u.path.to_string_lossy()), "pid": u.pid, "app": u.app, "at": entry::when(u.at) });
    json!({ "n": l.len(), "mine": mine.into_iter().map(row).collect::<Vec<_>>(), "rest": sys::using(&rest).into_iter().map(row).collect::<Vec<_>>() })
}
#[tauri::command(async)]
pub fn use_ask(pid: u32, path: PathBuf, close: bool) -> Res<()> { sys::ask_window(pid, &path, close) }

/* OneDrive */
/// 폴더는 안의 것까지 바꿉니다. 바꾼 파일의 수
#[tauri::command(async)]
pub fn cloud_set(paths: Vec<PathBuf>, keep: bool) -> Res<usize> {
    let roots = sys::cloud_roots(); let mut n = 0; let mut bad = None;
    for p in paths.into_iter().filter(|p| roots.iter().any(|r| ops::low(p).starts_with(ops::low(r)))) {
        let Some(e) = entry::one(&p) else { continue }; let mut l = vec![(p.clone(), !e.dir)]; if e.dir { let mut dirs = vec![p]; while let Some(d) = dirs.pop() { for e in entry::list(&d, true).unwrap_or_default() { let q = d.join(&e.name); if e.dir && e.flags & entry::LINK == 0 { dirs.push(q.clone()) } l.push((q, !e.dir)) } } }
        for (q, file) in l { match sys::pin(&q, keep) { Ok(()) => n += file as usize, Err(w) => bad = Some(w) } }
    }
    match bad { Some(w) if n == 0 => Err(w), _ => Ok(n) }
}

/// 켠 뒤 조금 있다가, 그리고 한 시간마다: 옮겨진 파일 잇기, 자동 백업, 새 버전 확인
pub fn start(app: &AppHandle) {
    let dir = app.state::<App>().dir.clone(); app.manage(More { links: Mutex::new(Links::load(&dir.join("links.json"))), ..Default::default() });
    let a = app.clone(); thread::spawn(move || { thread::sleep(Duration::from_secs(8)); loop { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { { let r = a.state::<Robot>(); let _hold = lock(&r.gate); heal(&a); auto_backup(&a) } crate::update::look(&a) })); thread::sleep(Duration::from_secs(3600)) } });
}
