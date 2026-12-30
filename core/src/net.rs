//! 인터넷 연결. 프로그램이 밖으로 보내는 요청은 모두 여기를 거치고, 연결하기 전에 먼저 적습니다. 기록은 이 PC에만 둡니다.
//! 적을 수 없으면 연결하지 않습니다. 새로운 연결을 더할 때도 fetch만 씁니다(core/tests/net.rs가 확인합니다).
use crate::{bin::now, index::write_safely, jobs::lock, ops::Res};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io::{Read, Write}, path::Path, sync::Mutex, time::Duration};

/// 요청에 실리는 프로그램 이름. 버전이나 PC에 관한 것은 넣지 않습니다.
const NAME: &str = "Filebrook";
/// 상대에게 전달되는 것: IP 주소(모든 연결에 따릅니다), 요청한 주소, 프로그램 이름, 받고 싶은 형식
const SENT: [&str; 4] = ["ip", "url", "name", "accept"];
/// 남겨 두는 연결의 수
const KEEP: usize = 500;

/// 연결 하나. 같은 id로 다시 적으면 나중 것이 맞습니다.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Call {
    /// 연결을 시작한 때(밀리초). 겹치지 않으므로 번호로도 씁니다.
    pub id: i64, /** news(새 버전 확인), update(업데이트 받기), tool(FFmpeg 받기) */ pub why: String,
    /// 연결한 주소. 다른 곳으로 넘겨주면 그곳도 차례로 적습니다. 물음표 뒤는 뺍니다.
    pub to: Vec<String>, pub sent: Vec<String>, /** ok 또는 안 된 까닭. 비면 끝나지 않은 것 */ pub end: String, /** 받은 크기 */ pub got: u64,
}
static LAST: Mutex<i64> = Mutex::new(0);
fn file(dir: &Path) -> std::path::PathBuf { dir.join("net.jsonl") }
fn note(dir: &Path, c: &Call) -> Res<()> {
    let _g = lock(&LAST); let mut b = serde_json::to_vec(c).map_err(|_| "nolog")?; b.push(b'\n');
    fs::OpenOptions::new().create(true).append(true).open(file(dir)).and_then(|mut f| { f.write_all(&b)?; f.sync_data() }).map_err(|_| "nolog".into())
}
/// 새것이 앞에 옵니다.
pub fn list(dir: &Path) -> Vec<Call> {
    let mut m: HashMap<i64, Call> = HashMap::new(); for l in fs::read_to_string(file(dir)).unwrap_or_default().lines() { if let Ok(c) = serde_json::from_str::<Call>(l) { m.insert(c.id, c); } }
    let mut l: Vec<Call> = m.into_values().collect(); l.sort_by_key(|c| std::cmp::Reverse(c.id)); l.truncate(KEEP); l
}
pub fn clear(dir: &Path) -> Res<()> { let _g = lock(&LAST); let f = file(dir); if f.exists() { fs::remove_file(f).map_err(|e| crate::ops::why(&e))? } Ok(()) }
/// 오래된 기록을 덜어 냅니다.
fn trim(dir: &Path) {
    let _g = lock(&LAST); if fs::metadata(file(dir)).map_or(0, |m| m.len()) < 1 << 20 { return }
    let b: String = list(dir).iter().rev().filter_map(|c| serde_json::to_string(c).ok()).map(|s| s + "\n").collect(); let _ = write_safely(&file(dir), b.as_bytes());
}

struct Counted<'a, R> { r: R, n: &'a mut u64 }
impl<R: Read> Read for Counted<'_, R> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = self.r.read(b)?; *self.n += n as u64; Ok(n) } }

/// 주소 하나를 받아 옵니다. read에는 내용과 크기(알 수 있으면)를 줍니다.
/// 안 되면 none(없는 주소), limit(잠시 막힘), server(상대의 오류), net(연결 안 됨), nolog(적을 수 없음) 또는 read가 돌려준 까닭
pub fn fetch<T>(dir: &Path, why: &str, url: &str, accept: &str, read: impl FnOnce(&mut dyn Read, Option<u64>) -> Res<T>) -> Res<T> {
    trim(dir); let id = { let mut l = lock(&LAST); *l = now().max(*l + 1); *l };
    let mut c = Call { id, why: why.into(), sent: SENT.map(Into::into).into(), ..Default::default() };
    let r = go(dir, &mut c, url, accept, read); c.end = match &r { Ok(_) => "ok".into(), Err(e) => e.clone() }; if !c.to.is_empty() { let _ = note(dir, &c); } r
}
fn go<T>(dir: &Path, c: &mut Call, url: &str, accept: &str, read: impl FnOnce(&mut dyn Read, Option<u64>) -> Res<T>) -> Res<T> {
    use ureq::{tls::{RootCerts, TlsConfig, TlsProvider}, Agent, Error::StatusCode};
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    // 넘겨주는 주소를 저절로 따라가지 않고, 하나씩 적은 다음에 연결합니다.
    let a: Agent = Agent::config_builder().tls_config(tls).max_redirects(0).timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(60))).timeout_recv_body(Some(Duration::from_secs(3600))).build().into(); let mut url = url.to_string();
    for _ in 0..6 {
        c.to.push(url.split(['?', '#']).next().unwrap_or("").into()); note(dir, c)?;
        let r = a.get(&url).header("User-Agent", NAME).header("Accept", accept).call().map_err(|e| match e { StatusCode(404) => "none", StatusCode(403 | 429) => "limit", StatusCode(_) => "server", _ => "net" })?;
        let head = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).map(String::from);
        if !r.status().is_redirection() { let all = head("content-length").and_then(|v| v.parse().ok()); return read(&mut Counted { r: r.into_body().into_reader(), n: &mut c.got }, all) }
        // 암호화한 연결에서 암호화하지 않은 연결로는 넘어가지 않습니다.
        let to = head("location").ok_or("server")?; url = if let Some(p) = to.strip_prefix('/') { let at = url.find("://").map_or(0, |i| i + 3); format!("{}/{p}", &url[..url[at..].find('/').map_or(url.len(), |i| at + i)]) } else { to }; if !url.starts_with("https://") && c.to[0].starts_with("https://") { return Err("server".into()) }
    }
    Err("server".into())
}
