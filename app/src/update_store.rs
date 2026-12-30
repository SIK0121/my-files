//! Microsoft Store 버전: 업데이트는 Store가 하므로 새 버전을 확인하거나 내려받는 코드가 들어가지 않습니다. 화면이 부르는 이름만 남깁니다.
use crate::Res;
use serde_json::{json, Value};
use tauri::AppHandle;

pub fn mine(app: &AppHandle) -> String { app.package_info().version.to_string() }
pub fn start(_: &AppHandle) -> bool { false }
pub fn look(_: &AppHandle) {}
#[tauri::command]
pub fn news_check() -> Res<Value> { Err("none".into()) }
#[tauri::command]
pub fn news_get() -> Value { json!({ "v": null, "tell": false, "can": false, "step": { "phase": "" }, "back": null }) }
#[tauri::command]
pub fn news_open() -> Res<()> { Err("missing".into()) }
#[tauri::command]
pub fn news_skip() {}
#[tauri::command]
pub fn up_start() -> Res<()> { Err("nokey".into()) }
#[tauri::command]
pub fn up_stop() {}
#[tauri::command]
pub fn up_go() {}
