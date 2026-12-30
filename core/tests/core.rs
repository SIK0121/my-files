use filebrook_core::{entry, index::{self, Index, Progress}, info, marks::{Group, Marks}, settings, sys, view::{Item, Shots, View}};
use std::{fs, path::Path, sync::{atomic::Ordering, Arc}};

fn names(v: &mut View) -> Vec<String> { let n = v.len(); v.rows(0, n, false, &mut Shots::default()).into_iter().map(|r| r.month.unwrap_or(r.name)).collect() }
fn view(d: &Path) -> View { let at: Arc<Path> = d.into(); View::new(entry::list(d, false).unwrap().into_iter().map(|e| Item::new(at.clone(), e)).collect()) }

/// EXIF에 찍은 날짜만 들어 있는 가장 작은 JPG
fn jpg(date: &str) -> Vec<u8> {
    let mut t = b"II*\0\x08\0\0\0\x01\0\x69\x87\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0\x01\0\x03\x90\x02\0\x14\0\0\0\x2c\0\0\0\0\0\0\0".to_vec();
    t.extend(date.as_bytes()); t.push(0);
    let mut o = b"\xff\xd8\xff\xe1".to_vec(); o.extend(((t.len() + 8) as u16).to_be_bytes()); o.extend(b"Exif\0\0"); o.extend(t); o.extend(b"\xff\xd9"); o
}

#[test]
fn sorts_folders_first_and_blanks_last() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("하위")).unwrap();
    fs::write(d.path().join("b.jpg"), jpg("2026:10:09 17:56:00")).unwrap();
    fs::write(d.path().join("a.jpg"), jpg("2026:03:02 08:00:00")).unwrap();
    fs::write(d.path().join("c.txt"), "글").unwrap();
    let mut v = view(d.path()); let mut s = Shots::default();
    v.arrange("shot", true, false, &mut s); assert_eq!(names(&mut v), ["하위", "a.jpg", "b.jpg", "c.txt"]);
    v.arrange("shot", false, false, &mut s); assert_eq!(names(&mut v), ["하위", "b.jpg", "a.jpg", "c.txt"]);
    v.arrange("size", true, false, &mut s); assert_eq!(names(&mut v)[..2], ["하위", "c.txt"]);
    v.arrange("name", false, false, &mut s); assert_eq!(names(&mut v), ["하위", "c.txt", "b.jpg", "a.jpg"]);
    assert_eq!(v.rows(1, 9, true, &mut s)[1].shot, "2026-10-09 17:56");
    v.arrange("name", true, true, &mut s); let n = names(&mut v);
    assert_eq!(n[0], "하위"); assert_eq!(n[n.len() - 4..], ["2026-10", "b.jpg", "2026-03", "a.jpg"]);
    assert_eq!(v.keys(0, usize::MAX).len(), 4);
    assert!(v.rows(500, usize::MAX, false, &mut s).is_empty());
}

/// 즐겨찾기: 그룹으로 묶기, 접기, 그룹 열로 정렬하기
#[test]
fn favorites_by_group() {
    let d = tempfile::tempdir().unwrap(); let p = |x: &str| d.path().join(x); fs::create_dir(p("폴더")).unwrap(); for n in ["가.txt", "나.txt", "다.txt", "라.txt"] { fs::write(p(n), n).unwrap() }
    let mut m = Marks::default(); m.fav(&["가.txt", "나.txt", "다.txt", "라.txt", "폴더"].map(p), true); let g = |n: &str, hot, shut, l: &[&str]| Group { name: n.into(), hot, shut, items: l.iter().map(|x| p(x)).collect() };
    let mut s = Shots::default(); let mut v = view(d.path()); v.grouped(&m); v.arrange("name", true, false, &mut s); v.fold(&m.groups, false); assert_eq!(v.len(), 5, "그룹이 없으면 묶지 않음");
    m.group(vec![g("여행", true, false, &["다.txt", "폴더"]), g("비어 있음", false, false, &[]), g(" 가계부 ", false, true, &["나.txt", "다.txt", "없음"]), g("여행", false, false, &["가.txt"]), g(" ", false, false, &["가.txt"])]);
    assert_eq!(m.groups, [g("여행", true, false, &["다.txt", "폴더"]), g("비어 있음", false, false, &[]), g("가계부", false, true, &["나.txt"])], "이름이 없거나 겹치는 그룹과 두 번 들어간 항목은 빠짐");
    let show = |v: &mut View| { let n = v.len(); v.rows(0, n, false, &mut Shots::default()).into_iter().map(|r| match r.group { Some(g) => format!("[{g}{}{} {}]", if r.hot { "!" } else { "" }, if r.shut { "-" } else { "" }, r.n.unwrap()), None => r.name }).collect::<Vec<_>>() };
    v.grouped(&m); v.arrange("name", false, false, &mut s); v.fold(&m.groups, false); assert_eq!(show(&mut v), ["[여행! 2]", "폴더", "다.txt", "[비어 있음 0]", "[가계부- 1]", "[ 2]", "라.txt", "가.txt"]);
    assert_eq!(v.shown().count(), 4); assert_eq!(v.keys(0, usize::MAX).iter().map(|k| k.0).collect::<Vec<_>>(), [1, 2, 6, 7], "접힌 그룹과 이름 줄은 선택되지 않음");
    v.arrange("name", true, false, &mut s); v.fold(&m.groups, true); assert_eq!(show(&mut v).last().unwrap(), "[- 2]");
    // 묶지 않은 목록에서는 그룹 열로 정렬합니다. 그룹이 없는 항목은 항상 아래에 둡니다.
    v.arrange("grp", true, false, &mut s); assert_eq!(names(&mut v), ["폴더", "나.txt", "다.txt", "가.txt", "라.txt"]); v.arrange("grp", false, false, &mut s); assert_eq!(names(&mut v), ["폴더", "다.txt", "나.txt", "가.txt", "라.txt"]);
    // 즐겨찾기에서 제거하면 그룹에서도 빠집니다. 앞의 버전에서 저장한 파일도 읽습니다.
    m.fav(&[p("다.txt")], false); assert_eq!(m.groups[0].items, [p("폴더")]); let f = p("marks.json"); m.save(&f).unwrap(); assert_eq!(Marks::load(&f), m); fs::write(&f, r#"{"favs":["a"],"names":[],"tags":[]}"#).unwrap(); assert_eq!(Marks::load(&f).favs.len(), 1);
}

#[test]
fn scan_search_totals_and_save() {
    let d = tempfile::tempdir().unwrap(); let p = d.path().join("시험");
    fs::create_dir_all(p.join("사진/2026")).unwrap();
    fs::write(p.join("사진/2026/바다.jpg"), "12345").unwrap();
    fs::write(p.join("사진/Report.PDF"), "123").unwrap();
    // Mac에서 온, 자음과 모음을 풀어 쓴 이름
    fs::write(p.join("\u{1100}\u{1161}\u{1102}\u{1161}.txt"), "1").unwrap();
    let g = Progress::default();
    // 겹친 폴더를 함께 넣어도 한 번만 셉니다.
    let ix = index::scan(vec![p.join("사진"), p.clone()], &g).unwrap();
    assert_eq!((ix.count(), g.files.load(Ordering::Relaxed), g.dirs.load(Ordering::Relaxed)), (3, 3, 3));
    let to = d.path().join("설정/index.bin"); ix.save(&to).unwrap();
    let ix = Index::load(&to).unwrap();
    let hit = |q: &str| ix.search(q, false).iter().map(|i| i.path()).collect::<Vec<_>>();
    assert_eq!(hit("report"), [p.join("사진").join("Report.PDF")]);
    assert_eq!(hit("가나").len(), 1); assert_eq!(hit("바다").len(), 1); assert_eq!(hit("2026").len(), 1); assert!(hit("없음").is_empty() && hit(" ").is_empty());
    let t = ix.totals(); let t = t[&*p.to_string_lossy()]; assert_eq!((t.files, t.dirs, t.size), (3, 2, 9));
    fs::write(&to, b"broken").unwrap(); assert!(Index::load(&to).is_none());
}

#[test]
fn scan_can_stop_and_skips_links() {
    let d = tempfile::tempdir().unwrap(); fs::create_dir(d.path().join("a")).unwrap(); fs::write(d.path().join("a/x"), "1").unwrap();
    let g = Progress::default(); g.cancel(); assert!(index::scan(vec![d.path().into()], &g).is_none());
    #[cfg(unix)] { std::os::unix::fs::symlink(d.path(), d.path().join("a/고리")).unwrap(); assert_eq!(index::scan(vec![d.path().into()], &Progress::default()).unwrap().count(), 1) }
}

#[test]
fn reads_text_and_settings() {
    let d = tempfile::tempdir().unwrap(); let f = d.path().join("a.txt");
    fs::write(&f, "가".repeat(3000)).unwrap(); assert!(info::text_head(&f).unwrap().chars().all(|c| c == '가'));
    fs::write(&f, [0xff, 0xfe, 0x00, 0xac]).unwrap(); assert_eq!(info::text_head(&f).unwrap(), "가");
    fs::write(&f, [0, 1, 2]).unwrap(); assert!(info::text_head(&f).is_none());
    let s = d.path().join("settings.json"); settings::save(&s, &serde_json::json!({ "lang": "ja" })).unwrap(); assert_eq!(settings::load(&s)["lang"], "ja");
    fs::write(&s, "{").unwrap(); assert_eq!(settings::load(&s), serde_json::json!({})); assert!(d.path().join("settings.bad").exists());
}

#[test]
fn video_date_survives_broken_files() {
    let d = tempfile::tempdir().unwrap(); let f = d.path().join("a.mp4");
    let t = (2_082_844_800u64 + 1_791_000_000) as u32; // 2026-10
    let mut b = b"\0\0\0\x08free\0\0\0\x24moov\0\0\0\x1cmvhd\0\0\0\0".to_vec(); b.extend(t.to_be_bytes()); b.extend([0; 12]);
    fs::write(&f, &b).unwrap(); assert!(info::shot(&f).starts_with("2026-10"), "{}", info::shot(&f));
    for n in 0..b.len() { fs::write(&f, &b[..n]).unwrap(); info::shot(&f); }
    fs::write(&f, b"\0\0\0\x01moov\xff\xff\xff\xff\xff\xff\xff\xff\0\0").unwrap(); assert_eq!(info::shot(&f), "");
}

#[test]
fn asks_the_system() {
    assert!(!sys::drives().is_empty()); assert!(!sys::language().is_empty());
    #[cfg(windows)] {
        assert_eq!(sys::drives().iter().filter(|d| d.system).count(), 1); assert!(sys::known().iter().any(|(k, _)| *k == "documents"));
        assert!(sys::compare(&sys::sort_key("파일2"), &sys::sort_key("파일10")).is_lt()); assert!(!sys::type_name("txt").is_empty());
    }
}

#[test]
fn index_follows_changes() {
    let d = tempfile::tempdir().unwrap(); let p = d.path().join("뿌리"); let w = |s: &str| { let f = s.split('/').fold(p.clone(), |p, x| p.join(x)); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(&f, "123").unwrap(); f };
    w("a/깊은/1.txt"); w("a/2.txt"); w("b/3.txt"); let mut ix = index::scan(vec![p.clone()], &Progress::default()).unwrap();
    fs::rename(p.join("a").join("깊은"), p.join("b").join("깊은")).unwrap(); fs::rename(p.join("b").join("3.txt"), p.join("b").join("셋.txt")).unwrap(); w("b/깊은/4.txt");
    ix.patch(vec![p.join("a").join("깊은"), p.join("b").join("3.txt")], vec![p.join("b").join("깊은"), p.join("b").join("셋.txt"), d.path().join("밖")]);
    let f = d.path().join("i"); ix.save(&f).unwrap(); let ix = Index::load(&f).unwrap(); let fresh = index::scan(vec![p.clone()], &Progress::default()).unwrap();
    assert_eq!(ix.totals(), fresh.totals()); for q in ["txt", "깊은", "3", "셋"] { let l = |x: &Index| { let mut v: Vec<_> = x.search(q, true).iter().map(|i| i.path()).collect(); v.sort(); v }; assert_eq!(l(&ix), l(&fresh), "{q}") }
}

/// 저장소 분석: 폴더 하나 아래의 파일과 가장 큰 파일
#[test]
fn files_under_a_folder() {
    let d = tempfile::tempdir().unwrap(); let r = d.path().join("뿌리"); for (p, n) in [("사진/a", 5), ("사진/안/b", 9), ("사진2/c", 7), ("d", 1)] { let f = r.join(p); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, vec![0u8; n]).unwrap() }
    let x = index::scan(vec![r.clone()], &index::Progress::default()).unwrap(); let names = |l: Vec<filebrook_core::view::Item>| { let mut v: Vec<String> = l.into_iter().map(|i| i.e.name).collect(); v.sort(); v };
    assert_eq!(names(x.under(Some(&r.join("사진")), true, None)), ["a", "b"]); assert_eq!(names(x.under(Some(&r), true, None)).len(), 4); assert_eq!(names(x.under(None, true, Some(2))), ["b", "c"]); assert_eq!(x.tops(), [r.clone()]);
    let mut o = vec![]; filebrook_core::entry::walk(&r, true, true, &|| true, &mut o); assert_eq!(o.len(), 4); o.clear(); filebrook_core::entry::walk(&r, false, true, &|| true, &mut o); assert_eq!(o.len(), 1);
}

/// 중복 찾기: 빠짐없이, 잘못 고르지 않고
#[test]
fn finds_every_duplicate() {
    use filebrook_core::dupes::{self, Cache, Find};
    let d = tempfile::tempdir().unwrap(); let r = d.path().join("시험"); let w = |p: &str, b: &[u8]| { let f = r.join(p); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(&f, b).unwrap(); f };
    let big: Vec<u8> = (0..200_000u32).flat_map(|i| i.to_le_bytes()).collect(); let mut mid = big.clone(); mid[400_000] ^= 1;
    w("문서/원본.bin", &big); w("Downloads/원본.bin", &big); w("문서/원본 - 복사본.bin", &big); w("문서/가운데만 다름.bin", &mid);
    w("a/작은.txt", b"hello"); w("b/작은 (2).txt", b"hello"); w("b/크기만 같음.txt", b"jello"); w("빈1", b""); w("빈2", b""); w("steamapps/작은.txt", b"hello");
    let one = w("링크/한 파일.bin", b"only one here"); fs::hard_link(&one, r.join("링크/또 다른 이름.bin")).unwrap();
    let ix = index::scan(vec![r.clone()], &index::Progress::default()).unwrap(); let mut c = Cache::default();
    let show = |g: &[dupes::Group]| -> Vec<(Vec<String>, String, &str)> { g.iter().map(|g| (g.files.iter().map(|f| f.path.strip_prefix(&r).unwrap().to_string_lossy().replace('\\', "/")).collect(), g.files[g.keep].path.file_name().unwrap().to_string_lossy().into_owned(), g.why)).collect() };
    let g = dupes::same(dupes::pool(&ix, false), &mut c, &Find::default()).unwrap(); let want = [(vec!["Downloads/원본.bin".into(), "문서/원본 - 복사본.bin".into(), "문서/원본.bin".into()], "원본.bin".into(), "name"), (vec!["a/작은.txt".into(), "b/작은 (2).txt".into()], "작은.txt".into(), "name")];
    assert_eq!(show(&g), want); assert!(g[0].files[g[0].keep].path.to_string_lossy().contains("문서")); assert_eq!(dupes::gain(&g[0]), big.len() as u64 * 2);
    // 두 번째는 기억한 값을 쓰되, 바뀐 파일은 다시 읽습니다.
    let f = Find::default(); assert_eq!(show(&dupes::same(dupes::pool(&ix, false), &mut c, &f).unwrap()), want); assert_eq!(f.all.load(Ordering::Relaxed), 0);
    fs::remove_file(r.join("a/작은.txt")).unwrap(); let n = dupes::fresh(&g); assert_eq!(n.len(), 1); fs::remove_file(r.join("문서/원본.bin")).unwrap(); let n = dupes::fresh(&g); assert_eq!((n[0].1.files.len(), n[0].0), (2, 0));
    let f = Find::default(); f.stop.store(true, Ordering::Relaxed); assert!(dupes::same(dupes::pool(&ix, false), &mut c, &f).is_none());
}

/// 정리 도우미: 숨긴 파일이 있는 폴더, 멀쩡한 바로 가기, 바로 쓰는 프로그램은 고르지 않습니다.
#[test]
fn clean_up_candidates() {
    use filebrook_core::{clean, sys}; let _com = sys::Com::new();
    let d = tempfile::tempdir().unwrap(); let r = d.path().join("tidy"); for p in ["빈 폴더", "겉/속", "숨김만", "steamapps/빈"] { fs::create_dir_all(r.join(p)).unwrap() } fs::write(r.join("숨김만/.a"), "x").unwrap(); for n in ["Setup_1.exe", "tool.exe", "a.msi", "unins000.exe"] { fs::write(r.join(n), "x").unwrap() }
    sys::shortcut(&r.join("tool.exe"), &r.join("멀쩡.lnk")).unwrap(); sys::shortcut(&r.join("gone.exe"), &r.join("깨짐.lnk")).unwrap(); let ix = index::scan(vec![r.clone()], &index::Progress::default()).unwrap();
    let n = |l: &[clean::Found]| { let mut v: Vec<String> = l.iter().map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned()).collect(); v.sort(); v }; assert_eq!(n(&clean::empties(ix.hollow())), ["빈 폴더", "속"]); let (a, b) = clean::files(clean::pool(&ix), 0); assert_eq!((n(&a), n(&b)), (vec!["깨짐.lnk".into()], vec!["Setup_1.exe".into(), "a.msi".into()])); assert!(a[0].to.as_ref().unwrap().ends_with("gone.exe"));
    fs::write(r.join("빈 폴더/새 파일"), "").unwrap(); assert!(!clean::still("empty", &r.join("빈 폴더")) && clean::still("empty", &r.join("겉/속")) && !clean::still("setup", &r.join("tool.exe")) && clean::still("broken", &r.join("깨짐.lnk")));
}
/// 문서 속 단어: 한국어 PDF는 크롬으로 만든 시험 파일을 씁니다.
#[test]
fn words_in_documents() {
    use filebrook_core::{dupes::Find, text::{self, Memo}};
    let d = tempfile::tempdir().unwrap(); let r = d.path().join("문서"); fs::create_dir_all(r.join("하위")).unwrap(); fs::write(r.join("a.txt"), "첫 줄\n제주도  렌터카 예약").unwrap(); fs::write(r.join("하위/b.md"), "렌터카").unwrap(); fs::write(r.join("c.jpg"), "렌터카 예약").unwrap(); fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/korean.pdf"), r.join("d.pdf")).unwrap(); fs::write(r.join("망가짐.pdf"), b"%PDF-1.4 oops").unwrap();
    let ix = index::scan(vec![r], &index::Progress::default()).unwrap(); let m = Memo::default(); let go = |q: &str| { let l = std::sync::Mutex::new(vec![]); text::find(text::pool(&ix, false), q, &m, &Find::default(), &|i| l.lock().unwrap().push(i.e.name)); let mut l = l.into_inner().unwrap(); l.sort(); l };
    assert_eq!(go("제주도 렌터카"), ["a.txt"]); assert_eq!(go("렌터카"), ["a.txt", "b.md", "d.pdf"]); assert_eq!(go("LANDING page"), ["d.pdf"]); assert!(go("없는 말").is_empty() && go("  ").is_empty());
}
/// 크기와 앞뒤가 같은 파일을 잔뜩 섞어, 모든 파일을 통째로 견준 결과와 같은지 봅니다.
#[test]
fn duplicates_match_brute_force() {
    use filebrook_core::dupes::{self, Cache, Find}; use std::collections::{BTreeMap, BTreeSet};
    let d = tempfile::tempdir().unwrap(); let r = d.path().join("all"); let mut s = 7u64; let mut rnd = |n: u64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s % n }; let sizes = [1usize, 100, 16383, 32767, 32768, 32769, 50_000, 120_000]; let mut want: BTreeMap<Vec<u8>, BTreeSet<std::path::PathBuf>> = BTreeMap::new();
    for i in 0..1500 { let mut b = vec![b'a'; sizes[rnd(8) as usize]]; for _ in 0..rnd(3) { let n = b.len(); let at = [rnd(n as u64) as usize, 0, n - 1, n / 2][rnd(4) as usize]; b[at] = b'b' + rnd(2) as u8 } let p = r.join(format!("{}/{i}.dat", rnd(20))); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, &b).unwrap(); want.entry(b).or_default().insert(p); }
    let ix = index::scan(vec![r], &index::Progress::default()).unwrap(); let got: BTreeSet<BTreeSet<_>> = dupes::same(dupes::pool(&ix, false), &mut Cache::default(), &Find::default()).unwrap().into_iter().map(|g| g.files.into_iter().map(|f| f.path).collect()).collect(); let want: BTreeSet<BTreeSet<_>> = want.into_values().filter(|v| v.len() > 1).collect(); assert!(want.len() > 20); assert_eq!(got, want);
}

/// 사진과 동영상에 적힌 좌표를 읽습니다. 잘린 파일에서도 멈추지 않습니다.
#[test]
fn where_it_was_taken() {
    let d = tempfile::tempdir().unwrap(); let near = |a: Option<(f64, f64)>, b: (f64, f64)| { let a = a.unwrap(); assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3, "{a:?}") };
    // 위치 정보(GPS)만 있는 JPG. 도, 분, 초를 분수로 적습니다.
    let photo = |ns: &[u8; 1], ew: &[u8; 1], lat: [u32; 3], lon: [u32; 3]| {
        let mut t = b"II*\0\x08\0\0\0\x01\0\x25\x88\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0\x04\0".to_vec(); let tag = |t: &mut Vec<u8>, id: u16, kind: u16, n: u32, v: [u8; 4]| { t.extend(id.to_le_bytes()); t.extend(kind.to_le_bytes()); t.extend(n.to_le_bytes()); t.extend(v) };
        tag(&mut t, 1, 2, 2, [ns[0], 0, 0, 0]); tag(&mut t, 2, 5, 3, 80u32.to_le_bytes()); tag(&mut t, 3, 2, 2, [ew[0], 0, 0, 0]); tag(&mut t, 4, 5, 3, 104u32.to_le_bytes()); t.extend([0; 4]); assert_eq!(t.len(), 80);
        for (i, v) in lat.iter().chain(&lon).enumerate() { t.extend(v.to_le_bytes()); t.extend(if i % 3 == 2 { 100u32 } else { 1 }.to_le_bytes()) }
        let mut o = b"\xff\xd8\xff\xe1".to_vec(); o.extend(((t.len() + 8) as u16).to_be_bytes()); o.extend(b"Exif\0\0"); o.extend(t); o.extend(b"\xff\xd9"); o
    };
    let f = d.path().join("서울.jpg"); let b = photo(b"N", b"E", [37, 33, 5940], [126, 58, 4080]); fs::write(&f, &b).unwrap(); near(info::taken(&f).1, (37.5665, 126.978)); let p = filebrook_core::place::find(37.5665, 126.978, "ko"); assert!(p.area.contains("서울") && p.town == "중구", "{} {}", p.area, p.town);
    for n in 0..b.len() { fs::write(&f, &b[..n]).unwrap(); info::taken(&f); } fs::write(&f, photo(b"S", b"W", [33, 51, 2448], [151, 12, 5508])).unwrap(); near(info::taken(&f).1, (-33.8568, -151.2153)); fs::write(&f, photo(b"N", b"E", [0; 3], [0; 3])).unwrap(); assert!(info::taken(&f).1.is_none()); fs::write(&f, jpg("2026:10:09 17:56:00")).unwrap(); assert_eq!(info::taken(&f), ("2026-10-09 17:56".into(), None));
    let part = |k: &[u8], b: Vec<u8>| { let mut o = (b.len() as u32 + 8).to_be_bytes().to_vec(); o.extend(k); o.extend(b); o }; let mvhd = || part(b"mvhd", [vec![0; 4], ((2_082_844_800u64 + 1_791_000_000) as u32).to_be_bytes().to_vec(), vec![0; 12]].concat());
    let old = part(b"moov", [mvhd(), part(b"udta", part(b"\xa9xyz", b"\0\x12\x15\xc7+37.5665+126.9780/".to_vec()))].concat());
    let key = |k: &[u8]| part(b"mdta", k.to_vec()); let keys = part(b"keys", [vec![0, 0, 0, 0, 0, 0, 0, 2], key(b"com.apple.quicktime.make"), key(b"com.apple.quicktime.location.ISO6709")].concat()); let val = |n: u32, v: &[u8]| part(&n.to_be_bytes(), part(b"data", [&[0, 0, 0, 1, 0, 0, 0, 0], v].concat()));
    let new = part(b"moov", [mvhd(), part(b"meta", [part(b"hdlr", vec![0; 25]), keys, part(b"ilst", [val(1, b"Apple"), val(2, b"+33.4581+126.9425+010.0/")].concat())].concat())].concat());
    for (name, b, want) in [("a.mp4", old, (37.5665, 126.978)), ("b.mov", new, (33.4581, 126.9425))] { let f = d.path().join(name); fs::write(&f, &b).unwrap(); let t = info::taken(&f); near(t.1, want); assert!(t.0.starts_with("2026-10")); for n in 0..b.len() { fs::write(&f, &b[..n]).unwrap(); info::taken(&f); } }
}

/// 개요: 드라이브마다 유형, 확장명, 연도, 큰 폴더
#[test]
fn what_a_drive_holds() {
    let d = tempfile::tempdir().unwrap(); let r = d.path().join("드라이브"); let w = |s: &str, n: usize| { let f = r.join(s); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(&f, vec![7u8; n]).unwrap(); f };
    let old = w("사진/가족/a.JPG", 500); w("사진/b.jpg", 300); w("사진/c.mov", 4000); w("문서/d.pdf", 70); w("문서/e", 5); w("f.zip", 10); let now = std::time::SystemTime::now(); fs::File::options().write(true).open(&old).unwrap().set_modified(now - std::time::Duration::from_secs(86400 * 366 * 9)).unwrap();
    let ix = index::scan(vec![r.clone()], &Progress::default()).unwrap(); let disk = |id: &str, p: &Path| entry::Drive { id: id.into(), path: p.to_string_lossy().into(), label: "".into(), letter: "D:".into(), kind: "fixed", fs: "NTFS".into(), total: 9, free: 1, system: false };
    let ms = now.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64; let l = ix.overview(&[disk("없음", Path::new("Q:\\")), disk("d", &r)], ms); assert_eq!(l.len(), 1); let x = &l[0]; assert_eq!((&*x.id, x.files, x.dirs, x.size, x.part), ("d", 6, 3, 4885, false));
    assert_eq!((x.kinds["image"], x.kinds["video"], x.kinds["pdf"], x.kinds["zip"], x.kinds["file"], x.kinds.len()), ((2, 800), (1, 4000), (1, 70), (1, 10), (1, 5), 5)); assert_eq!(x.exts.iter().map(|e| (&*e.0, e.1, e.2)).collect::<Vec<_>>(), [("mov", 1, 4000), ("jpg", 2, 800), ("pdf", 1, 70), ("zip", 1, 10), ("", 1, 5)]);
    assert_eq!((x.years.len(), x.years[0], x.years[7].1, x.old, x.fresh.0), (8, (0, 1, 500), 5, (1, 500), 6)); assert!(x.big.as_ref().unwrap().path.ends_with("c.mov")); assert_eq!(x.tops.iter().map(|t| (t.files, t.size)).collect::<Vec<_>>(), [(6, 4885)]);
    // 드라이브의 일부만 스캔했으면 그렇다고 알립니다.
    let ix = index::scan(vec![r.join("사진"), r.join("문서")], &Progress::default()).unwrap(); let l = ix.overview(&[disk("d", &r)], ms); assert_eq!((l[0].files, l[0].dirs, l[0].part), (5, 3, true)); assert_eq!(l[0].tops.iter().map(|t| (t.path.file_name().unwrap().to_string_lossy().into_owned(), t.files, t.size)).collect::<Vec<_>>(), [("사진".to_string(), 3, 4800), ("문서".into(), 2, 75)]);
}

/// 저장소 분석의 조건별 목록: 개요의 숫자와 목록이 같아야 합니다.
#[test]
fn files_by_condition() {
    use index::{By, When}; const DAY: i64 = 86_400_000;
    let d = tempfile::tempdir().unwrap(); let r = d.path().join("드라이브"); let now = std::time::SystemTime::now(); let ms = now.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    for (s, n, days) in [("사진/가족/a.JPG", 500, 800), ("사진/b.jpg", 300, 400), ("사진/c.mov", 4000, 10), ("문서/d.pdf", 70, 0), ("문서/e", 5, 0), ("문서/.비밀", 9000, 500), ("f.zip", 10, 3)] {
        let f = r.join(s); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(&f, vec![7u8; n]).unwrap(); fs::File::options().write(true).open(&f).unwrap().set_modified(now - std::time::Duration::from_secs(86400 * days)).unwrap();
        #[cfg(windows)] if s.contains(".비밀") { std::process::Command::new("attrib").arg("+h").arg(&f).status().unwrap(); }
    }
    let whole = index::scan(vec![r.clone()], &Progress::default()).unwrap(); let part = index::scan(vec![r.join("사진"), r.join("문서")], &Progress::default()).unwrap();
    let ask = |ix: &index::Index, by: By, from: Option<i64>, to: Option<i64>, kinds: &[&str], ext: Option<&str>, hidden: bool| { let (l, n) = ix.when(&When { path: Some(r.clone()), by, from, to, kinds: kinds.iter().map(|s| s.to_string()).collect(), ext: ext.map(Into::into) }, hidden); let mut v: Vec<String> = l.into_iter().map(|i| i.e.name).collect(); v.sort(); (v.join(" "), n) };
    let go = |by, from, to, kinds: &[&str], ext, hidden| ask(&whole, by, from, to, kinds, ext, hidden); let s = |x: &str, n: usize| (x.to_string(), n);
    assert_eq!(go(By::All, None, None, &[], None, false), s("a.JPG b.jpg c.mov d.pdf e f.zip", 1)); assert_eq!(go(By::All, None, None, &[], None, true), s(".비밀 a.JPG b.jpg c.mov d.pdf e f.zip", 0)); assert_eq!(ask(&part, By::All, None, None, &[], None, false), s("a.JPG b.jpg c.mov d.pdf e", 1), "드라이브의 일부만 스캔한 경우");
    assert_eq!(go(By::Mod, Some(ms - 30 * DAY), None, &[], None, false), s("c.mov d.pdf e f.zip", 0)); assert_eq!(go(By::Mod, Some(ms - 11 * DAY), Some(ms - 2 * DAY), &[], None, false), s("c.mov f.zip", 0)); assert_eq!(go(By::Mod, None, Some(ms - 600 * DAY), &[], None, false), s("a.JPG", 0));
    assert_eq!(go(By::Old, Some(ms - 365 * DAY), None, &[], None, false), s("a.JPG b.jpg", 1)); assert_eq!(go(By::Old, Some(ms - 365 * DAY), None, &["image", "video"], None, false), s("a.JPG b.jpg", 0)); assert_eq!(go(By::Made, Some(ms - DAY), None, &["image"], None, false).0, "a.JPG b.jpg"); assert_eq!(go(By::Made, Some(ms + DAY), None, &[], None, true), s("", 0));
    assert_eq!(go(By::All, None, None, &["doc", "text", "pdf", "sheet"], None, false), s("d.pdf", 0)); assert_eq!(go(By::All, None, None, &[], Some("jpg"), false), s("a.JPG b.jpg", 0)); assert_eq!(go(By::All, None, None, &[], Some(""), false).0, "e");
    let disk = entry::Drive { id: "d".into(), path: r.to_string_lossy().into(), label: "".into(), letter: "D:".into(), kind: "fixed", fs: "NTFS".into(), total: 9, free: 1, system: false };
    for ix in [&whole, &part] { let o = ix.overview(std::slice::from_ref(&disk), ms).remove(0); let n = |by, from| ix.when(&When { path: Some(r.clone()), by, from, to: None, kinds: vec![], ext: None }, true).0.len() as u64; assert_eq!((o.files, o.old.0, o.fresh.0), (n(By::All, None), n(By::Old, Some(ms - 365 * DAY)), n(By::Made, Some(ms - 30 * DAY)))) }
    let big = |n, hidden| { let (l, h) = whole.biggest(Some(&r), hidden, n); let mut v: Vec<u64> = l.iter().map(|i| i.e.size).collect(); v.sort(); (v, h) }; assert_eq!(big(2, false), (vec![500, 4000], 1)); assert_eq!(big(2, true), (vec![4000, 9000], 0)); assert_eq!(big(99, false).0.len(), 6); assert!(whole.when(&When { path: Some(d.path().join("다른 드라이브")), by: By::All, from: None, to: None, kinds: vec![], ext: None }, true).0.is_empty());
    let w: When = serde_json::from_str(r#"{"path":null,"by":"old","from":5,"to":null,"kinds":[],"ext":null}"#).unwrap(); assert!(matches!(w.by, By::Old) && w.path.is_none() && w.from == Some(5));
}

/// 중복 파일을 고른 폴더 안에서만 찾습니다.
#[test]
fn duplicates_in_chosen_folders() {
    use filebrook_core::dupes::{self, Cache, Find};
    let d = tempfile::tempdir().unwrap(); let w = |s: &str| { let f = d.path().join(s); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(&f, "같은 내용").unwrap(); f }; w("가/1.txt"); w("가/속/2.txt"); w("나/3.txt"); w("다/4.txt");
    let go = |l: &[&str], c: &mut Cache| { let f = Find::default(); let dirs = l.iter().map(|s| d.path().join(s)).collect(); let mut v: Vec<String> = dupes::same(dupes::pool_in(dirs, false, &f).unwrap(), c, &f).unwrap().into_iter().flat_map(|g| g.files).map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned()).collect(); v.sort(); v };
    let mut c = Cache::default(); assert_eq!(go(&["가", "나"], &mut c), ["1.txt", "2.txt", "3.txt"]); assert_eq!(go(&["가", "가/속"], &mut c), ["1.txt", "2.txt"]); assert!(go(&["다"], &mut c).is_empty()); let f = Find::default(); f.cancel(); assert!(dupes::pool_in(vec![d.path().into()], false, &f).is_none());
}

/// 이 PC의 드라이브 상태. 없으면 확인할 수 없음으로 나옵니다.
#[test]
fn drive_health() { for (id, h) in sys::disks() { println!("{id} {h:?}"); assert!(["ok", "warn", "bad", "none"].contains(&h.level)); assert!((h.level == "none") <= h.why.is_empty()) } }
