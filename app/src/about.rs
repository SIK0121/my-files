//! 정보 창과 외부 전송 기록
use crate::{App, Res};
use filebrook_core::{net::{self, Call}, news, sys};
use serde_json::{json, Value};
use std::path::Path;
use tauri::{AppHandle, State};

#[tauri::command(async)]
pub fn net_list(st: State<App>) -> Vec<Call> { net::list(&st.dir) }
#[tauri::command(async)]
pub fn net_clear(st: State<App>) -> Res<()> { net::clear(&st.dir) }
/// 정해진 페이지만 브라우저로 엽니다. 주소에 아무것도 덧붙이지 않습니다.
#[tauri::command(async)]
pub fn web_open(what: String) -> Res<()> { let at = match &*what { "repo" => "", "issue" => "/issues/new", _ => return Err("other".into()) }; sys::open(Path::new(&format!("https://github.com/{}{at}", news::REPO))) }
/// 오류를 제보할 때 붙여 넣을 것. 사용자 이름이나 파일 경로는 넣지 않습니다.
#[tauri::command(async)]
pub fn pc_info(app: AppHandle) -> Value {
    let screens: Vec<Value> = app.available_monitors().unwrap_or_default().iter().map(|m| json!([m.size().width, m.size().height, (m.scale_factor() * 100.0).round()])).collect();
    json!({ "windows": sys::version(), "web": tauri::webview_version().unwrap_or_default(), "screens": screens })
}
