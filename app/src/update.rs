//! 새 버전: 하루에 한 번 번호만 확인하고, "지금 업데이트"를 눌렀을 때만 내려받아 설치합니다.
//! 설치는 Tauri의 공식 업데이트 기능이 하고, 우리 키로 서명한 설치 파일만 실행합니다.
use crate::{auto::Robot, lock, App, Res};
use filebrook_core::{bin::now, net, news, ops, settings, sys};
use serde::Serialize;
use serde_json::{json, Value};
use std::{io::Read, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// phase: 빈 글자(없음), down(내려받는 중), wait(하던 작업을 기다림), ready(화면의 대답을 기다림), go(설치), fail(실패, 까닭은 why)
#[derive(Clone, Default, Serialize)]
struct Step { phase: &'static str, done: u64, all: u64, why: &'static str }
#[derive(Default)]
pub struct News { /** 새 버전의 번호와 페이지 */ new: Mutex<Option<(String, String)>>, step: Mutex<Step>, /** 돌고 있는 업데이트의 멈춤 단추 */ run: Mutex<Arc<AtomicBool>>, /** 화면이 설치해도 된다고 했는지 */ go: AtomicBool, /** 업데이트한 뒤 처음 켜졌으면 잘 됐는지 */ back: Mutex<Option<bool>> }

fn file(app: &AppHandle) -> PathBuf { app.state::<App>().dir.join("news.json") }
fn edit(app: &AppHandle, f: impl FnOnce(&mut Value)) { let p = file(app); let mut v = settings::load(&p); if !v.is_object() { v = json!({}) } f(&mut v); let _ = settings::save(&p, &v); }
pub fn mine(app: &AppHandle) -> String { app.package_info().version.to_string() }
/// 서명을 확인할 공개 키가 들어 있어야 설치할 수 있습니다. 없으면 화면은 다운로드 페이지를 엽니다.
fn can(app: &AppHandle) -> bool { app.config().plugins.0.get("updater").and_then(|c| c["pubkey"].as_str()).is_some_and(|k| !k.is_empty()) }

/* ---------- 새 버전 확인 ---------- */
/// 켤 때 한 번. 창을 열지 않고 있다가 업데이트했으면 true이고, 다시 켤 때도 창을 열지 않습니다.
pub fn start(app: &AppHandle) -> bool {
    app.manage(News::default()); let v = settings::load(&file(app)); load(app, &v); let Some(was) = v["from"].as_str() else { return false };
    *lock(&app.state::<News>().back) = Some(news::newer(&mine(app), was)); let quiet = v["quiet"] == json!(true); edit(app, |v| { v["from"] = Value::Null; v["quiet"] = Value::Null }); quiet
}
pub fn look(app: &AppHandle) {
    if lock(&app.state::<App>().set)["upd"] == json!(false) || now() - settings::load(&file(app))["at"].as_i64().unwrap_or(0) < 86_400_000 { return }
    if ask(app).is_ok() { let _ = app.emit("news", ()); }
}
/// GitHub에 물어보고 적어 둡니다. 공개된 버전이 하나도 없으면 false
fn ask(app: &AppHandle) -> Res<bool> {
    let r = news::latest(news::REPO, &app.state::<App>().dir)?; edit(app, |v| { v["at"] = json!(now()); v["v"] = json!(r.as_ref().map(|r| &r.0)); v["url"] = json!(r.as_ref().map(|r| &r.1)); load(app, v) }); Ok(r.is_some())
}
/// 도구 메뉴의 "업데이트 확인": 하루에 한 번이라는 제한이나 알림 설정과 상관없이 바로 물어봅니다. 새 버전이 있으면 그 번호(v)
#[tauri::command(async)]
pub fn news_check(app: AppHandle) -> Res<Value> { if !ask(&app)? { return Err("none".into()) } let v = lock(&app.state::<News>().new).clone().map(|x| x.0); Ok(json!({ "v": v, "can": can(&app) })) }
fn load(app: &AppHandle, v: &Value) { *lock(&app.state::<News>().new) = match (v["v"].as_str(), v["url"].as_str()) { (Some(a), Some(u)) if news::newer(a, &mine(app)) => Some((a.into(), u.into())), _ => None } }
/// 새 버전이 있으면 그 번호(v). tell은 지금 알릴 차례인지이고, 부르면 알린 것으로 적습니다.
#[tauri::command(async)]
pub fn news_get(app: AppHandle) -> Value {
    let n = app.state::<News>(); let new = lock(&n.new).clone().filter(|_| lock(&app.state::<App>().set)["upd"] != json!(false)).map(|x| x.0); let mut tell = false;
    if let Some(v) = &new { if news::tell(&settings::load(&file(&app)), v, now()) { tell = true; edit(&app, |s| { s["told"] = json!(v); s["told_at"] = json!(now()) }) } }
    let step = lock(&n.step).clone(); let back = lock(&n.back).take(); json!({ "v": new, "tell": tell, "can": can(&app), "step": step, "back": back })
}
#[tauri::command(async)]
pub fn news_open(app: AppHandle) -> Res<()> { let u = lock(&app.state::<News>().new).clone().ok_or("missing")?.1; sys::open(Path::new(&u)) }
/// 이 버전은 다시 알리지 않습니다. 배지는 남습니다.
#[tauri::command(async)]
pub fn news_skip(app: AppHandle) { if let Some((v, _)) = lock(&app.state::<News>().new).clone() { edit(&app, |s| s["skip"] = json!(v)) } }

/* ---------- 지금 업데이트 ---------- */
fn say(app: &AppHandle, s: Step) { *lock(&app.state::<News>().step) = s.clone(); let _ = app.emit("up", s); }
/// 돌고 있는 업데이트가 알리는 것. 그사이 취소를 눌렀으면 알리지 않고 false
fn tell(app: &AppHandle, stop: &AtomicBool, s: Step) -> bool { let n = app.state::<News>(); let _g = lock(&n.run); let go = !stop.load(Relaxed); if go { say(app, s) } go }
fn phase(app: &AppHandle) -> &'static str { lock(&app.state::<News>().step).phase }
#[tauri::command(async)]
pub fn up_start(app: AppHandle) -> Res<()> {
    if !can(&app) { return Err("nokey".into()) } let n = app.state::<News>(); let mut run = lock(&n.run); if !["", "fail"].contains(&phase(&app)) { return Ok(()) }
    let stop = Arc::new(AtomicBool::new(false)); *run = stop.clone(); n.go.store(false, Relaxed); say(&app, Step { phase: "down", ..Default::default() }); let a = app.clone();
    thread::spawn(move || if let Err(why) = update(&a, &stop) { tell(&a, &stop, Step { phase: "fail", why, ..Default::default() }); }); Ok(())
}
#[tauri::command(async)]
pub fn up_stop(app: AppHandle) { let n = app.state::<News>(); let run = lock(&n.run); if phase(&app) != "go" { run.store(true, Relaxed); say(&app, Step::default()) } }
/// 화면이 쉬고 있으니 설치해도 된다는 대답
#[tauri::command(async)]
pub fn up_go(app: AppHandle) { app.state::<News>().go.store(true, Relaxed) }

fn why(e: Error) -> &'static str { match e { Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) | Error::SignedVersionMismatch { .. } | Error::MissingSignedVersion => "sign", _ => "other" } }
/// 받아 오는 일은 net이 하고(그래서 외부 전송 기록에 남습니다), 서명을 확인하고 설치하는 일만 Tauri에 맡깁니다.
fn update(app: &AppHandle, stop: &AtomicBool) -> Result<(), &'static str> {
    let dir = &app.state::<App>().dir; let url = app.config().plugins.0.get("updater").and_then(|c| c["endpoints"][0].as_str()).ok_or("other")?.to_string(); let off = |e: String| if e == "nolog" { "nolog" } else { "net" };
    let info: Value = net::fetch(dir, "update", &url, "application/json", |r, _| serde_json::from_reader(r.take(4 << 20)).map_err(|_| "net".into())).map_err(off)?;
    let left = Arc::new(AtomicBool::new(false)); let (a, l) = (app.clone(), left.clone());
    // 다시 켤 때 처음의 실행 인수(--hidden이나 우클릭 메뉴의 경로)는 넘기지 않습니다. 그래서 다시 켜기(/R)만 직접 적습니다.
    let up = app.updater_builder().restart_after_install(false).installer_arg("/R").on_before_exit(move || { l.store(true, Relaxed); leave(&a) }).build().map_err(why)?.restore_update(info).map_err(why)?.ok_or("other")?;
    let b = net::fetch(dir, "update", up.download_url.as_str(), "application/octet-stream", |r, all| {
        let (mut b, mut part, mut last) = (vec![], vec![0u8; 1 << 16], Instant::now());
        loop { let k = r.read(&mut part).map_err(|_| "net")?; if stop.load(Relaxed) { return Err(ops::STOP.into()) } if k == 0 { return if all.is_none_or(|n| n == b.len() as u64) { Ok(b) } else { Err("net".into()) } } b.extend_from_slice(&part[..k]); if last.elapsed() > Duration::from_millis(200) { last = Instant::now(); tell(app, stop, Step { phase: "down", done: b.len() as u64, all: all.unwrap_or(0), why: "" }); } }
    }).map_err(off)?;
    up.verify(&b).map_err(why)?;
    loop { if stop.load(Relaxed) { return Ok(()) } if let Some(e) = install(app, &up, &b, &left, stop) { return Err(why(e)) } thread::sleep(Duration::from_millis(700)) }
}
/// 파일을 바꾸거나 오래 걸리는 일이 하나도 없고 화면도 쉬고 있을 때만 설치합니다. 설치가 시작되면 돌아오지 않습니다.
fn install(app: &AppHandle, up: &Update, b: &[u8], left: &AtomicBool, stop: &AtomicBool) -> Option<Error> {
    let r = app.state::<Robot>(); let n = app.state::<News>();
    // 잡고 있는 동안에는 예약 작업과 자동 정리가 시작되지 않습니다.
    let hold = r.gate.try_lock(); if hold.is_err() || busy(app) { n.go.store(false, Relaxed); if phase(app) != "wait" { tell(app, stop, Step { phase: "wait", ..Default::default() }); } return None }
    if !app.webview_windows().is_empty() && !n.go.swap(false, Relaxed) { tell(app, stop, Step { phase: "ready", ..Default::default() }); return None }
    if !tell(app, stop, Step { phase: "go", ..Default::default() }) { return None } let e = up.install(b).err()?; if left.load(Relaxed) { app.restart() } Some(e)
}
fn busy(app: &AppHandle) -> bool { let st = app.state::<App>(); st.queue.live() > 0 || lock(&st.scan).is_some() || lock(&st.tool).is_some() || st.dups.iter().any(|d| lock(d).run.is_some()) }
/// 설치 파일을 실행하기 바로 전: 끝낼 때와 똑같이 저장하고, 다시 켜졌을 때 볼 것을 적어 둡니다.
fn leave(app: &AppHandle) {
    let quiet = app.webview_windows().is_empty(); edit(app, |v| { v["from"] = json!(mine(app)); v["quiet"] = json!(quiet) }); let _ = app.save_window_state(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED);
    crate::tidy_up(app); app.cleanup_before_exit(); thread::sleep(Duration::from_millis(100))
}
