//! 폴더 비교, 압축, PDF 시험. 모두 임시 폴더 안에서만 합니다.
use filebrook_core::{archive, bin::{self, Folder}, compare::{compare, Found, OLD}, dupes::Find, history::Journal, jobs::Ctl, ops::*, pdf};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed, time::{Duration, SystemTime}};

type Tree = BTreeMap<String, Vec<u8>>;
struct Box_ { d: tempfile::TempDir, guard: Guard }
struct No; impl bin::Bin for No { fn put(&self, _: &Path) -> Result<PathBuf, String> { Err("nobin".into()) } fn dirs(&self) -> Vec<PathBuf> { vec![] } }
impl Box_ {
    fn new() -> Self { let d = tempfile::tempdir().unwrap(); for x in ["a", "b"] { fs::create_dir(d.path().join(x)).unwrap() } Box_ { d, guard: Guard::default() } }
    fn p(&self, s: &str) -> PathBuf { s.split('/').fold(self.d.path().into(), |p, x| p.join(x)) }
    fn w(&self, s: &str, t: impl AsRef<[u8]>, days: u64) -> PathBuf { let p = self.p(s); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, t).unwrap(); fs::OpenOptions::new().write(true).open(&p).unwrap().set_times(fs::FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + days * 86400))).unwrap(); p }
    fn tree(&self, s: &str) -> Tree { let mut o = Tree::new(); fn go(r: &Path, p: &Path, o: &mut Tree) { for d in fs::read_dir(p).unwrap().flatten() { let q = d.path(); let k = q.strip_prefix(r).unwrap().to_string_lossy().replace('\\', "/"); if q.is_dir() { o.insert(k + "/", vec![]); go(r, &q, o) } else { o.insert(k, fs::read(&q).unwrap()); } } } if self.p(s).exists() { go(&self.p(s), &self.p(s), &mut o) } o }
    fn with(&self, b: &dyn bin::Bin, c: &Ctl, a: &Ask) -> (bool, Vec<Step>, Vec<Fail>) { let mut l = Journal::none(); let mut r = Run { guard: &self.guard, bin: b, ctl: c, log: &mut l, cross: false, fails: vec![], skipped: 0, keep: None }; let ok = r.go(a); let f = std::mem::take(&mut r.fails); (ok, l.steps, f) }
    fn run(&self, a: &Ask) -> (Vec<Step>, Vec<Fail>) { let (ok, s, f) = self.with(&Folder(self.p("bin")), &Ctl::alone(), a); assert!(ok); (s, f) }
    fn undo(&self, steps: Vec<Step>) { let (_, f) = self.run(&Ask { steps, ..ask(Kind::Undo, vec![], None, "") }); assert!(f.is_empty(), "{f:?}") }
    fn cmp(&self) -> Found { compare(&self.p("a"), &self.p("b"), &Find::default()).unwrap().unwrap() }
    fn st(&self) -> Vec<(String, &'static str)> { self.cmp().rows.into_iter().map(|r| (r.rel.to_string_lossy().replace('\\', "/"), r.st)).collect() }
    /// 화면이 하는 것과 같이, 왼쪽에만 있거나 다른 파일을 오른쪽으로
    fn sync(&self) -> Ask { let items = self.cmp().rows.into_iter().filter(|r| matches!(r.st, "left" | "diff")).map(|r| Item { from: self.p("a").join(&r.rel), to: Some(self.p("b").join(&r.rel).parent().unwrap().into()), root: Some(self.p("b")), twin: None }).collect(); ask(Kind::Sync, items, Some(self.p("b")), "") }
}
fn ask(kind: Kind, items: Vec<Item>, to: Option<PathBuf>, name: &str) -> Ask { Ask { kind, items, to, name: name.into(), clash: Clash::Both, steps: vec![], of: None, base: None, parts: vec![], conv: None, make: false, auto: None } }
fn it(l: &[PathBuf]) -> Vec<Item> { l.iter().map(|p| Item { from: p.clone(), ..Default::default() }).collect() }
fn file(n: &str) -> PathBuf { Path::new(option_env!("FIX").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files"))).join(n) }
fn whys(f: &[Fail]) -> Vec<&str> { f.iter().map(|f| &*f.why).collect() }

#[test]
fn compares_and_backs_up() {
    let x = Box_::new(); x.w("a/같음.txt", "1", 1); x.w("b/같음.txt", "1", 1); x.w("a/날짜만.txt", "1", 1); x.w("b/날짜만.txt", "1", 9); x.w("a/크기같고다름.txt", "1", 1); x.w("b/크기같고다름.txt", "2", 9);
    x.w("a/깊은/곳/새 파일.txt", "새", 2); x.w("a/고침.txt", "고친 것", 5); x.w("b/고침.txt", "앞", 1); x.w("b/오른쪽만.txt", "r", 1); x.w("a/꼬임", "f", 1); x.w("b/꼬임/안.txt", "d", 1); x.w("a/.myfiles-1.part", "t", 1);
    let want = |l: &[(&str, &'static str)]| { let mut v: Vec<_> = l.iter().map(|(a, b)| (a.to_string(), *b)).collect(); v.sort(); v }; let got = || { let mut v = x.st(); v.sort(); v };
    assert_eq!(got(), want(&[("같음.txt", "same"), ("날짜만.txt", "same"), ("크기같고다름.txt", "diff"), ("깊은/곳/새 파일.txt", "left"), ("고침.txt", "diff"), ("오른쪽만.txt", "right"), ("꼬임", "clash"), ("꼬임/안.txt", "right")]));
    let (a, b) = (x.tree("a"), x.tree("b")); let (s, f) = x.run(&x.sync()); assert!(f.is_empty(), "{f:?}"); assert_eq!(x.tree("a"), a);
    assert!(x.st().iter().all(|r| !matches!(r.1, "left" | "diff")), "{:?}", x.st()); assert_eq!(x.tree("b")["고침.txt"], "고친 것".as_bytes());
    // 날짜도 그대로라서 다음에는 내용을 읽지 않아도 같다고 나옵니다
    let r = x.cmp().rows.into_iter().find(|r| r.rel.ends_with("새 파일.txt")).unwrap(); assert_eq!(r.l, r.r);
    x.undo(s); assert_eq!(x.tree("b"), b); assert_eq!(x.tree("a"), a);
}
#[test]
fn refuses_wrong_pairs() {
    let x = Box_::new(); fs::create_dir(x.p("a/안")).unwrap(); let c = |a: &str, b: &str| compare(&x.p(a), &x.p(b), &Find::default()).unwrap_err(); assert_eq!([c("a", "a"), c("a", "a/안"), c("a/안", "a"), c("a", "없음")], ["samedir", "nested", "nested", "missing"]);
    let f = Find::default(); f.stop.store(true, Relaxed); assert!(compare(&x.p("a"), &x.p("b"), &f).unwrap().is_none());
}
/// USB처럼 휴지통이 없는 곳으로 백업해도 앞의 파일이 남아야 합니다
#[test]
fn backup_without_recycle_bin() {
    let x = Box_::new(); x.w("a/안/f.txt", "새것", 5); x.w("b/안/f.txt", "앞것", 1); let was = x.tree("b"); let (ok, s, f) = x.with(&No, &Ctl::alone(), &x.sync()); assert!(ok && f.is_empty(), "{f:?}");
    let b = x.tree("b"); assert_eq!(b["안/f.txt"], "새것".as_bytes()); let old: Vec<_> = b.iter().filter(|(k, _)| k.starts_with(OLD) && k.ends_with("안/f.txt")).collect(); assert_eq!(old.len(), 1); assert_eq!(old[0].1, "앞것".as_bytes());
    assert_eq!(x.st(), [("안/f.txt".to_string(), "same")]); x.undo(s); assert_eq!(x.tree("b"), was);
}
/// 백업할 드라이브가 빠졌으면 다른 곳에 폴더를 만들지 않습니다
#[test]
fn missing_target_makes_nothing() { let x = Box_::new(); x.w("a/f.txt", "1", 1); let q = x.sync(); fs::remove_dir(x.p("b")).unwrap(); let (_, f) = x.run(&q); assert_eq!(whys(&f), ["missing"]); assert!(!x.p("b").exists()) }

fn fill(x: &Box_) { x.w("a/묶음/한글 이름.txt", "가나다".repeat(9999), 3); x.w("a/묶음/깊은/빈 파일", "", 3); x.w("a/묶음/사진.jpg", (0..300_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect::<Vec<_>>(), 3); fs::create_dir(x.p("a/묶음/빈 폴더")).unwrap(); x.w("a/혼자.txt", "혼자", 3); }
#[test]
fn packs_and_unpacks() {
    for e in ["zip", "7z", "tar"] {
        let x = Box_::new(); fill(&x); let a = x.tree("a"); let c = Ctl::alone(); let (ok, s, f) = x.with(&No, &c, &ask(Kind::Zip, it(&[x.p("a/묶음"), x.p("a/혼자.txt")]), Some(x.p("b")), &format!("새.{e}"))); assert!(ok && f.is_empty(), "{e} {f:?}"); assert_eq!(x.tree("a"), a); assert_eq!(c.bytes.load(Relaxed), c.all.load(Relaxed), "{e}");
        let z = x.p(&format!("b/새.{e}")); assert_eq!(x.tree("b").len(), 1); assert_eq!(archive::list(&z).unwrap().iter().filter(|p| !p.dir).count(), 4, "{e}");
        let (s2, f) = x.run(&ask(Kind::Unzip, it(&[z.clone()]), Some(x.p("b")), "푼 것")); assert!(f.is_empty(), "{e} {f:?}"); assert_eq!(x.tree("b/푼 것"), a, "{e}");
        let m = |p: PathBuf| fs::metadata(p).unwrap().modified().unwrap().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() / 2; assert_eq!(m(x.p("b/푼 것/혼자.txt")), m(x.p("a/혼자.txt")), "{e}");
        // 이미 있는 폴더에 풀면 덮어쓰지 않고 이름을 바꿉니다
        let (_, f) = x.run(&ask(Kind::Unzip, it(&[z.clone()]), Some(x.p("b/푼 것")), "")); assert!(f.is_empty()); assert!(x.p("b/푼 것/혼자 (2).txt").exists()); fs::remove_file(x.p("b/푼 것/혼자 (2).txt")).unwrap(); for n in ["한글 이름 (2).txt", "사진 (2).jpg", "깊은/빈 파일 (2)"] { fs::remove_file(x.p(&format!("b/푼 것/묶음/{n}"))).unwrap() }
        x.undo(s2); assert!(!x.p("b/푼 것").exists()); x.undo(s); assert!(x.tree("b").is_empty()); if let Ok(d) = std::env::var("KEEP") { let _ = x.run(&ask(Kind::Zip, it(&[x.p("a/묶음"), x.p("a/혼자.txt")]), Some(d.into()), &format!("새.{e}"))); }
    }
}
#[test]
fn stopping_leaves_nothing() { for e in ["zip", "7z", "tar"] { let x = Box_::new(); fill(&x); x.w("a/묶음/큰 것", vec![7u8; 60_000_000], 1); let c = Ctl::alone();
    let go = |a: &Ask, at: u64| std::thread::scope(|t| { c.bytes.store(0, Relaxed); t.spawn(|| { while c.bytes.load(Relaxed) < at { std::thread::yield_now() } c.stop() }); x.with(&No, &c, a).0 });
    assert!(!go(&ask(Kind::Zip, it(&[x.p("a/묶음")]), Some(x.p("b")), &format!("z.{e}")), 200_000), "{e}"); assert!(x.tree("b").is_empty()); } }
#[test]
fn archives_from_elsewhere() {
    let x = Box_::new(); let un = |n: &str| x.run(&ask(Kind::Unzip, it(&[file(n)]), Some(x.p("b")), n)).1; let keys = |n: &str| x.tree(&format!("b/{n}")).into_keys().filter(|k| !k.ends_with('/')).collect::<Vec<_>>();
    assert!(un("slip.zip").is_empty()); let k = keys("slip.zip"); assert_eq!(k, ["C_/Windows/w.txt", "_CON.txt", "a/b.txt", "etc/절대.txt", "끝점/f", "물음_.txt", "밖.txt"]); assert_eq!(fs::read_dir(x.d.path()).unwrap().count(), 2);
    // 망가진 파일만 빼고 나머지는 풉니다
    assert_eq!(whys(&un("bad.zip")), ["partly"]); assert_eq!(keys("bad.zip"), ["1.txt", "3.txt"]);
    for n in ["lock.zip", "lock.7z"] { assert_eq!(whys(&un(n)), ["password"], "{n}"); assert!(!x.p(&format!("b/{n}")).exists(), "{n}") }
    assert!(un("other.7z").is_empty()); assert_eq!(keys("other.7z"), ["둘.txt", "한글/하나.txt"]); assert_eq!(whys(&un("a.pdf")), ["method"]);
    let f = un("cp949.zip"); assert!(f.is_empty()); if std::env::var("KO").is_ok() { assert_eq!(keys("cp949.zip"), ["사진.txt", "한글 폴더/보고서.txt"]) }
}
fn words(p: &Path) -> Vec<String> { pdf_extract::extract_text_by_pages(p).unwrap().iter().map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).collect() }
#[test]
fn pdf_merge_and_split() {
    let x = Box_::new(); let (s, f) = x.run(&ask(Kind::Merge, it(&[file("b.pdf"), file("a.pdf"), file("up.pdf")]), Some(x.p("b")), "합침.pdf")); assert!(f.is_empty(), "{f:?}"); let m = x.p("b/합침.pdf"); assert_eq!(pdf::pages(&m).unwrap(), 9);
    assert_eq!(words(&m), ["BBB page 1", "BBB page 2", "AAA page 1", "AAA page 2", "AAA page 3", "AAA page 4", "AAA page 5", "BBB page 1", "BBB page 2"]);
    let d = lopdf::Document::load(&m).unwrap(); let last = d.get_dictionary(d.get_pages()[&9]).unwrap(); assert_eq!(last.get(b"Rotate").unwrap().as_i64().unwrap(), 90); assert!(last.has(b"MediaBox"));
    let mut a = ask(Kind::Split, it(&[m.clone()]), Some(x.p("b")), ""); a.parts = vec![(1, 2, "합침_1-2쪽.pdf".into()), (9, 9, "합침_9쪽.pdf".into())]; let c = Ctl::alone(); let (ok, s2, f) = x.with(&No, &c, &a); assert!(ok && f.is_empty(), "{f:?}"); assert_eq!(words(&x.p("b/합침_1-2쪽.pdf")), ["BBB page 1", "BBB page 2"]); assert_eq!(words(&x.p("b/합침_9쪽.pdf")), ["BBB page 2"]);
    a.parts = vec![(9, 10, "넘침.pdf".into())]; assert_eq!(whys(&x.run(&a).1), ["range"]); assert!(!x.p("b/넘침.pdf").exists());
    if let Ok(k) = std::env::var("KEEP") { fs::copy(&m, Path::new(&k).join("합침.pdf")).unwrap(); fs::copy(x.p("b/합침_1-2쪽.pdf"), Path::new(&k).join("나눔.pdf")).unwrap(); }
    x.undo(s2); assert_eq!(x.tree("b").len(), 1); x.undo(s); assert!(x.tree("b").is_empty());
    let bad = x.w("a/망가짐.pdf", "%PDF-1.4 엉망", 1); for (p, w) in [(file("lock.pdf"), "password"), (bad, "broken")] { let (_, f) = x.run(&ask(Kind::Merge, it(&[file("a.pdf"), p.clone()]), Some(x.p("b")), "x.pdf")); assert_eq!((whys(&f), &f[0].path), (vec![w], &p)); assert!(x.tree("b").is_empty()) }
}

/// 수없이 겹쳐진 PDF: 읽지 못하더라도 프로그램이 종료되지 않아야 합니다.
#[test]
fn deeply_nested_pdf() {
    let d = tempfile::tempdir().unwrap();
    for (i, body) in [99, 100_000].into_iter().flat_map(|n| ["[".repeat(n) + &"]".repeat(n), "<</A ".repeat(n) + "1" + &">>".repeat(n)]).enumerate() {
        let (mut b, mut at) = ("%PDF-1.4\n".to_string(), vec![]); for (k, o) in ["<</Type/Catalog/Pages 2 0 R/X 4 0 R>>", "<</Type/Pages/Kids[3 0 R]/Count 1>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 9 9]/B 4 0 R>>", &body].iter().enumerate() { at.push(b.len()); b += &format!("{} 0 obj\n{o}\nendobj\n", k + 1) }
        let x = b.len(); b += "xref\n0 5\n0000000000 65535 f \n"; for a in at { b += &format!("{a:010} 00000 n \n") } b += &format!("trailer<</Size 5/Root 1 0 R>>\nstartxref\n{x}\n%%EOF\n");
        let f = d.path().join(format!("{i}.pdf")); fs::write(&f, b).unwrap(); let _ = (pdf::pages(&f), filebrook_core::text::read(&f), pdf::merge(&[&f, &f], &d.path().join("합친 것.pdf"), |_| Ok(())));
    }
}
