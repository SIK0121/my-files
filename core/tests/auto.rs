//! 예약, 자동 정리 규칙, 작업 묶음 시험. 모두 임시 폴더 안에서만 합니다.
use chrono::{Local, NaiveDateTime, TimeZone};
use filebrook_core::{auto::*, bin::{self, Bin, Folder}, entry, history::{History, Summary}, jobs::Queue, marks::Marks, ops::*};
use std::{collections::BTreeSet, fs, path::{Path, PathBuf}, sync::{mpsc, Arc, Mutex}, time::{Duration, SystemTime}};

struct X { d: tempfile::TempDir, q: Arc<Queue>, marks: Mutex<Marks>, guard: Guard }
fn day(n: u64) -> SystemTime { SystemTime::now() - Duration::from_secs(n * 86400 + 3600) }
impl X {
    fn new() -> X { let d = tempfile::tempdir().unwrap(); for n in ["받은 것", "사진", "백업"] { fs::create_dir(d.path().join(n)).unwrap() } let q = Arc::new(Queue::new(History::new(d.path().join("기록")), Arc::new(Folder(d.path().join("bin"))))); X { d, q, marks: Default::default(), guard: Guard::default() } }
    fn p(&self, s: &str) -> PathBuf { s.split('/').fold(self.d.path().into(), |p, x| p.join(x)) }
    fn w(&self, s: &str, t: impl AsRef<[u8]>, old: u64) -> PathBuf { let p = self.p(s); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, t).unwrap(); fs::OpenOptions::new().write(true).open(&p).unwrap().set_times(fs::FileTimes::new().set_modified(day(old))).unwrap(); p }
    fn ls(&self, s: &str) -> Vec<String> { fn go(r: &Path, d: &Path, o: &mut BTreeSet<String>) { for x in fs::read_dir(d).unwrap().flatten() { let p = x.path(); if p.is_dir() { go(r, &p, o) } else { o.insert(p.strip_prefix(r).unwrap().to_string_lossy().replace('\\', "/")); } } } let mut o = BTreeSet::new(); go(&self.p(s), &self.p(s), &mut o); o.into_iter().collect() }
    fn send(&self, a: Ask) -> Result<(Summary, Vec<Step>), String> { let (tx, rx) = mpsc::channel(); self.q.add(a, Box::new(move |s, l| tx.send((s.clone(), l.to_vec())).unwrap()))?; rx.recv_timeout(Duration::from_secs(30)).map_err(|e| e.to_string()) }
    fn env<T>(&self, f: impl FnOnce(&Env) -> T) -> T { f(&Env { guard: self.guard.clone(), tool: PathBuf::new(), send: &|a| self.send(a), tag: &|l, t| self.marks.lock().unwrap().tag(l, &[t.into()], &[], None), tags: &|p| self.marks.lock().unwrap().of(p).to_vec() }) }
    fn plan(&self, act: &str, to: &str) -> Plan { Plan { id: 1, on: true, name: "예약".into(), act: act.into(), from: self.p("받은 것"), sub: true, to: if to.is_empty() { PathBuf::new() } else { self.p(to) }, ..Default::default() } }
    fn go(&self, p: &Plan) -> Last { self.env(|v| run_plan(p, &[], v, bin::now())) }
    fn undo(&self) { let s = self.q.last(false).unwrap(); let a = self.q.undo_ask(s.id).unwrap(); let (s, _) = self.send(a).unwrap(); assert_eq!(s.state, "done", "{:?}", s.fails) }
}
fn c(k: &str, v: &str) -> Cond { Cond { k: k.into(), v: v.into() } }
fn at(s: &str) -> NaiveDateTime { NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap() }

#[test]
fn next_times() {
    let w = |rep: &str, md: &str, wd: &[u32], date: &str| When { rep: rep.into(), md: md.into(), wd: wd.into(), date: date.into(), time: "22:00".into(), skip: false };
    let n = |w: When, now: &str| w.next(at(now)).map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default(); let m = "2026-12-28 18:00"; // 월요일
    assert_eq!(n(w("day", "", &[], ""), m), "2026-12-28 22:00"); assert_eq!(n(w("day", "", &[], ""), "2026-12-28 22:00"), "2026-12-29 22:00");
    assert_eq!(n(w("week", "", &[1], ""), m), "2026-12-28 22:00"); assert_eq!(n(w("week", "", &[0, 3], ""), m), "2026-12-30 22:00"); assert_eq!(n(w("week", "", &[], ""), m), "");
    assert_eq!(n(w("month", "last", &[], ""), m), "2026-12-31 22:00"); assert_eq!(n(w("month", "last", &[], ""), "2027-02-01 00:00"), "2027-02-28 22:00"); assert_eq!(n(w("month", "28", &[], ""), "2026-12-28 23:00"), "2027-01-28 22:00");
    assert_eq!(n(w("once", "", &[], "2026-12-28"), m), "2026-12-28 22:00"); assert_eq!(n(w("once", "", &[], "2026-12-27"), m), ""); assert_eq!(n(When { time: "25:99".into(), ..w("day", "", &[], "") }, m), "");
}
#[test]
fn ticks() {
    let t = |s: &str| Local.from_local_datetime(&at(s)).unwrap().timestamp_millis(); let mut a = Auto::default(); let w = When { rep: "day".into(), time: "22:00".into(), ..Default::default() };
    a.plans = vec![Plan { id: 1, on: true, when: w.clone(), ..Default::default() }, Plan { id: 2, on: true, when: When { skip: true, ..w.clone() }, ..Default::default() }, Plan { id: 3, on: true, when: When { rep: "once".into(), date: "2026-12-28".into(), ..w.clone() }, ..Default::default() }, Plan { id: 4, on: false, when: w, ..Default::default() }];
    a.rules = vec![Tidy { id: 9, on: true, day: "2026-12-28".into(), ..Default::default() }, Tidy { id: 8, on: true, now: true, ..Default::default() }];
    assert_eq!(a.tick(t("2026-12-28 18:00")), (vec![], true)); assert_eq!(a.plans[0].due, t("2026-12-28 22:00")); assert_eq!(a.tick(t("2026-12-28 21:59")), (vec![], false)); assert!(a.rest(t("2026-12-28 21:59")).as_secs() <= 30);
    let mut b = a.clone(); assert_eq!(b.tick(t("2026-12-28 22:00")).0, [Work::Plan(1), Work::Plan(2), Work::Plan(3)]); assert!(!b.plans[2].on && b.plans[0].on); assert_eq!(b.plans[0].due, t("2026-12-29 22:00")); assert_eq!(b.tick(t("2026-12-28 22:01")).0, []);
    // 사흘 꺼져 있었으면 한 번만 하고, 건너뛰기로 한 것은 하지 않습니다.
    assert_eq!(a.tick(t("2026-12-31 09:00")).0, [Work::Plan(1), Work::Plan(3), Work::Rules(vec![9], None)]); assert_eq!(a.plans[1].due, t("2026-12-31 22:00"));
}
#[test]
fn plans() {
    let mut x = X::new(); x.w("받은 것/오래된.txt", "1", 40); x.w("받은 것/안/오래된 사진.jpg", "2", 40); x.w("받은 것/새것.txt", "3", 1); let keep = x.w("받은 것/보호.txt", "4", 90); x.w("받은 것/받는 중.crdownload", "5", 90); x.guard.list.push(keep);
    let mut p = Plan { days: 30, ..x.plan("trash", "") }; let l = x.go(&p); assert_eq!((l.n, l.bad), (2, 0)); assert_eq!(x.ls("받은 것"), ["받는 중.crdownload", "보호.txt", "새것.txt"]); assert_eq!(Folder(x.p("bin")).dirs().len(), 1); assert_eq!(x.q.history.list()[0].auto.as_deref(), Some("예약"));
    x.undo(); assert_eq!(x.ls("받은 것").len(), 5); p.sub = false; p.kind = "image".into(); assert_eq!(x.go(&p).n, 0);
    // 복사: 폴더 모양 그대로, 이미 같은 파일은 두고, 바뀐 것은 앞의 것을 휴지통으로
    let p = x.plan("copy", "백업"); assert_eq!(x.go(&p).n, 4); assert_eq!(x.ls("백업"), ["보호.txt", "새것.txt", "안/오래된 사진.jpg", "오래된.txt"]); assert_eq!(x.go(&p).n, 0); x.w("받은 것/새것.txt", "고침", 0); assert_eq!(x.go(&p).n, 1); assert_eq!(fs::read_to_string(x.p("백업/새것.txt")).unwrap(), "고침"); x.undo(); assert_eq!(fs::read_to_string(x.p("백업/새것.txt")).unwrap(), "3");
    // 살펴보는 폴더 안으로 옮기기: 두 번째에는 할 일이 없습니다
    fs::create_dir(x.p("받은 것/모음")).unwrap(); let p = x.plan("move", "받은 것/모음"); assert_eq!(x.go(&p).n, 3); assert_eq!(x.go(&p).n, 0); assert_eq!(x.ls("받은 것/모음").len(), 3);
    assert_eq!(x.go(&x.plan("copy", "없음")).why, "missing"); assert_eq!(x.go(&Plan { from: x.p("없음"), ..x.plan("trash", "") }).why, "missing"); assert_eq!(x.go(&Plan { from: PathBuf::new(), ..x.plan("trash", "") }).why, "missing");
    assert_eq!(x.go(&Plan { fmt: "mp3".into(), from: x.p("백업"), ..x.plan("convert", "") }).n, 0);
}
#[test]
fn syncs() {
    let x = X::new(); x.w("받은 것/왼쪽.txt", "1", 1); x.w("백업/오른쪽.txt", "1", 1); x.w("받은 것/둘.txt", "옛", 9); x.w("백업/둘.txt", "새것", 1);
    let p = x.plan("sync", "백업"); assert_eq!(x.go(&Plan { both: true, ..p.clone() }).n, 3); assert_eq!(x.ls("받은 것"), x.ls("백업")); assert_eq!(fs::read_to_string(x.p("받은 것/둘.txt")).unwrap(), "새것"); assert_eq!(x.go(&p).n, 0); x.undo(); assert_eq!(x.ls("백업"), ["둘.txt", "오른쪽.txt"]);
    assert_eq!(x.go(&p).n, 2); assert_eq!(fs::read_to_string(x.p("백업/둘.txt")).unwrap(), "옛"); assert_eq!(x.go(&Plan { to: x.p("받은 것"), ..p }).why, "samedir");
}
#[test]
fn rules() {
    let x = X::new(); let r = |id: u64, cond: Vec<Cond>, act: &str, to: &str| Tidy { id, on: true, name: format!("규칙 {id}"), from: x.p("받은 것"), all: true, cond, act: act.into(), to: if to.is_empty() { PathBuf::new() } else { x.p(to) }, tag: "영수증".into(), names: [("image".into(), "사진들".into())].into(), ..Default::default() };
    let go = |l: &[Tidy], ids: &[u64], only: Option<&[PathBuf]>| x.env(|v| run_rules(l, ids, only, true, v, bin::now())).into_iter().map(|(i, l)| (i, l.n, l.why)).collect::<Vec<_>>();
    x.w("받은 것/스크린샷 1.png", "1", 1); x.w("받은 것/그림.JPG", "2", 1); x.w("받은 것/영수증.pdf", "3", 1); x.w("받은 것/안/속.png", "4", 1); x.w("사진/그림.JPG", "다른 것", 1);
    let l = [r(1, vec![c("name", "스크린샷"), c("ext", "png, .jpg")], "trash", ""), Tidy { into: "kind".into(), ..r(2, vec![c("kind", "image")], "move", "사진") }, r(3, vec![c("name", "영수증"), c("big", "0")], "tag", "")];
    // 위의 규칙이 먼저입니다. 1번을 돌리지 않아도 켜져 있으면 1번의 파일은 건드리지 않습니다.
    assert_eq!(go(&l, &[2, 3], None), [(2, 1, String::new()), (3, 1, String::new())]); assert_eq!(x.ls("사진"), ["그림.JPG", "사진들/그림.JPG"]); assert_eq!(x.marks.lock().unwrap().of(&x.p("받은 것/영수증.pdf")), ["영수증"]); assert_eq!(go(&l, &[2, 3], None), [(2, 0, String::new()), (3, 0, String::new())]);
    x.undo(); assert_eq!(x.ls("사진"), ["그림.JPG"]); assert!(!x.p("사진/사진들").exists()); assert_eq!(go(&l, &[1], Some(&[x.p("받은 것/그림.JPG")])), [(1, 0, String::new())]); assert_eq!(go(&l, &[1], Some(&[x.p("받은 것/스크린샷 1.png")])), [(1, 1, String::new())]);
    // 연도-월로 나누기, 하위 폴더까지. 같은 폴더 안에서 나눠도 되풀이하지 않습니다.
    let m = [Tidy { sub: true, into: "ym".into(), ..r(4, vec![c("kind", "image"), c("kind", "pdf")], "move", "받은 것") }].map(|r| Tidy { all: false, ..r }); assert_eq!(go(&m, &[4], None)[0].1, 3); assert_eq!(go(&m, &[4], None)[0].1, 0); let ym = &entry::when(entry::one(&x.p("받은 것")).unwrap().created - 86_400_000)[..7].to_string(); assert_eq!(x.ls("받은 것")[0], format!("{ym}/그림.JPG"));
    // 복사: 같은 이름의 다른 파일은 번호를 붙이고, 다음 날 또 복사하지 않습니다.
    x.w("받은 것/그림.JPG", "2", 1); let k = [r(5, vec![c("ext", "jpg")], "copy", "사진")]; assert_eq!(go(&k, &[5], None)[0].1, 1); assert_eq!(x.ls("사진"), ["그림 (2).JPG", "그림.JPG"]); assert_eq!(go(&k, &[5], None)[0].1, 0);
    assert_eq!(go(&[r(6, vec![], "trash", "")], &[6], None)[0].1, 0); assert_eq!(go(&[r(7, vec![c("ext", "")], "trash", "")], &[7], None)[0].1, 0); assert_eq!(go(&[r(7, vec![c("kind", "image")], "move", "없음")], &[7], None)[0].2, "missing");
}
fn pic(p: &Path, w: u32, h: u32) { fs::create_dir_all(p.parent().unwrap()).unwrap(); image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 90])).save(p).unwrap() }
#[test]
fn bundles() {
    let x = X::new(); pic(&x.p("받은 것/큰 것.jpg"), 2400, 1200); pic(&x.p("받은 것/작은 것.png"), 300, 200); x.w("받은 것/메모.txt", "글", 1); x.w("받은 것/망가짐.png", "엉망", 1);
    let l: Vec<PathBuf> = ["큰 것.jpg", "작은 것.png", "메모.txt", "망가짐.png"].iter().map(|n| x.p("받은 것").join(n)).collect();
    let b = Bundle { id: 1, name: "정리".into(), steps: vec![c("prefix", "제주_"), c("date", "mod"), c("resize", "1280"), c("convert", "jpg"), c("tag", "여행"), c("copy", &x.p("백업").to_string_lossy()), c("move", &x.p("사진").to_string_lossy()), c("zip", "묶음")] };
    let r = x.env(|v| run_bundle(&b, l, v, bin::now())); let d = |n: u64| entry::when(bin::now() - n as i64 * 86_400_000 - if n > 0 { 3_600_000 } else { 0 })[..10].to_string(); let mut want = vec![format!("{}_제주_큰 것.jpg", d(0)), format!("{}_제주_작은 것.jpg", d(0)), format!("{}_제주_메모.txt", d(1)), "묶음.zip".into()]; want.sort();
    assert_eq!((r.n, r.bad), (3, 1), "{r:?}"); assert_eq!(x.ls("사진"), want); assert_eq!(x.ls("백업").len(), 3); assert_eq!(x.ls("받은 것"), [format!("{}_제주_망가짐.png", d(1))]);
    let big = x.p("사진").join(&format!("{}_제주_큰 것.jpg", d(0))); assert_eq!(imagesize::size(&big).unwrap().width, 1280); assert_eq!(x.marks.lock().unwrap().tags.len(), 3); let n = x.q.history.list(); assert!(n.iter().all(|s| s.auto.as_deref() == Some("정리")));
    while x.q.last(false).is_some() { x.undo() } assert_eq!(x.ls("받은 것"), ["망가짐.png", "메모.txt", "작은 것.png", "큰 것.jpg"]); assert_eq!(imagesize::size(x.p("받은 것/큰 것.jpg")).unwrap().width, 2400); assert!(x.ls("사진").is_empty() && x.ls("백업").is_empty());
}
#[test]
fn follows_and_saves() {
    let x = X::new(); let mut a = Auto { plans: vec![x.plan("copy", "백업")], bundles: vec![Bundle { id: 1, name: "b".into(), steps: vec![c("move", &x.p("백업").to_string_lossy()), c("zip", "z")] }], snaps: vec![Snap { items: vec![Link { path: x.p("백업/가.txt"), ..Default::default() }], ..Default::default() }], ..Default::default() };
    let s = [Step::Moved { from: x.p("백업"), to: x.p("보관") }]; assert!(a.follow(&s)); assert!(!a.follow(&s)); assert_eq!((&a.plans[0].to, &a.plans[0].from, &a.snaps[0].items[0].path), (&x.p("보관"), &x.p("받은 것"), &x.p("보관/가.txt"))); assert_eq!(a.bundles[0].steps[0].v, x.p("보관").to_string_lossy());
    let f = x.p("auto.json"); a.save(&f).unwrap(); let b = Auto::load(&f); assert_eq!(b.plans[0].to, x.p("보관")); fs::write(&f, r#"{"plans":3}"#).unwrap(); assert!(Auto::load(&f).plans.is_empty()); assert!(x.p("auto.bad").exists()); assert!(Auto::load(&x.p("없음.json")).rules.is_empty());
}
