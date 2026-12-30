//! Windows에 직접 묻는 부분. 시험용 창과 시험용 설정에서만 씁니다.
#![cfg(windows)]
use filebrook_core::sys;
use windows_registry::CURRENT_USER;
#[test]
fn boot_and_menu() {
    if std::env::var("SYS").is_err() { return }
    sys::boot_set(true, true).unwrap(); assert_eq!(sys::boot_get(), (true, true)); sys::boot_set(true, false).unwrap(); assert_eq!(sys::boot_get(), (true, false)); sys::boot_set(false, false).unwrap(); assert_eq!(sys::boot_get(), (false, true));
    let m = "Software\\Classes\\AllFilesystemObjects\\shell\\MyFiles"; sys::menu_set("Filebrook", &[("tag".into(), "태그".into()), ("zip".into(), "압축".into())]).unwrap();
    let c = CURRENT_USER.open(format!("{m}\\shell\\01zip\\command")).unwrap().get_string("").unwrap(); assert!(c.contains(" --do zip \"%1\""), "{c}"); assert_eq!(CURRENT_USER.open(format!("{m}\\shell\\00tag")).unwrap().get_string("MUIVerb").unwrap(), "태그");
    sys::menu_set("Filebrook", &[("zip".into(), "압축".into())]).unwrap(); assert!(CURRENT_USER.open(format!("{m}\\shell\\01zip")).is_err()); sys::menu_set("", &[]).unwrap(); assert!(CURRENT_USER.open(m).is_err());
}
#[test]
fn opened_files() {
    if std::env::var("SYS").is_err() { return }
    let d = std::env::temp_dir().join("열린 파일 시험"); std::fs::create_dir_all(&d).unwrap(); let f = d.join("할 일 목록.txt"); std::fs::write(&f, "글").unwrap();
    // Wine은 실행할 때 받은 파일을 알려 주지 않아, 최근 항목으로 찾는 길을 시험합니다.
    let r = std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("Microsoft\\Windows\\Recent"); std::fs::create_dir_all(&r).unwrap(); let _c = sys::Com::new(); let lnk = r.join("할 일 목록.txt.lnk"); sys::shortcut(&f, &lnk).unwrap();
    let mut c = std::process::Command::new("notepad.exe").arg(&f).spawn().unwrap(); std::thread::sleep(std::time::Duration::from_secs(4)); let l = sys::opened(); let _ = c.kill(); let _ = c.wait(); eprintln!("{l:?}");
    let o = l.iter().find(|o| o.path == f).expect("메모장에서 연 파일"); assert!(!o.dir && !o.app.is_empty() && o.at > 0);
    let g = std::fs::File::open(&f).unwrap(); assert!(sys::busy(&f)); drop(g); assert!(!sys::busy(&f)); std::fs::remove_file(&lnk).unwrap(); std::fs::remove_dir_all(&d).unwrap();
}
