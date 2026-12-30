//! 인터넷 연결: 무엇이 실려 가는지, 빠짐없이 적히는지
use filebrook_core::{net, news};
use std::{fs, io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::Path, sync::mpsc, thread};

/// 받은 요청을 글자 그대로 돌려주는 작은 서버. answer는 주소마다 줄 대답
fn server(answer: impl Fn(&str, &str) -> String + Send + 'static) -> (String, mpsc::Receiver<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = format!("http://{}", l.local_addr().unwrap()); let (tx, rx) = mpsc::channel(); let me = at.clone();
    thread::spawn(move || for s in l.incoming() { let mut s = s.unwrap(); let mut r = BufReader::new(s.try_clone().unwrap()); let mut q = String::new(); loop { let n = q.len(); if r.read_line(&mut q).unwrap() == 0 || q[n..] == *"\r\n" { break } } let p = q.split(' ').nth(1).unwrap_or("").to_string(); let _ = tx.send(q); let _ = s.write_all(answer(&me, &p).as_bytes()); });
    (at, rx)
}
fn reply(code: &str, more: &str, body: &str) -> String { format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n{more}\r\n{body}", body.len()) }
fn text(r: &mut dyn Read, _: Option<u64>) -> Result<String, String> { let mut s = String::new(); r.read_to_string(&mut s).map_err(|_| "net")?; Ok(s) }

#[test]
fn sends_only_what_it_says_and_notes_every_hop() {
    let d = tempfile::tempdir().unwrap(); let d = d.path();
    let (at, rx) = server(|me, p| match p { "/a" => reply("302 Found", "Location: /b?token=1\r\n", ""), "/b?token=1" => reply("301 Moved", &format!("Location: {me}/c\r\n"), ""), "/c" => reply("200 OK", "", "내용"), "/loop" => reply("302 Found", "Location: /loop\r\n", ""), "/busy" => reply("429 Too Many Requests", "", ""), "/bad" => reply("500 Oops", "", ""), _ => reply("404 Not Found", "", "") });
    assert_eq!(net::fetch(d, "news", &format!("{at}/a"), "x/y", text).unwrap(), "내용");
    // 요청에 실린 줄은 이것이 전부입니다.
    let q = rx.recv().unwrap(); let mut l: Vec<String> = q.trim().lines().map(|x| x.to_lowercase()).collect(); let first = l.remove(0); l.sort(); assert_eq!(first, "get /a http/1.1"); assert_eq!(l, ["accept: x/y".to_string(), format!("host: {}", &at[7..]), "user-agent: filebrook".into()]);
    let c = &net::list(d)[0]; assert_eq!(c.to, [format!("{at}/a"), format!("{at}/b"), format!("{at}/c")]); assert_eq!((&*c.why, &*c.end, c.got), ("news", "ok", 6)); assert_eq!(c.sent, ["ip", "url", "name", "accept"]);
    for (p, e) in [("/no", "none"), ("/busy", "limit"), ("/bad", "server"), ("/loop", "server")] { assert_eq!(net::fetch(d, "tool", &format!("{at}{p}"), "*/*", text), Err(e.into())); assert_eq!(net::list(d)[0].end, e) }
    // 연결이 안 된 것과 도중에 멈춘 것도 적힙니다.
    assert_eq!(net::fetch(d, "update", "http://127.0.0.1:1/x", "*/*", text), Err("net".into())); assert_eq!(net::list(d)[0].end, "net");
    assert_eq!(net::fetch(d, "tool", &format!("{at}/c"), "*/*", |_, _| Err::<(), _>("stop".into())), Err("stop".into())); let l = net::list(d); assert_eq!((l.len(), &*l[0].end), (7, "stop")); assert!(l.windows(2).all(|w| w[0].id > w[1].id));
    // 프로그램이 갑자기 꺼져도 연결한 사실은 남습니다.
    let d2 = d.join("b"); fs::create_dir(&d2).unwrap(); let f = d2.join("net.jsonl"); let _ = net::fetch(&d2, "news", &format!("{at}/c"), "*/*", |_, _| { assert_eq!(net::list(&d2)[0].end, ""); Ok(()) });
    fs::OpenOptions::new().append(true).open(&f).unwrap().write_all(b"{\"id\":9,\"to\":[\"").unwrap(); assert_eq!(net::list(&d2).len(), 1);
    net::clear(d).unwrap(); assert!(net::list(d).is_empty()); net::clear(d).unwrap();
}
#[test]
fn no_note_no_connection() {
    let d = tempfile::tempdir().unwrap(); let (at, rx) = server(|_, _| reply("200 OK", "", "")); fs::create_dir(d.path().join("net.jsonl")).unwrap();
    assert_eq!(net::fetch(d.path(), "news", &at, "*/*", text), Err("nolog".into())); assert!(rx.try_recv().is_err());
}
#[test]
fn keeps_the_newest() {
    let d = tempfile::tempdir().unwrap(); let line = |i: i64| format!("{{\"id\":{i},\"why\":\"news\",\"to\":[\"https://example.com/{}\"],\"end\":\"ok\"}}\n", "x".repeat(900)); fs::write(d.path().join("net.jsonl"), (1..=1500).map(line).collect::<String>()).unwrap();
    let _ = net::fetch(d.path(), "news", "http://127.0.0.1:1/", "*/*", text); let l = net::list(d.path()); assert_eq!(l.len(), 500); assert_eq!((&*l[0].end, l[1].id), ("net", 1500)); assert!(fs::metadata(d.path().join("net.jsonl")).unwrap().len() < 1 << 20);
}
/// 다른 곳에서 따로 연결하는 코드가 생기면 여기서 멈춥니다.
#[test]
fn one_way_out() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(); let mut n = 0;
    for d in ["core/src", "app/src"] { for f in fs::read_dir(root.join(d)).unwrap().flatten() { let s = fs::read_to_string(f.path()).unwrap(); n += 1; if f.file_name() == "net.rs" { continue }
        for w in ["ureq", "reqwest", "TcpStream", "UdpSocket", "std::net", ".check()", ".download(", "download_and_install", "WinHttp", "InternetOpen", "URLDownload"] { assert!(!s.contains(w), "{}: {w}", f.path().display()) } } }
    assert!(n > 25); let c = fs::read_to_string(root.join("app/tauri.conf.json")).unwrap(); assert!(c.contains("default-src 'self'") && c.contains("connect-src 'self' ipc: http://ipc.localhost\""));
}
#[test]
fn asks_github() { if std::env::var_os("NET").is_none() { return } let d = tempfile::tempdir().unwrap(); let ask = |r: &str| news::latest(r, d.path());
    // 시험용 컴퓨터는 다른 사람과 주소를 함께 써서 GitHub이 잠시 막을 때가 있습니다.
    match ask("tauri-apps/nsis-tauri-utils") { Err(e) if e == "limit" => return, r => { println!("{:?}", r.unwrap()); let c = &net::list(d.path())[0]; assert!(c.end == "ok" && c.got > 100, "{c:?}") } } let r = ask("SIK0121/none"); assert!(r == Ok(None) || r == Err("limit".into()), "{r:?}"); println!("{:?}", net::list(d.path())) }
