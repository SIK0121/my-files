//! 파일 작업 시험. 모두 임시 폴더 안에서만 합니다.
use filebrook_core::{bin::{self, Folder}, history::{History, Journal, Summary}, jobs::{Ctl, Queue}, ops::*};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::{mpsc, Arc}, time::Duration};

/// Wine은 대문자와 소문자만 바꾸는 이름 바꾸기를 하지 못합니다. 실제 Windows에서 확인할 것.
fn wine() -> bool { std::env::var_os("WINEPREFIX").is_some() }
struct Box_ { d: tempfile::TempDir, guard: Guard }
type Tree = BTreeMap<String, String>;
impl Box_ {
    fn new() -> Self { let d = tempfile::tempdir().unwrap(); fs::create_dir(d.path().join("a")).unwrap(); fs::create_dir(d.path().join("b")).unwrap(); Box_ { d, guard: Guard::default() } }
    fn p(&self, s: &str) -> PathBuf { s.split('/').fold(self.d.path().into(), |p, x| p.join(x)) }
    fn w(&self, s: &str, t: &str) -> PathBuf { let p = self.p(s); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, t).unwrap(); p }
    fn tree(&self, s: &str) -> Tree { tree(&self.p(s)) }
    fn bin(&self) -> Folder { Folder(self.p("bin")) }
    fn run(&self, cross: bool, a: Ask) -> (Vec<Step>, Vec<Fail>, usize) { let (c, b, mut l) = (Ctl::alone(), self.bin(), Journal::none()); let mut r = Run { guard: &self.guard, bin: &b, ctl: &c, log: &mut l, cross, fails: vec![], skipped: 0, keep: None }; assert!(r.go(&a)); let (f, s) = (std::mem::take(&mut r.fails), r.skipped); (l.steps, f, s) }
}
fn tree(at: &Path) -> Tree { fn go(root: &Path, p: &Path, o: &mut Tree) { for d in fs::read_dir(p).unwrap().flatten() { let q = d.path(); let k = q.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"); if q.is_dir() { o.insert(k + "/", String::new()); go(root, &q, o) } else { o.insert(k, fs::read_to_string(&q).unwrap()); } } } let mut o = Tree::new(); if at.exists() { go(at, at, &mut o) } o }
fn t(l: &[(&str, &str)]) -> Tree { l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
fn ask(kind: Kind, items: &[PathBuf], to: Option<PathBuf>, name: &str, clash: Clash) -> Ask { Ask { kind, items: items.iter().map(|p| Item { from: p.clone(), to: None, ..Default::default() }).collect(), to, name: name.into(), clash, steps: vec![], of: None, base: None, parts: vec![], conv: None, make: false, auto: None } }
fn back(steps: Vec<Step>) -> Ask { Ask { steps, ..ask(Kind::Undo, &[], None, "", Clash::Both) } }
fn whys(f: &[Fail]) -> Vec<&str> { f.iter().map(|f| f.why.as_str()).collect() }

/// Store 버전: Windows가 전용 위치로 돌리는 폴더 바로 아래에는 만들지 않고, 원래 있던 폴더 안에서는 그대로 합니다.
#[test]
fn nothing_new_where_windows_hides_it() {
    for cross in [false, true] {
        let mut x = Box_::new(); let f = x.w("a/f.txt", "새것"); let d = x.w("a/폴더/1.txt", "하나").parent().unwrap().to_path_buf(); x.w("L/f.txt", "앞것"); x.w("L/있던 곳/2.txt", "둘"); x.w("L/Microsoft/있던 곳/3.txt", "셋"); x.w("L/숨은 곳/4.txt", "넷"); x.w("숨김/숨은 곳/4.txt", "넷");
        let (gone, bin) = { let g = x.w("L/버린 것.txt", "버림"); let (s, f, _) = x.run(cross, ask(Kind::Trash, &[g], None, "", Clash::Both)); assert!(f.is_empty()); let Step::Trashed { bin, .. } = s[0].clone() else { panic!() }; (s, bin) };
        x.guard.apart = vec![(x.p("L"), x.p("숨김")), (x.p("L/Microsoft"), x.p("숨김/Microsoft"))]; let (l, a) = (x.tree("L"), x.tree("a"));
        for k in [Kind::Move, Kind::Copy] { for c in [Clash::Both, Clash::Over] { for to in ["L", "L/Microsoft", "L/숨은 곳"] { let (_, w, _) = x.run(cross, ask(k, &[f.clone(), d.clone()], Some(x.p(to)), "", c)); assert_eq!(whys(&w), ["appdata"; 2], "{k:?} {c:?} {to}") } } }
        let mut deep = ask(Kind::Copy, &[f.clone()], Some(x.p("L/새 폴더/속")), "", Clash::Both); deep.make = true;
        for a in [ask(Kind::Mkdir, &[x.p("L")], None, "새 폴더", Clash::Both), ask(Kind::Rename, &[x.p("L/있던 곳")], None, "다른 이름", Clash::Both), names_ask(&[(x.p("L/f.txt"), x.p("L/g.txt"))]), ask(Kind::Dup, &[x.p("L/f.txt")], None, " 복사본", Clash::Both), ask(Kind::Link, &[f.clone()], Some(x.p("L")), "", Clash::Both), ask(Kind::Zip, &[f.clone()], Some(x.p("L")), "z.zip", Clash::Both), ask(Kind::Restore, &[bin], None, "", Clash::Both), back(gone), deep] { let k = a.kind; let (_, w, _) = x.run(cross, a); assert_eq!(whys(&w), ["appdata"], "{k:?}") }
        assert_eq!((x.tree("L"), x.tree("a")), (l, a));
        for to in ["L/있던 곳", "L/Microsoft/있던 곳"] { let (s, w, _) = x.run(cross, ask(Kind::Move, &[f.clone(), d.clone()], Some(x.p(to)), "", Clash::Both)); assert!(w.is_empty(), "{w:?}"); assert!(x.p(to).join("폴더/1.txt").exists()); let (_, w, _) = x.run(cross, back(s)); assert!(w.is_empty(), "{w:?}"); }
        let (_, w, _) = x.run(cross, ask(Kind::Move, &[x.p("L/있던 곳")], Some(x.p("b")), "", Clash::Both)); assert!(w.is_empty(), "{w:?}"); assert!(x.p("b/있던 곳/2.txt").exists());
    }
}

/// 같은 드라이브와 다른 드라이브 모두: 옮기고, 되돌리고, 다시 하면 처음과 같아야 합니다.
#[test]
fn move_undo_redo() {
    for cross in [false, true] {
        let x = Box_::new(); x.w("a/사진/1.jpg", "하나"); x.w("a/사진/깊은/2.jpg", "둘"); fs::create_dir(x.p("a/사진/빈 폴더")).unwrap(); let m = x.w("a/메모.txt", "글"); let was = x.tree("a");
        let old = fs::metadata(&m).unwrap().modified().unwrap();
        let (s, f, _) = x.run(cross, ask(Kind::Move, &[x.p("a/사진"), m], Some(x.p("b")), "", Clash::Both));
        assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("b"), was); assert!(x.tree("a").is_empty()); assert_eq!(fs::metadata(x.p("b/메모.txt")).unwrap().modified().unwrap(), old);
        let (s, f, _) = x.run(cross, back(s)); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("a"), was); assert!(x.tree("b").is_empty(), "{:?}", x.tree("b"));
        let (_, f, _) = x.run(cross, back(s)); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("b"), was); assert!(x.tree("a").is_empty());
    }
}

#[test]
fn clash_never_loses_a_file() {
    for cross in [false, true] { for kind in [Kind::Move, Kind::Copy] {
        let keep = kind == Kind::Copy; let src = |x: &Box_| x.w("a/f.txt", "새것");
        let x = Box_::new(); let p = src(&x); x.w("b/f.txt", "앞것"); let (s, f, _) = x.run(cross, ask(kind, &[p], Some(x.p("b")), "", Clash::Both)); assert!(f.is_empty()); assert_eq!(x.tree("b"), t(&[("f.txt", "앞것"), ("f (2).txt", "새것")])); assert_eq!(x.p("a/f.txt").exists(), keep);
        x.run(cross, back(s)); assert_eq!(x.tree("b"), t(&[("f.txt", "앞것")])); assert_eq!(x.tree("a"), t(&[("f.txt", "새것")]));
        let x = Box_::new(); let p = src(&x); x.w("b/f.txt", "앞것"); let (s, f, _) = x.run(cross, ask(kind, &[p], Some(x.p("b")), "", Clash::Over)); assert!(f.is_empty()); assert_eq!(x.tree("b"), t(&[("f.txt", "새것")])); assert_eq!(bin::list(&[x.p("bin")]).len(), 1);
        let (_, f, _) = x.run(cross, back(s)); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("b"), t(&[("f.txt", "앞것")])); assert_eq!(x.tree("a"), t(&[("f.txt", "새것")]));
        let x = Box_::new(); let p = src(&x); x.w("b/f.txt", "앞것"); let (s, _, n) = x.run(cross, ask(kind, &[p], Some(x.p("b")), "", Clash::Skip)); assert_eq!((s.len(), n), (0, 1)); assert_eq!(x.tree("b"), t(&[("f.txt", "앞것")])); assert!(x.p("a/f.txt").exists());
        // 폴더끼리 겹치면 합칩니다.
        let x = Box_::new(); x.w("a/d/1", "새1"); x.w("a/d/2", "새2"); x.w("b/d/1", "앞1"); x.w("b/d/3", "앞3"); let (s, f, _) = x.run(cross, ask(kind, &[x.p("a/d")], Some(x.p("b")), "", Clash::Over)); assert!(f.is_empty()); assert_eq!(x.tree("b/d"), t(&[("1", "새1"), ("2", "새2"), ("3", "앞3")])); assert_eq!(x.p("a/d").exists(), keep);
        let (_, f, _) = x.run(cross, back(s)); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("b/d"), t(&[("1", "앞1"), ("3", "앞3")])); assert_eq!(x.tree("a/d"), t(&[("1", "새1"), ("2", "새2")]));
        // 파일과 폴더가 겹치면 아무것도 바꾸지 않습니다.
        let x = Box_::new(); let p = src(&x); x.w("b/f.txt/안", "1"); let (_, f, _) = x.run(cross, ask(kind, &[p], Some(x.p("b")), "", Clash::Over)); assert_eq!(whys(&f), ["exists"]); assert!(x.p("a/f.txt").exists() && x.p("b/f.txt/안").exists());
    } }
}

#[test]
fn same_place_and_inside_itself() {
    let x = Box_::new(); let f = x.w("a/f.txt", "1"); x.w("a/d/x", "2");
    // 같은 폴더로 옮기면 그대로, 같은 폴더에 덮어쓰기로 복사해도 원본은 남습니다.
    let (s, e, _) = x.run(false, ask(Kind::Move, &[f.clone()], Some(x.p("a")), "", Clash::Over)); assert!(s.is_empty() && e.is_empty());
    x.run(false, ask(Kind::Copy, &[f.clone()], Some(x.p("a")), "", Clash::Over)); assert_eq!(fs::read_to_string(x.p("a/f (2).txt")).unwrap(), "1"); assert!(f.exists());
    for (k, c) in [(Kind::Move, false), (Kind::Move, true), (Kind::Copy, false)] { fs::create_dir_all(x.p("a/d/안")).unwrap(); let (_, e, _) = x.run(c, ask(k, &[x.p("a/d")], Some(x.p("a/d/안")), "", Clash::Both)); assert_eq!(whys(&e), ["inside"]); let (_, e, _) = x.run(c, ask(k, &[x.p("a/d")], Some(x.p("a/d")), "", Clash::Both)); assert_eq!(whys(&e), ["inside"]); }
    assert_eq!(x.tree("a/d"), t(&[("x", "2"), ("안/", "")]));
    x.run(false, ask(Kind::Dup, &[f.clone(), x.p("a/d")], None, " - 복사본", Clash::Both)); x.run(false, ask(Kind::Dup, &[f], None, " - 복사본", Clash::Both)); assert!(x.p("a/f - 복사본.txt").exists() && x.p("a/f - 복사본 (2).txt").exists() && x.p("a/d - 복사본/x").exists());
}

#[test]
fn rename_folder_and_names() {
    let x = Box_::new(); let f = x.w("a/f.txt", "1"); x.w("a/g.txt", "2"); let r = |n: &str| x.run(false, ask(Kind::Rename, &[f.clone()], None, n, Clash::Both));
    assert_eq!(whys(&r("g.txt").1), ["exists"]); for n in ["", "a/b", "a\\b", "CON", "nul.txt", "com1.log", "끝.", "끝 ", "a:b", "a?"] { assert_eq!(whys(&r(n).1), ["badname"], "{n}") } for n in ["console.txt", "com.txt", ".숨김", "a (2).b"] { assert!(good_name(n), "{n}") }
    let (s, e, _) = if wine() { r("에프.txt") } else { r("F.txt") }; assert!(e.is_empty(), "{e:?}"); assert!(wine() || fs::read_dir(x.p("a")).unwrap().flatten().any(|d| d.file_name() == "F.txt")); let (_, e, _) = x.run(false, back(s)); assert!(e.is_empty()); assert!(fs::read_dir(x.p("a")).unwrap().flatten().any(|d| d.file_name() == "f.txt"));
    for _ in 0..2 { x.run(false, ask(Kind::Mkdir, &[x.p("b")], None, "새 폴더", Clash::Both)); } let (s, ..) = x.run(false, ask(Kind::Mkdir, &[x.p("b")], None, "셋째", Clash::Both)); assert_eq!(x.tree("b"), t(&[("새 폴더/", ""), ("새 폴더 (2)/", ""), ("셋째/", "")]));
    // 만든 폴더에 그 뒤에 넣은 파일이 있으면 되돌려도 지우지 않습니다.
    x.w("b/셋째/중요", "!"); x.run(false, back(s)); assert!(x.p("b/셋째/중요").exists());
}

#[test]
fn trash_restore_purge() {
    let x = Box_::new(); x.w("a/d/x.txt", "엑스"); let f = x.w("a/긴 이름.txt", "글"); let was = x.tree("a");
    let (s, e, _) = x.run(false, ask(Kind::Trash, &[x.p("a/d"), f.clone()], None, "", Clash::Both)); assert!(e.is_empty()); assert!(x.tree("a").is_empty());
    let l = bin::list(&[x.p("bin")]); assert_eq!(l.len(), 2); assert!(l.iter().any(|b| b.from == f && !b.dir && b.size == 3 && (bin::now() - b.at).abs() < 60_000));
    fs::remove_dir(x.p("a")).unwrap(); let (s, e, _) = x.run(false, back(s)); assert!(e.is_empty(), "{e:?}"); assert_eq!(x.tree("a"), was); assert!(x.tree("bin").is_empty());
    x.run(false, back(s)); assert!(x.tree("a").is_empty()); x.w("a/긴 이름.txt", "그 사이 새로 만듦");
    let l: Vec<PathBuf> = bin::list(&[x.p("bin")]).into_iter().map(|b| b.bin).collect(); let (_, e, _) = x.run(false, ask(Kind::Restore, &l, None, "", Clash::Both)); assert!(e.is_empty()); assert_eq!(fs::read_to_string(x.p("a/긴 이름 (2).txt")).unwrap(), "글"); assert_eq!(fs::read_to_string(&f).unwrap(), "그 사이 새로 만듦");
    // 휴지통 밖의 경로로는 지울 수 없습니다.
    let (_, e, _) = x.run(false, ask(Kind::Binpurge, &[f.clone(), x.w("a/$Rx", "1")], None, "", Clash::Both)); assert_eq!(whys(&e), ["missing", "missing"]); assert!(f.exists());
    x.run(false, ask(Kind::Trash, &[f.clone()], None, "", Clash::Both)); let l = bin::list(&[x.p("bin")]); x.run(false, ask(Kind::Binpurge, &[l[0].bin.clone()], None, "", Clash::Both)); assert!(x.tree("bin").is_empty());
    fs::write(x.p("bin/$Ibad"), [2, 0, 0]).unwrap(); fs::write(x.p("bin/$Rbad"), "").unwrap(); assert!(bin::list(&[x.p("bin")]).is_empty());
    let (s, e, _) = x.run(false, ask(Kind::Purge, &[x.p("a")], None, "", Clash::Both)); assert!(e.is_empty() && !x.p("a").exists()); assert!(!filebrook_core::history::undoable(Kind::Purge, &s));
}

/// 휴지통을 쓸 수 없으면 지우지 않고 그대로 둡니다.
#[test]
fn no_bin_means_no_delete() {
    struct No; impl bin::Bin for No { fn put(&self, _: &Path) -> Result<PathBuf, String> { Err("nobin".into()) } fn dirs(&self) -> Vec<PathBuf> { vec![] } }
    for (cross, kind) in [(false, Kind::Trash), (false, Kind::Move), (true, Kind::Move), (true, Kind::Copy)] {
        let x = Box_::new(); let f = x.w("a/f", "새것"); x.w("b/f", "앞것"); let (c, mut l) = (Ctl::alone(), Journal::none()); let mut r = Run { guard: &x.guard, bin: &No, ctl: &c, log: &mut l, cross, fails: vec![], skipped: 0, keep: None };
        r.go(&ask(kind, &[f], Some(x.p("b")), "", Clash::Over)); assert_eq!(whys(&r.fails), ["nobin"]); assert_eq!((x.tree("a"), x.tree("b")), (t(&[("f", "새것")]), t(&[("f", "앞것")])));
    }
}

#[test]
fn protected_items_stay() {
    let mut x = Box_::new(); let f = x.w("a/보호/깊은/f", "1"); x.w("a/다른", "2"); x.w("b/다른", "보호한 파일"); x.guard.list = vec![x.p("a/보호"), x.p("b/다른")]; x.guard.fixed = vec![x.p("b")]; let was = x.tree("a");
    for cross in [false, true] { for p in [f.clone(), x.p("a/보호/깊은"), x.p("a/보호"), x.p("a"), x.p("b")] { for a in [ask(Kind::Move, &[p.clone()], Some(x.d.path().into()), "", Clash::Over), ask(Kind::Trash, &[p.clone()], None, "", Clash::Both), ask(Kind::Purge, &[p.clone()], None, "", Clash::Both), ask(Kind::Rename, &[p.clone()], None, "새이름", Clash::Both)] { let (s, e, _) = x.run(cross, a); assert_eq!(whys(&e), ["protected"], "{p:?}"); assert!(s.is_empty()) } } }
    let (_, e, _) = x.run(false, ask(Kind::Move, &[x.p("a/다른")], Some(x.p("b")), "", Clash::Over)); assert_eq!(whys(&e), ["protected"]); assert_eq!(x.tree("a"), was); assert_eq!(x.tree("b"), t(&[("다른", "보호한 파일")]));
    // 복사는 할 수 있고, 비슷한 이름은 막지 않습니다.
    x.run(false, ask(Kind::Copy, &[x.p("a/보호")], Some(x.p("b")), "", Clash::Both)); assert!(x.p("b/보호/깊은/f").exists()); assert!(!x.guard.blocks(&x.p("a/보호2")));
}

#[test]
fn undo_copy_only_takes_what_it_made() {
    let x = Box_::new(); for i in 0..20 { x.w(&format!("a/d/{i}"), "x"); } let (s, ..) = x.run(false, ask(Kind::Copy, &[x.p("a/d")], Some(x.p("b")), "", Clash::Both)); let (_, e, _) = x.run(false, back(s)); assert!(e.is_empty()); assert!(x.tree("b").is_empty()); assert_eq!(bin::list(&[x.p("bin")]).len(), 1);
    let (s, ..) = x.run(false, ask(Kind::Copy, &[x.p("a/d")], Some(x.p("b")), "", Clash::Both)); x.w("b/d/내 파일", "!"); x.run(false, back(s)); assert_eq!(x.tree("b"), t(&[("d/", ""), ("d/내 파일", "!")])); assert_eq!(x.tree("a/d").len(), 20);
}

#[test]
#[cfg(unix)]
fn links_and_locked_files() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let x = Box_::new(); x.w("밖/중요", "!"); fs::create_dir(x.p("a/d")).unwrap(); symlink(x.p("밖"), x.p("a/d/고리")).unwrap(); x.w("a/d/f", "1");
    // 링크가 가리키는 곳의 파일은 건드리지 않습니다.
    let (_, e, _) = x.run(true, ask(Kind::Move, &[x.p("a/d")], Some(x.p("b")), "", Clash::Both)); assert_eq!(whys(&e), ["link"]); assert_eq!(e[0].path, x.p("a/d/고리")); assert!(x.p("b/d/f").exists() && x.p("밖/중요").exists() && x.p("a/d/고리").exists());
    x.run(false, ask(Kind::Purge, &[x.p("a/d")], None, "", Clash::Both)); assert!(!x.p("a/d").exists() && x.p("밖/중요").exists());
    // 읽을 수 없는 파일 하나만 남기고 나머지는 옮깁니다. 나중에 다시 시도하면 마저 옮기고 빈 폴더를 지웁니다.
    x.w("a/e/1", "1"); let bad = x.w("a/e/2", "2"); fs::set_permissions(&bad, fs::Permissions::from_mode(0)).unwrap(); if fs::read(&bad).is_ok() { return } // 관리자 권한에서는 막을 수 없습니다.
    let (_, e, _) = x.run(true, ask(Kind::Move, &[x.p("a/e")], Some(x.p("b")), "", Clash::Both)); assert_eq!(whys(&e), ["denied"]); assert!(x.p("b/e/1").exists() && bad.exists());
}

fn queue(x: &Box_) -> Arc<Queue> { Arc::new(Queue::new(History::new(x.p("기록")), Arc::new(x.bin()))) }
fn go(q: &Arc<Queue>, a: Ask) -> Summary { let (tx, rx) = mpsc::channel(); q.add(a, Box::new(move |s, _| tx.send(s.clone()).unwrap())).unwrap(); rx.recv_timeout(Duration::from_secs(20)).unwrap() }

#[test]
fn queue_undo_redo_retry() {
    let x = Box_::new(); let q = queue(&x); let f = x.w("a/1", "1"); x.w("a/2", "2"); let mv = |n: &str| ask(Kind::Move, &[x.p(n)], Some(x.p("b")), "", Clash::Both);
    assert_eq!(go(&q, mv("a/1")).state, "done"); go(&q, mv("a/2")); assert!(q.last(true).is_none());
    let undo = |redo: bool| q.last(redo).map(|s| go(&q, q.undo_ask(s.id).unwrap()));
    undo(false).unwrap(); assert!(x.p("a/2").exists() && x.p("b/1").exists()); undo(false).unwrap(); assert!(f.exists()); assert!(undo(false).is_none());
    undo(true).unwrap(); assert!(x.p("b/1").exists() && x.p("a/2").exists()); undo(true).unwrap(); assert!(x.p("b/2").exists()); assert!(undo(true).is_none());
    undo(false).unwrap(); assert!(x.p("a/2").exists() && x.p("b/1").exists()); go(&q, ask(Kind::Mkdir, &[x.p("a")], None, "n", Clash::Both)); assert!(undo(true).is_none());
    // 실패한 것만 다시
    let s = go(&q, ask(Kind::Move, &[x.p("a/2"), x.p("a/없음")], Some(x.p("b")), "", Clash::Both)); assert_eq!((s.state.as_str(), s.done, s.bad), ("part", 1, 1)); assert_eq!(q.show().len(), 1);
    x.w("a/없음", "이제 있음"); let a = q.again(s.id).unwrap(); assert_eq!(a.items.len(), 1); assert_eq!(go(&q, a).state, "done"); assert!(x.p("b/없음").exists()); assert!(q.show().is_empty()); assert_eq!(q.live(), 0); assert!(q.history.list().len() > 8);
}

#[test]
fn queue_pause_order_cancel() {
    let x = Box_::new(); let q = queue(&x); q.pause(None, true); let (tx, rx) = mpsc::channel(); let hold = q.guard.lock().unwrap(); // 모두 멈춘 뒤에 시작하도록 붙잡아 둡니다
    let ids: Vec<u64> = (0..3).map(|i| { let f = x.w(&format!("a/{i}"), "x"); let tx = tx.clone(); let id = q.add(ask(Kind::Move, &[f], Some(x.p("b")), "", Clash::Both), Box::new(move |s, _| tx.send((s.id, s.state.clone())).unwrap())).unwrap(); q.pause(Some(id), true); id }).collect(); drop(hold);
    assert!(rx.recv_timeout(Duration::from_millis(80)).is_err()); assert!(x.tree("b").is_empty()); assert!(q.show().iter().all(|s| serde_json::to_value(s).unwrap()["state"] == "pause"));
    q.first(ids[2]); assert_eq!(rx.recv_timeout(Duration::from_secs(9)).unwrap(), (ids[2], "done".into())); q.cancel(ids[0]); assert_eq!(rx.recv_timeout(Duration::from_secs(9)).unwrap(), (ids[0], "cancel".into())); assert!(x.p("a/0").exists());
    q.pause(None, false); assert_eq!(rx.recv_timeout(Duration::from_secs(9)).unwrap(), (ids[1], "done".into())); assert_eq!(q.live(), 0);
}

/// 큰 파일을 복사하다 취소하면 만들던 파일은 없애고 원본은 그대로 둡니다.
#[test]
fn cancel_in_the_middle_of_a_file() {
    if wine() { return } // Wine은 복사 진행 상황을 알려 주지 않습니다.
    let x = Box_::new(); let q = queue(&x); let f = x.p("a/큰 파일"); fs::write(&f, vec![7u8; 300 << 20]).unwrap(); let (tx, rx) = mpsc::channel();
    let id = q.add(ask(Kind::Copy, std::slice::from_ref(&f), Some(x.p("b")), "", Clash::Both), Box::new(move |s, _| tx.send(s.clone()).unwrap())).unwrap();
    while q.show().first().is_some_and(|s| serde_json::to_value(s).unwrap()["bytes"] == 0) { std::thread::sleep(Duration::from_millis(1)) } q.pause(Some(id), true); std::thread::sleep(Duration::from_millis(60)); let at = serde_json::to_value(&q.show()[0]).unwrap(); std::thread::sleep(Duration::from_millis(60)); assert_eq!(serde_json::to_value(&q.show()[0]).unwrap()["bytes"], at["bytes"]);
    q.cancel(id); let s = rx.recv_timeout(Duration::from_secs(20)).unwrap(); assert_eq!((s.state.as_str(), s.can), ("cancel", false)); assert!(fs::read_dir(x.p("b")).unwrap().next().is_none()); assert_eq!(fs::metadata(&f).unwrap().len(), 300 << 20);
}

/* 프로그램이 갑자기 꺼지는 경우: 따로 띄운 프로그램이 옮기는 중에 강제로 끕니다 */
fn body(i: usize) -> String { format!("{i}:").repeat(9000 + i * 40) }
#[test]
#[ignore]
fn child() {
    let d = PathBuf::from(std::env::var_os("MF_CRASH").unwrap()); let h = History::new(d.join("기록")); let a = ask(Kind::Move, &[d.join("a")], Some(d.join("b")), "", Clash::Over);
    let s = Summary { id: h.fresh(), kind: a.kind, n: 1, name: "a".into(), to: a.to.clone(), state: "run".into(), done: 0, skipped: 0, bad: 0, fails: vec![], can: false, undone: false, of: None, base: None, auto: None };
    let mut log = h.begin(&s).unwrap(); fs::write(d.join("시작"), "").unwrap(); let (g, b, c) = (Guard::default(), Folder(d.join("bin")), Ctl::alone());
    Run { guard: &g, bin: &b, ctl: &c, log: &mut log, cross: true, fails: vec![], skipped: 0, keep: None }.go(&a); h.end(&Summary { state: "done".into(), can: true, ..s }, log);
}
#[test]
fn killed_while_moving_loses_nothing() {
    let (mut cut, mut undone) = (0, 0);
    for n in 0..40u64 {
        let x = Box_::new(); for i in 0..60 { x.w(&format!("a/{}/{i}", i % 4), &body(i)); } for i in 0..10 { x.w(&format!("b/a/{}/{i}", i % 4), "앞것"); }
        let mut c = std::process::Command::new(std::env::current_exe().unwrap()).args(["child", "--exact", "--ignored"]).env("MF_CRASH", x.d.path()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        while !x.p("시작").exists() { std::thread::sleep(Duration::from_micros(200)) } std::thread::sleep(Duration::from_micros(n * if cfg!(windows) { 9000 } else { 700 })); let _ = c.kill(); c.wait().unwrap();
        // 원본은 옮긴 곳이나 원래 자리에 온전히 있고, 앞에 있던 파일은 그 자리나 휴지통에 있어야 합니다.
        let whole = |x: &Box_, now: &str| { for i in 0..60 { let k = format!("{}/{i}", i % 4); assert!([format!("a/{k}"), format!("b/a/{k}")].iter().any(|p| fs::read_to_string(x.p(p)).is_ok_and(|s| s == body(i))), "{now} {n} {k}") } let binned = bin::list(&[x.p("bin")]); for i in 0..10 { let k = format!("b/a/{}/{i}", i % 4); assert!(fs::read_to_string(x.p(&k)).is_ok_and(|s| s == "앞것") || binned.iter().any(|b| b.from == x.p(&k)), "{now} {n} {k}") } };
        whole(&x, "꺼진 뒤"); let h = History::new(x.p("기록")); let r = h.recover(); cut += r; whole(&x, "정리한 뒤");
        assert!(!x.tree("b").keys().any(|k| k.contains(".part")), "{n}"); let s = &h.list()[0]; assert_ne!(s.state, "run"); assert_eq!(h.recover(), 0);
        if s.can { let (_, f, _) = x.run(true, back(h.steps(s.id))); whole(&x, "되돌린 뒤"); if f.is_empty() { undone += 1; for i in 0..60 { assert_eq!(fs::read_to_string(x.p(&format!("a/{}/{i}", i % 4))).unwrap(), body(i)) } } }
    }
    println!("중단 {cut}번, 되돌리기 {undone}번"); assert!(cut >= 10, "중간에 끊은 적이 {cut}번뿐");
}

#[test]
#[cfg(windows)]
fn windows_only_parts() {
    use filebrook_core::sys; let _c = sys::Com::new(); let x = Box_::new(); let f = x.w("a/가나 다.txt", "1"); let g = x.w("a/b.txt", "2");
    for cut in [true, false] { sys::clip_set(&[f.clone(), g.clone()], cut).unwrap(); assert_eq!(sys::clip_get().unwrap(), (vec![f.clone(), g.clone()], cut)); }
    let (_, e, _) = x.run(false, ask(Kind::Link, &[f.clone()], Some(x.p("b")), " - 바로 가기", Clash::Both)); assert!(e.is_empty(), "{e:?}"); assert!(x.p("b/가나 다.txt - 바로 가기.lnk").exists());
    assert!(sys::same_volume(&f, &g)); let (inner, own) = sys::system_dirs(); assert!(!inner.is_empty() && own.len() > 26); let gd = Guard { list: vec![], system: inner, fixed: own, ..Default::default() }; assert!(gd.blocks(Path::new("c:/windows/System32")) && gd.blocks(Path::new("C:\\")) && !gd.blocks(&f));
    // 만든 날짜도 지켜야 합니다. 읽기 전용 파일도 옮길 수 있습니다.
    let was = fs::metadata(&f).unwrap().created().unwrap(); let mut r = fs::metadata(&f).unwrap().permissions(); r.set_readonly(true); fs::set_permissions(&f, r).unwrap(); std::thread::sleep(Duration::from_millis(50));
    let (_, e, _) = x.run(true, ask(Kind::Move, &[f.clone()], Some(x.p("b")), "", Clash::Both)); assert!(e.is_empty(), "{e:?}"); assert!(!f.exists()); assert_eq!(fs::metadata(x.p("b/가나 다.txt")).unwrap().created().unwrap(), was);
    // 다른 프로그램이 연 파일은 그대로 둡니다.
    use std::os::windows::fs::OpenOptionsExt; let h = fs::OpenOptions::new().read(true).share_mode(0).open(&g).unwrap(); let (_, e, _) = x.run(false, ask(Kind::Move, &[g.clone()], Some(x.p("b")), "", Clash::Both)); assert_eq!(whys(&e), ["inuse"]); if !wine() { assert_eq!(sys::trash(&g), Err("inuse".into())); let d = g.with_file_name("안에 열린 것"); fs::create_dir(&d).unwrap(); fs::write(d.join("속"), "1").unwrap(); let k = fs::OpenOptions::new().read(true).share_mode(0).open(d.join("속")).unwrap(); assert_eq!(sys::trash(&d), Err("inuse".into())); drop(k); assert!(d.join("속").exists()) } drop(h); assert!(g.exists());
}

#[test]
#[cfg(windows)]
fn copy_reports_progress() { if wine() { return } let x = Box_::new(); let f = x.p("a/f"); fs::write(&f, vec![1u8; 40 << 20]).unwrap(); let mut n = vec![]; filebrook_core::sys::copy(&f, &x.p("b/f"), &mut |k| { n.push(k); true }).unwrap(); println!("알림 {}번, 마지막 {:?}", n.len(), n.last()); assert!(n.len() > 5); let r = filebrook_core::sys::copy(&f, &x.p("b/g"), &mut |k| k < 9 << 20); println!("{r:?}"); assert_eq!(why(&r.unwrap_err()), STOP); }

fn names_ask(l: &[(PathBuf, PathBuf)]) -> Ask { Ask { items: l.iter().map(|(a, b)| Item { from: a.clone(), to: Some(b.clone()), ..Default::default() }).collect(), ..ask(Kind::Rename, &[], None, "", Clash::Both) } }
/// 한꺼번에 이름 바꾸기: 한 칸씩 밀기, 서로 바꾸기, 폴더와 그 안의 파일, 되돌리기
#[test]
fn many_names_at_once() {
    let x = Box_::new(); for i in 1..=300 { x.w(&format!("a/{i}.t"), &i.to_string()); } let was = x.tree("a");
    let (s, f, _) = x.run(false, names_ask(&(1..=300).map(|i| (x.p(&format!("a/{i}.t")), x.p(&format!("a/{}.t", i + 1)))).collect::<Vec<_>>())); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("a")["301.t"], "300"); assert_eq!(x.tree("a").len(), 300); assert!(!x.p("a/1.t").exists());
    let (_, f, _) = x.run(false, back(s)); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("a"), was);
    // 세 개가 맞물린 고리
    let x = Box_::new(); for n in ["1", "2", "3"] { x.w(&format!("a/{n}"), n); } let was = x.tree("a"); let p = |n: &str| x.p(&format!("a/{n}"));
    let (s, f, _) = x.run(false, names_ask(&[(p("1"), p("2")), (p("2"), p("3")), (p("3"), p("1"))])); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("a"), t(&[("1", "3"), ("2", "1"), ("3", "2")]));
    let (_, f, _) = x.run(false, back(s)); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("a"), was);
    // 이미 다른 파일이 있으면 그 하나만 실패하고 덮어쓰지 않습니다.
    x.w("a/x", "x"); let (_, f, _) = x.run(false, names_ask(&[(p("1"), p("x")), (p("2"), p("y")), (p("3"), x.p("b/3"))])); let mut w = whys(&f); w.sort(); assert_eq!(w, ["badname", "exists"]); assert_eq!(x.tree("a"), t(&[("1", "1"), ("3", "3"), ("x", "x"), ("y", "2")]));
    let x = Box_::new(); let f1 = x.w("a/d/f", "1"); let (_, f, _) = x.run(false, names_ask(&[(x.p("a/d"), x.p("a/e")), (f1, x.p("a/d/g"))])); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("a"), t(&[("e/", ""), ("e/g", "1")]));
}

/// 즐겨찾기와 태그는 옮긴 곳을 따라가고, 되돌리면 함께 돌아옵니다.
#[test]
fn marks_follow_moves() {
    use filebrook_core::marks::{Group, Marks};
    for cross in [false, true] {
        let x = Box_::new(); let f = x.w("a/사진/깊은/1.jpg", "1"); let d = x.p("a/사진"); x.w("b/사진/있던 것", "0");
        let mut m = Marks::default(); m.fav(&[f.clone(), d.clone()], true); m.fav(&[f.clone()], true); m.tag(&[d.clone()], &["여행".into()], &[], None); m.group(vec![Group { name: "묶음".into(), hot: true, items: vec![f.clone(), d.clone()], ..Default::default() }]); let was = m.clone(); assert_eq!(m.favs.len(), 2);
        let (s, e, _) = x.run(cross, ask(Kind::Move, &[d], Some(x.p("b")), "", Clash::Both)); assert!(e.is_empty()); assert!(m.follow(&s));
        assert_eq!(m.favs, [x.p("b/사진 (2)/깊은/1.jpg"), x.p("b/사진 (2)")]); assert_eq!(m.find(&["여행".into()], true), [x.p("b/사진 (2)")]); assert!(m.favs.iter().all(|p| p.exists())); assert_eq!(m.groups[0].items, m.favs);
        let (s, e, _) = x.run(cross, back(s)); assert!(e.is_empty(), "{e:?}"); m.follow(&s); assert_eq!(m, was);
        m.tag(&[], &[], &[], Some(vec![])); assert!(m.tags.is_empty());
    }
}

/// 중복 지우기: 남길 파일이 똑같을 때만 휴지통으로 보냅니다.
#[test]
fn trash_only_true_twins() {
    let x = Box_::new(); let (a, b, c) = (x.w("a/1", "같음"), x.w("a/2", "같음"), x.w("a/3", "다름")); let go = |p: &PathBuf, t: PathBuf| { let mut q = ask(Kind::Trash, &[p.clone()], None, "", Clash::Both); q.items[0].twin = Some(t); x.run(false, q).1 };
    assert_eq!(whys(&go(&c, a.clone())), ["differs"]); assert_eq!(whys(&go(&a, a.clone())), ["differs"]); assert_eq!(whys(&go(&a, x.p("a/없음"))), ["differs"]);
    fs::hard_link(&a, x.p("a/링크")).unwrap(); assert_eq!(whys(&go(&a, x.p("a/링크"))), ["differs"]); assert_eq!(x.tree("a").len(), 4);
    assert!(go(&b, a.clone()).is_empty()); assert!(a.exists() && !b.exists()); let e = go(&a, b); assert_eq!(whys(&e), ["differs"]); assert!(a.exists(), "하나 남은 파일은 지우지 않음"); assert!(e[0].twin.is_some());
}
