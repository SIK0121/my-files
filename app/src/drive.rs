//! 개요 탭: 드라이브의 파일 구성과 상태, 사용량 기록. 하루에 한 번 사용량을 적고, 드라이브 상태가 나빠지면 창에 알립니다.
use crate::{lock, App, Res};
use filebrook_core::{bin::now, health::{rank, Health}, index::Index, settings, sys, usage::{self, Kinds, Usage}};
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, sync::Mutex, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager, State};

/// told: 드라이브마다 이미 알린 상태. 더 나빠졌을 때만 다시 알립니다.
pub struct Drives { usage: Mutex<Usage>, told: Mutex<HashMap<String, String>> }
fn at(app: &AppHandle, f: &str) -> PathBuf { app.state::<App>().dir.join(f) }

pub fn start(app: &AppHandle) {
    app.manage(Drives { usage: Mutex::new(Usage::load(&at(app, "usage.json"))), told: Mutex::new(settings::read(&at(app, "disks.json"))) });
    let a = app.clone(); thread::spawn(move || { let mut seen: Option<Instant> = None; thread::sleep(Duration::from_secs(20)); loop {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let l = sys::drives(); if !lock(&a.state::<Drives>().usage).done(&l, now()) { note(&a, HashMap::new()) }
            if a.get_webview_window("main").is_some() && seen.is_none_or(|t| t.elapsed() > Duration::from_secs(6 * 3600)) { seen = Some(Instant::now()); let v = read(&a); if v.values().any(|h| h["tell"] == true) { let _ = a.emit("disks", v); } }
        })); thread::sleep(Duration::from_secs(300))
    } });
}
fn note(app: &AppHandle, mut kinds: HashMap<String, Kinds>) { let d = app.state::<Drives>(); let mut u = lock(&d.usage); u.note(&sys::drives(), &mut kinds, now()); let _ = u.save(&at(app, "usage.json")); }
/// 스캔이 끝날 때마다 그날의 유형별 용량을 함께 적습니다.
pub fn scanned(app: &AppHandle, x: &Index) { note(app, x.overview(&sys::drives(), now()).into_iter().map(|s| (s.id, s.kinds)).collect()) }

fn read(app: &AppHandle) -> serde_json::Map<String, Value> {
    let l = sys::disks(); let d = app.state::<Drives>(); let mut told = lock(&d.told); let was = told.clone();
    // 드라이브를 바꾸거나 고쳐서 나아졌으면, 다시 나빠질 때 알리도록 낮춥니다.
    for (id, h) in &l { if h.level != "none" && told.get(id).is_some_and(|t| rank(t) > rank(h.level)) { told.insert(id.clone(), h.level.into()); } } if *told != was { let _ = settings::save(&at(app, "disks.json"), &*told); }
    let tell = |id: &str, h: &Health| rank(h.level) > told.get(id).map_or(0, |t| rank(t)); l.iter().map(|(id, h)| { let mut v = json!(h); v["tell"] = json!(tell(id, h)); (id.clone(), v) }).collect()
}
#[tauri::command(async)]
pub fn disks(app: AppHandle) -> serde_json::Map<String, Value> { read(&app) }
/// 알림을 닫았거나 눌러 보았습니다.
#[tauri::command(async)]
pub fn disk_told(app: AppHandle, d: State<Drives>, id: String, level: String) { let mut t = lock(&d.told); t.insert(id, level); let _ = settings::save(&at(&app, "disks.json"), &*t); }
#[tauri::command(async)]
pub fn overview(st: State<App>) -> Res<Value> { Ok(json!(lock(&st.index).as_ref().ok_or("noindex")?.overview(&sys::drives(), now()))) }
#[tauri::command(async)]
pub fn usage_log(app: AppHandle, d: State<Drives>, id: String) -> Value { note(&app, HashMap::new()); json!(lock(&d.usage).0.get(&id)) }
#[tauri::command(async)]
pub fn usage_save(st: State<App>, to: PathBuf, name: String, rows: Vec<Vec<String>>) -> Res<PathBuf> { lock(&st.queue.guard).lands(&to.join(&name))?; usage::csv(&to, &name, &rows) }
