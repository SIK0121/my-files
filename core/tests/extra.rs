use filebrook_core::{auto::{Auto, Bundle, Cond, Link, Plan, Snap, Tidy, When}, backup::{self, Own}, index::{self, Progress}, links::{self, Links}, marks::{Group, Marks}, news, ops::Step};
use serde_json::json;
use std::{fs, path::{Path, PathBuf}};

fn s(l: &[&str]) -> Vec<String> { l.iter().map(|x| x.to_string()).collect() }
#[test]
fn finds_moved_files() {
    let d = tempfile::tempdir().unwrap(); let d = fs::canonicalize(d.path()).unwrap(); let d = PathBuf::from(d.to_string_lossy().trim_start_matches(r"\\?\")); for k in ["a", "b", "밖"] { fs::create_dir(d.join(k)).unwrap() }
    let (one, two, dir) = (d.join("a/사진.jpg"), d.join("a/글.txt"), d.join("a/여행")); fs::write(&one, "사진 내용").unwrap(); fs::write(&two, "글 내용입니다").unwrap(); fs::create_dir(&dir).unwrap();
    let want = vec![one.clone(), two.clone(), dir.clone()]; let mut l = Links::default(); assert!(l.remember(&want)); assert!(!l.remember(&want)); assert_eq!(l.ids.len(), 3); assert!(!links::gone(&one)); assert!(!links::gone(Path::new(if cfg!(windows) { "Q:\\없는 드라이브\\a.txt" } else { "상대/경로" })));
    fs::rename(&one, d.join("b/사진.jpg")).unwrap(); fs::rename(&two, d.join("b/새 글.txt")).unwrap(); fs::rename(&dir, d.join("밖/여행")).unwrap(); assert!(links::gone(&one)); assert!(!l.remember(&want), "사라진 것의 정보는 지켜야 합니다");
    let x = index::scan(vec![d.clone()], &Progress::default()).unwrap(); assert_eq!(l.alike(&one, &x), Some((d.join("b").join("사진.jpg"), true))); assert_eq!(l.alike(&two, &x), Some((d.join("b").join("새 글.txt"), false))); assert_eq!(l.alike(&dir, &x), Some((d.join("밖").join("여행"), true)));
    fs::write(d.join("b/사진.jpg"), "내용이 달라짐!!").unwrap(); assert_eq!(l.alike(&one, &x), None);
    if cfg!(windows) { println!("번호로 찾기: {:?}", l.moved(&two)); if l.moved(&two).is_some() { assert_eq!(l.moved(&two), Some(d.join("b").join("새 글.txt"))); fs::remove_file(d.join("b/새 글.txt")).unwrap(); assert_eq!(l.moved(&two), None) } }
    l.remember(&[one]); assert_eq!(l.ids.len(), 1);
}
#[test]
fn moved_marks_join() {
    let mut m = Marks::default(); let p = |x: &str| PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" }).join(x); m.fav(&[p("a"), p("b")], true); m.tag(&[p("a")], &s(&["여행"]), &[], None); m.tag(&[p("b")], &s(&["가족", "여행"]), &[], None); let g = |n: &str, x: &str| Group { name: n.into(), items: vec![p(x)], ..Default::default() }; m.group(vec![g("1", "a"), g("2", "b")]);
    assert!(m.follow(&[Step::Moved { from: p("a"), to: p("b") }])); assert_eq!(m.favs, [p("b")]); assert_eq!(m.tags.len(), 1); assert_eq!(m.of(&p("b")).len(), 2); assert_eq!(m.groups, [g("1", "b"), Group { name: "2".into(), ..Default::default() }], "한 그룹에만 남음"); m.forget(&p("b")); assert!(m.groups.iter().all(|g| g.items.is_empty())); assert!(m.favs.is_empty() && m.tags.is_empty()); assert_eq!(m.names.len(), 2);
}
fn own(home: &Path) -> Own {
    let p = home.join("Pictures"); let mut m = Marks::default(); m.tag(&[p.join("a.jpg")], &s(&["여행"]), &[], None); m.fav(&[p.clone(), home.join("Pictures2/b.jpg")], true); m.group(vec![Group { name: "묶음".into(), hot: true, shut: false, items: vec![p.clone()] }]);
    Own { set: json!({ "mode": "dark", "last": "C:\\x", "drives": { "v": "on" } }), marks: m, prot: vec![p.join("a.jpg")], auto: Auto { snaps: vec![Snap { id: 3, name: "일".into(), at: 5, items: vec![Link { path: p.join("a.jpg"), dir: false, app: "사진".into() }] }], bundles: vec![Bundle { id: 7, name: "묶음".into(), steps: vec![Cond { k: "move".into(), v: p.join("보냄").to_string_lossy().into() }] }],
        rules: vec![Tidy { id: 8, on: true, name: "규칙".into(), from: p.clone(), act: "trash".into(), ..Default::default() }], plans: vec![Plan { id: 9, on: true, name: "예약".into(), act: "macro".into(), from: p, bundle: 7, when: When { rep: "day".into(), time: "09:00".into(), ..Default::default() }, ..Default::default() }], seen: 1 } }
}
#[test]
fn backup_round_trip() {
    let root = PathBuf::from(if cfg!(windows) { "C:\\Users" } else { "/home" }); let (old, new) = (root.join("kim"), root.join("lee")); let k = |h: &Path| vec![("pictures".to_string(), h.join("Pictures"))]; let all = s(&["set", "tag", "fav", "prot", "snap", "auto", "bundle"]); let now = 1_800_000_000_000;
    let d = tempfile::tempdir().unwrap(); let a = own(&old); let p = backup::pack(&a, &[], &all, k(&old), "PC".into(), 5); assert_eq!(p.counts(), json!({ "set": 0, "tag": 1, "fav": 2, "prot": 1, "snap": 1, "auto": 2, "bundle": 1 }));
    let f = backup::write(&p, d.path(), "백업").unwrap(); let g = backup::write(&p, d.path(), "백업").unwrap(); assert_ne!(f, g); assert!(!fs::read_to_string(&f).unwrap().contains("C:\\\\x"));
    // 다른 사용자 이름의 빈 컴퓨터로
    let mut o = Own { set: json!({ "last": "D:\\y", "mode": "light" }), ..Default::default() }; backup::read(&f).unwrap().take(&mut o, false, &k(&new), now); assert_eq!(o.set, json!({ "last": "D:\\y", "mode": "light" }));
    assert_eq!(o.marks.favs, [new.join("Pictures"), old.join("Pictures2").join("b.jpg")]); assert_eq!(o.prot, [new.join("Pictures").join("a.jpg")]); assert_eq!(o.auto.snaps[0].items[0].path, new.join("Pictures").join("a.jpg")); assert_eq!(o.auto.rules[0].from, new.join("Pictures")); assert_eq!(o.auto.plans[0].bundle, o.auto.bundles[0].id); assert_ne!(o.auto.bundles[0].id, 7); assert!(o.auto.plans[0].due > now); assert!(o.auto.bundles[0].steps[0].v.contains("lee"));
    assert_eq!(o.marks.groups, [Group { name: "묶음".into(), hot: true, shut: false, items: vec![new.join("Pictures")] }]); o.marks.group(vec![Group { name: "다른 그룹".into(), items: vec![new.join("Pictures")], ..Default::default() }]);
    // 두 번 가져와도 늘지 않습니다.
    backup::read(&f).unwrap().take(&mut o, false, &k(&new), now + 9); assert_eq!((o.auto.plans.len(), o.auto.rules.len(), o.auto.bundles.len(), o.auto.snaps.len(), o.prot.len(), o.marks.favs.len()), (1, 1, 1, 1, 1, 2)); assert_eq!(o.marks.groups.iter().map(|g| (&*g.name, g.items.len())).collect::<Vec<_>>(), [("다른 그룹", 1), ("묶음", 0)], "이미 지정한 그룹은 바뀌지 않음");
    // 바꾸기: 담긴 것만 바뀌고 이 컴퓨터의 설정은 남습니다.
    o.marks.tag(&[new.join("z")], &s(&["다른"]), &[], None); o.prot.push(new.join("z")); let part = backup::pack(&a, &[], &s(&["set", "tag"]), k(&old), "PC".into(), 5); part.take(&mut o, true, &k(&new), now); assert_eq!(o.set, json!({ "last": "D:\\y", "mode": "dark" })); assert_eq!(o.marks.names, ["여행"]); assert_eq!(o.prot.len(), 2); assert_eq!(o.auto.plans.len(), 1);
    for (n, t, e) in [("x", "{}", "nobackup"), ("y", "그냥 글", "nobackup"), ("z", r#"{"app":"My Files","v":2}"#, "newer")] { let f = d.path().join(n); fs::write(&f, t).unwrap(); assert_eq!(backup::read(&f).err().unwrap(), e) }
}
#[test]
fn old_name_in_settings() {
    let d = tempfile::tempdir().unwrap(); let f = d.path().join("settings.json"); fs::write(&f, r#"{"tray_text":["My Files 열기","종료"],"autobk":{"every":"week","name":"MyFiles 자동 백업"},"last":"C:\\My Files"}"#).unwrap(); let v = filebrook_core::settings::load(&f);
    assert_eq!(v, serde_json::json!({ "tray_text": ["Filebrook 열기", "종료"], "autobk": { "every": "week", "name": "Filebrook 자동 백업" }, "last": "C:\\My Files" })); assert_eq!(filebrook_core::settings::load(&d.path().join("없음")), serde_json::json!({}));
}
#[test]
fn versions() {
    for (a, b, r) in [("v1.10.0", "1.9.2", true), ("1.0", "1.0.0", false), ("0.1.0", "0.1.0", false), ("0.0.9", "0.1.0", false), ("2", "1.9", true), ("1.0.0-beta", "0.1.0", false), ("글자", "0.1.0", false)] { assert_eq!(news::newer(a, b), r, "{a} {b}") }
    let j = |u: &str, x: &str| format!(r#"{{"tag_name":"v0.2.0","html_url":"{u}"{x}}}"#); let ok = "https://github.com/SIK0121/my-files/releases/tag/v0.2.0"; assert_eq!(news::read(&j(ok, ""), news::REPO), Some(("0.2.0".into(), ok.into()))); assert_eq!(news::read(&j(ok, r#","prerelease":true"#), news::REPO), None); let moved = "https://github.com/SIK0121/filebrook/releases/tag/v0.2.0"; assert_eq!(news::read(&j(moved, ""), news::REPO), Some(("0.2.0".into(), moved.into()))); for u in ["https://example.com/x", "https://github.com/other/my-files/releases/tag/v0.2.0", "https://github.com/SIK0121/my-files/issues/1", "https://github.com/SIK0121/releases/"] { assert_eq!(news::read(&j(u, ""), news::REPO), None, "{u}") } assert_eq!(news::read("x", news::REPO), None);
    // 무시한 버전은 다시 알리지 않고, 더 새 버전은 다시 알립니다. 그 밖에는 하루에 한 번입니다.
    let day = 86_400_000; let told = serde_json::json!({ "told": "0.2.0", "told_at": 5 * day, "skip": "0.3.0" }); for (v, at, r) in [("0.2.0", 5 * day + 1000, false), ("0.2.0", 6 * day, true), ("0.3.0", 9 * day, false), ("0.3.1", 5 * day + 1000, true)] { assert_eq!(news::tell(&told, v, at), r, "{v} {at}") } assert!(news::tell(&serde_json::json!({}), "0.2.0", day));
    assert!(include_str!("../../app/tauri.conf.json").contains(&format!("https://github.com/{}/releases/latest/download/latest.json", news::REPO)));
}
