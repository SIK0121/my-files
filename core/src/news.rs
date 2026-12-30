//! 새 버전 확인. GitHub의 최신 릴리스 번호만 묻습니다. 내려받기와 설치는 app/src/update.rs가 합니다.
use crate::{net, ops::Res};
use std::{io::Read, path::Path};

/// 공개할 저장소. 바뀌면 여기와 app/tauri.conf.json의 updater 주소를 고칩니다.
pub const REPO: &str = "SIK0121/my-files";
fn parts(v: &str) -> Option<[u64; 3]> { let mut l = v.trim().trim_start_matches(['v', 'V']).split('.'); let mut o = [0; 3]; for x in &mut o { match l.next() { Some(s) => *x = s.parse().ok()?, None => break } } l.next().is_none().then_some(o) }
/// 1.10.0은 1.9.2보다 새것입니다. 시험판(1.0.0-beta)은 알리지 않습니다.
pub fn newer(v: &str, than: &str) -> bool { matches!((parts(v), parts(than)), (Some(a), Some(b)) if a > b) }
/// 이 버전을 지금 알릴지. 무시한 버전은 다시 알리지 않고, 그 밖에는 하루에 한 번입니다.
pub fn tell(s: &serde_json::Value, v: &str, now: i64) -> bool { s["skip"] != v && (s["told"] != v || now - s["told_at"].as_i64().unwrap_or(0) > 20 * 3_600_000) }
/// (버전, 내려받는 페이지). 아직 릴리스가 없으면 None
pub fn latest(repo: &str, dir: &Path) -> Res<Option<(String, String)>> {
    let r = net::fetch(dir, "news", &format!("https://api.github.com/repos/{repo}/releases/latest"), "application/vnd.github+json", |r, _| { let mut s = String::new(); r.take(4 << 20).read_to_string(&mut s).map_err(|_| "net")?; Ok(s) });
    match r { Ok(s) => Ok(read(&s, repo)), Err(e) if e == "none" => Ok(None), Err(e) => Err(e) }
}
pub fn read(s: &str, repo: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(s).ok()?; if v["draft"] == true || v["prerelease"] == true { return None } let n = v["tag_name"].as_str()?; parts(n)?;
    // 주소는 우리 계정의 릴리스 페이지일 때만 엽니다. 저장소 이름이 바뀌면 GitHub가 새 이름의 주소를 주므로 이름은 보지 않습니다.
    let own = format!("https://github.com/{}/", repo.split('/').next()?).to_lowercase();
    let u = v["html_url"].as_str().filter(|u| u.to_lowercase().strip_prefix(&own).and_then(|r| r.split_once('/')).is_some_and(|(_, r)| r.starts_with("releases/")))?; Some((n.trim_start_matches(['v', 'V']).into(), u.into()))
}
