//! Windows에 직접 묻는 부분: 드라이브, 개인 폴더, 유형 이름, 이름 순서, 작은 그림, 파일 열기
pub use crate::entry::{Drive, Opened, Using};
use crate::health::{self, Health};
use std::{cmp::Ordering, os::windows::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}, sync::{Condvar, Mutex, OnceLock, mpsc}, thread};
use windows::{core::{w, PCWSTR}, Win32::{
    Foundation::SIZE, Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage, LCIDToLocaleName, MultiByteToWideChar, CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS},
    Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP},
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW, GetVolumeNameForVolumeMountPointW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
    System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
    System::ErrorReporting::WerAddExcludedApplication,
    UI::{Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHGetKnownFolderPath, ShellExecuteW, StrCmpLogicalW, KF_FLAG_DEFAULT, SHFILEINFOW, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES, SIIGBF_INCACHEONLY, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY}, WindowsAndMessaging::SW_SHOWNORMAL},
}};

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> { s.as_ref().encode_wide().chain([0]).collect() }
fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }

pub type SortKey = Vec<u16>;
pub fn sort_key(s: &str) -> SortKey { wide(s) }
/// 파일 탐색기와 같은 이름 순서(파일2가 파일10보다 먼저)
pub fn compare(a: &SortKey, b: &SortKey) -> Ordering { unsafe { StrCmpLogicalW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr())).cmp(&0) } }

/// 파일 탐색기의 "유형" 이름. 확장명만 보고 물으므로 파일은 열지 않습니다.
pub fn type_name(ext: &str) -> String {
    let (n, a) = match ext { "/" => ("x".to_string(), FILE_ATTRIBUTE_DIRECTORY), "" => ("x".into(), FILE_ATTRIBUTE_NORMAL), e => (format!("x.{e}"), FILE_ATTRIBUTE_NORMAL) };
    let mut i = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(PCWSTR(wide(&n).as_ptr()), a, Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES) };
    text(&i.szTypeName)
}

pub fn ansi(b: &[u8]) -> String {
    unsafe {
        let n = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None);
        let mut o = vec![0u16; n.max(0) as usize];
        MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut o));
        String::from_utf16_lossy(&o)
    }
}

pub fn drives() -> Vec<Drive> {
    let sys = std::env::var("SystemDrive").unwrap_or("C:".into()).to_uppercase();
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mask & (1 << i) != 0).filter_map(|i| {
        let letter = format!("{}:", (b'A' + i) as char); let path = format!("{letter}\\"); let w = wide(&path); let p = PCWSTR(w.as_ptr());
        // 2 이동식, 3 고정, 4 네트워크, 5 CD
        let kind = match unsafe { GetDriveTypeW(p) } { 2 => "removable", 3 => "fixed", 4 => "network", 5 => "cd", _ => return None };
        let (mut name, mut fs, mut guid, mut total, mut free, mut serial) = ([0u16; 261], [0u16; 261], [0u16; 64], 0u64, 0u64, 0u32);
        unsafe {
            // 미디어가 없는 카드 리더는 건너뜁니다.
            if GetVolumeInformationW(p, Some(&mut name), Some(&mut serial), None, None, Some(&mut fs)).is_err() && kind != "network" { return None }
            let _ = GetDiskFreeSpaceExW(p, None, Some(&mut total), Some(&mut free));
            let _ = GetVolumeNameForVolumeMountPointW(p, &mut guid);
        }
        let g = text(&guid);
        Some(Drive { id: if g.is_empty() { format!("{letter}{serial:08x}") } else { g }, system: letter == sys, label: text(&name), fs: text(&fs), path, letter, kind, total, free })
    }).collect()
}
/// 드라이브 문자마다 실제 장치의 상태. 관리자 권한 없이 읽을 수 있는 것만 읽습니다.
pub fn disks() -> Vec<(String, Health)> {
    use windows::Win32::{Foundation::{CloseHandle, HANDLE}, Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING}, System::IO::DeviceIoControl};
    let ask = |name: &str, calls: &mut dyn FnMut(&dyn Fn(u32, &[u8], usize) -> Option<Vec<u8>>)| unsafe {
        // 권한을 요구하지 않고(0) 엽니다. 내용은 읽을 수 없고 상태만 물어볼 수 있습니다.
        let Ok(h) = CreateFileW(PCWSTR(wide(name).as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return }; let h: HANDLE = h;
        calls(&|code, input, room| { let (mut out, mut n) = (vec![0u8; room], 0u32); DeviceIoControl(h, code, (!input.is_empty()).then_some(input.as_ptr() as _), input.len() as u32, Some(out.as_mut_ptr() as _), room as u32, Some(&mut n), None).ok()?; out.truncate(n as usize); Some(out) }); let _ = CloseHandle(h);
    };
    let u = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    let one = |n: u32| { let mut r = Health::default(); ask(&format!(r"\\.\PhysicalDrive{n}"), &mut |io| {
        // 0x2D1400 저장소 속성, 0x2D1100 고장 예측
        let prop = |id: u32, room| io(0x2D1400, &[id.to_le_bytes(), [0; 4], [0; 4]].concat(), room); let (model, bus) = prop(0, 1024).map(|b| health::device(&b)).unwrap_or_default(); let spins = prop(7, 12).filter(|b| b.len() > 8).map(|b| b[8] != 0);
        // NVMe(3)의 로그 페이지(2) 가운데 상태(2) 512바이트
        let q: Vec<u8> = [50u32, 0, 3, 2, 2, 0, 40, 512, 0, 0, 0, 0].iter().flat_map(|x| x.to_le_bytes()).chain([0; 512]).collect();
        let log = io(0x2D1400, &q, q.len()).and_then(|b| { let at = 8 + u(&b, 24) as usize; health::nvme(b.get(at..at + 512)?) }); let nvme = log.is_some();
        let h = log.or_else(|| { let b = io(0x2D1100, &[], 516)?; health::ata(u(&b, 0) != 0, b.get(4..)?) }).unwrap_or_default(); r = Health { model, kind: health::kind(bus, nvme, spins), ..h };
    }); r };
    let mut seen: std::collections::HashMap<u32, Health> = Default::default();
    drives().into_iter().filter(|d| matches!(d.kind, "fixed" | "removable")).map(|d| {
        // 0x560000 이 드라이브가 놓인 실제 장치의 번호
        let mut on = vec![]; ask(&format!(r"\\.\{}", d.letter), &mut |io| if let Some(b) = io(0x560000, &[], 1024) { on = (0..u(&b, 0) as usize).filter(|i| b.len() >= 32 + i * 24).map(|i| u(&b, 8 + i * 24)).collect() });
        (d.id, health::worst(on.into_iter().map(|n| seen.entry(n).or_insert_with(|| one(n)).clone()).collect()))
    }).collect()
}

/// 개인 폴더. 다른 드라이브로 옮겼어도 Windows에 등록된 실제 위치를 씁니다.
pub fn known() -> Vec<(&'static str, PathBuf)> {
    [("desktop", FOLDERID_Desktop), ("documents", FOLDERID_Documents), ("downloads", FOLDERID_Downloads), ("pictures", FOLDERID_Pictures), ("music", FOLDERID_Music), ("videos", FOLDERID_Videos)].iter().filter_map(|(k, id)| unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = PathBuf::from(std::ffi::OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.0 as _));
        s.is_dir().then_some((*k, s))
    }).collect()
}
pub fn cloud_roots() -> Vec<PathBuf> { let mut v: Vec<PathBuf> = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(|k| std::env::var_os(k)).map(PathBuf::from).filter(|p| p.is_dir()).collect(); v.sort(); v.dedup(); v }

pub fn open(path: &Path) -> Result<(), String> {
    let r = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(wide(path).as_ptr()), None, path.parent().filter(|d| d.is_dir()).map(wide).as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())), SW_SHOWNORMAL) }.0 as usize;
    match r { 33.. => Ok(()), 2 | 3 => Err("missing".into()), 5 => Err("denied".into()), 31 => Err("noapp".into()), n => Err(n.to_string()) }
}

/// Windows의 이름과 빌드 번호. 11도 레지스트리에는 10이라고 적혀 있어 빌드 번호로 가립니다.
pub fn version() -> String {
    let Ok(k) = LOCAL_MACHINE.open("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion") else { return "Windows".into() }; let s = |n: &str| k.get_string(n).unwrap_or_default();
    let build = s("CurrentBuildNumber"); let name = s("ProductName"); let name = if build.parse::<u32>().unwrap_or(0) >= 22000 { name.replace("Windows 10", "Windows 11") } else { name };
    [name, s("DisplayVersion"), format!("({build}.{})", k.get_u32("UBR").unwrap_or(0))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
}
/// 이 프로그램이 오류로 멈춰도 Windows 오류 보고가 Microsoft로 보내지 않게 합니다. 이 사용자의 설정에만 적습니다.
pub fn no_reports() {
    // Store 버전이 레지스트리에 적은 제외 목록은 Windows에 보이지 않습니다. 오류 보고에 메모리 내용이 들어가지 않게만 합니다.
    #[cfg(feature = "store")] unsafe { let _ = windows::Win32::System::ErrorReporting::WerSetFlags(windows::Win32::System::ErrorReporting::WER_FAULT_REPORTING_FLAG_NOHEAP); }
    if let Some(n) = std::env::current_exe().ok().as_deref().and_then(Path::file_name) { let _ = unsafe { WerAddExcludedApplication(PCWSTR(wide(n).as_ptr()), false) }; } }

/** Windows 표시 언어. 설치 프로그램도 같은 값을 따릅니다(국가별 형식 설정이 아님). */
pub fn language() -> String { let mut b = [0u16; 85]; unsafe { if LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut b), 0) == 0 { GetUserDefaultLocaleName(&mut b); } } text(&b) }

/* 작은 그림: 파일 탐색기가 만들어 둔 그림을 받아 PNG로 바꿉니다. 화면을 멈추지 않도록 따로 돌고, 나중에 요청한 것(지금 보이는 것)부터 처리합니다. */
type Job = (PathBuf, u32, bool, mpsc::Sender<Option<Vec<u8>>>);
fn queue() -> &'static (Mutex<Vec<Job>>, Condvar) {
    static Q: OnceLock<&'static (Mutex<Vec<Job>>, Condvar)> = OnceLock::new();
    Q.get_or_init(|| {
        let q: &'static _ = Box::leak(Box::new((Mutex::new(Vec::<Job>::new()), Condvar::new())));
        for _ in 0..2 { thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
            loop {
                let (p, s, cached, tx) = { let mut l = q.0.lock().unwrap(); loop { if let Some(j) = l.pop() { break j } l = q.1.wait(l).unwrap() } };
                let _ = tx.send(unsafe { image(&p, s, cached) });
            }
        }); }
        q
    })
}
/// cached가 참이면 이미 만들어 둔 그림만 씁니다. 온라인에만 있는 파일을 내려받지 않으려는 것입니다.
pub fn thumbnail(path: &Path, size: u32, cached: bool) -> Option<Vec<u8>> {
    let (tx, rx) = mpsc::channel(); let q = queue();
    { let mut l = q.0.lock().unwrap(); if l.len() > 300 { l.drain(..100); } l.push((path.into(), size, cached, tx)) }
    q.1.notify_one();
    rx.recv().ok().flatten()
}
unsafe fn image(path: &Path, size: u32, cached: bool) -> Option<Vec<u8>> {
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok()?;
    let flag = SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY | if cached { SIIGBF_INCACHEONLY } else { SIIGBF_RESIZETOFIT };
    let b = f.GetImage(SIZE { cx: size as i32, cy: size as i32 }, flag).ok()?;
    let r = png(b); let _ = DeleteObject(b.into()); r
}
unsafe fn raw(b: HBITMAP) -> Option<(usize, usize, Vec<u8>)> {
    let mut m = BITMAP::default();
    if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as _)) == 0 { return None }
    let (w, h) = (m.bmWidth, m.bmHeight.abs()); if w <= 0 || h <= 0 || w > 4096 || h > 4096 { return None }
    let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None); let n = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS); ReleaseDC(None, dc);
    if n == 0 { return None }
    let opaque = px.chunks_exact(4).all(|p| p[3] == 0);
    for p in px.chunks_exact_mut(4) { p.swap(0, 2); if opaque { p[3] = 255 } else if p[3] != 0 && p[3] != 255 { let a = p[3] as u32; for c in &mut p[..3] { *c = (*c as u32 * 255 / a).min(255) as u8 } } }
    Some((w as usize, h as usize, px))
}
unsafe fn png(b: HBITMAP) -> Option<Vec<u8>> {
    let (w, h, px) = raw(b)?;
    let mut out = vec![]; let mut e = png::Encoder::new(&mut out, w as u32, h as u32); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.set_compression(png::Compression::Fast);
    e.write_header().ok()?.write_image_data(&px).ok()?; Some(out)
}

/* ---------- 파일 작업 ---------- */
use crate::ops::why;
use std::{cell::RefCell, fs, io, rc::Rc};
use windows::Win32::{
    Foundation::{CloseHandle, GlobalFree, E_ABORT, HANDLE, HGLOBAL, HWND, POINT},
    Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
    Storage::FileSystem::{CopyFileExW, GetVolumePathNameW, MoveFileExW, COPY_FILE_FAIL_IF_EXISTS, LPPROGRESS_ROUTINE_CALLBACK_REASON, MOVE_FILE_FLAGS},
    System::{Com::{CoCreateInstance, CoUninitialize, IPersistFile, CLSCTX_ALL}, DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW, SetClipboardData}, Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE}, Ole::CF_HDROP, Threading::{GetCurrentProcess, OpenProcessToken}},
    UI::Shell::{DragQueryFileW, FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, IShellLinkW, SHChangeNotify, ShellLink, DROPFILES, FILEOPERATION_FLAGS, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_NO_CONNECTED_ELEMENTS, FOF_SILENT, HDROP, SIGDN_FILESYSPATH},
};
use windows::core::{implement, Interface, Ref, HRESULT, PWSTR};

/// 260자가 넘는 경로도 쓰기 위한 모양
fn long(p: &Path) -> Vec<u16> {
    let s = p.to_string_lossy(); if s.len() < 240 || s.starts_with(r"\\?\") { return wide(p) }
    wide(if let Some(r) = s.strip_prefix(r"\\") { format!(r"\\?\UNC\{r}") } else { format!(r"\\?\{s}") })
}
fn os(e: windows::core::Error) -> io::Error { let c = e.code().0 as u32; if c >> 16 == 0x8007 { io::Error::from_raw_os_error((c & 0xffff) as i32) } else { io::Error::other(e) } }

pub struct Com(bool);
impl Com { pub fn new() -> Self { Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok()) } }
impl Drop for Com { fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } } }

/// 같은 이름이 있거나 다른 드라이브면 실패합니다. 덮어쓰지 않습니다.
pub fn rename_new(a: &Path, b: &Path) -> io::Result<()> { unsafe { MoveFileExW(PCWSTR(long(a).as_ptr()), PCWSTR(long(b).as_ptr()), MOVE_FILE_FLAGS(0)) }.map_err(os) }

unsafe extern "system" fn tick(_: i64, n: i64, _: i64, _: i64, _: u32, _: LPPROGRESS_ROUTINE_CALLBACK_REASON, _: HANDLE, _: HANDLE, data: *const core::ffi::c_void) -> windows::Win32::Storage::FileSystem::COPYPROGRESSROUTINE_PROGRESS {
    let f = &mut *(data as *mut &mut dyn FnMut(u64) -> bool);
    windows::Win32::Storage::FileSystem::COPYPROGRESSROUTINE_PROGRESS(if f(n as u64) { 0 } else { 1 })
}
/// Windows의 복사 기능을 써서 추가 정보(대체 스트림, 특성)도 함께 복사합니다. tick이 false면 멈춥니다.
pub fn copy(a: &Path, b: &Path, f: &mut dyn FnMut(u64) -> bool) -> io::Result<()> {
    let mut f = f; unsafe { CopyFileExW(PCWSTR(long(a).as_ptr()), PCWSTR(long(b).as_ptr()), Some(tick), Some(&mut f as *mut &mut dyn FnMut(u64) -> bool as *const _), None, COPY_FILE_FAIL_IF_EXISTS) }.map_err(os)
}
/// 옮긴 파일과 폴더의 만든 날짜와 수정한 날짜를 그대로 둡니다.
pub fn keep_times(p: &Path, m: &fs::Metadata) -> io::Result<()> {
    use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
    // 0x100 FILE_WRITE_ATTRIBUTES, 0x02000000 FILE_FLAG_BACKUP_SEMANTICS(폴더도 열기)
    fs::OpenOptions::new().access_mode(0x100).custom_flags(0x0200_0000).open(p)?.set_times(fs::FileTimes::new().set_created(m.created()?).set_modified(m.modified()?))
}
fn volume(p: &Path) -> Option<String> { let mut b = [0u16; 1024]; unsafe { GetVolumePathNameW(PCWSTR(long(p).as_ptr()), &mut b) }.ok()?; Some(text(&b).to_lowercase()) }
pub fn same_volume(a: &Path, b: &Path) -> bool { matches!((volume(a), volume(b)), (Some(a), Some(b)) if a == b) }

/// 휴지통에 넣을 수 없는 파일이면 영구 삭제로 넘어가지 않게 막고, 들어간 위치를 받아 둡니다.
#[implement(IFileOperationProgressSink)]
struct Sink { bin: Rc<RefCell<Option<PathBuf>>>, refused: Rc<RefCell<bool>>, /** 지우지 못한 이유 */ hr: Rc<RefCell<u32>> }
#[allow(non_snake_case, unused_variables)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> windows::core::Result<()> { Ok(()) }
    fn FinishOperations(&self, hr: HRESULT) -> windows::core::Result<()> { Ok(()) }
    fn PreRenameItem(&self, f: u32, i: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostRenameItem(&self, f: u32, i: Ref<IShellItem>, n: &PCWSTR, hr: HRESULT, c: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreMoveItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostMoveItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR, hr: HRESULT, c: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreCopyItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostCopyItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR, hr: HRESULT, c: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PreDeleteItem(&self, flags: u32, i: Ref<IShellItem>) -> windows::core::Result<()> {
        // 0x80 TSF_DELETE_RECYCLE_IF_POSSIBLE. 없으면 완전히 지우겠다는 뜻입니다.
        if flags & 0x80 == 0 { *self.refused.borrow_mut() = true; return Err(E_ABORT.into()) } Ok(())
    }
    fn PostDeleteItem(&self, f: u32, i: Ref<IShellItem>, hr: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> {
        if hr.is_err() { *self.hr.borrow_mut() = hr.0 as u32 }
        if let Some(n) = new.as_ref() { if let Ok(p) = unsafe { n.GetDisplayName(SIGDN_FILESYSPATH) } { *self.bin.borrow_mut() = Some(PathBuf::from(std::ffi::OsString::from_wide(unsafe { p.as_wide() }))); unsafe { CoTaskMemFree(Some(p.0 as _)) } } } Ok(())
    }
    fn PreNewItem(&self, f: u32, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostNewItem(&self, f: u32, d: Ref<IShellItem>, n: &PCWSTR, t: &PCWSTR, a: u32, hr: HRESULT, c: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn UpdateProgress(&self, t: u32, n: u32) -> windows::core::Result<()> { Ok(()) }
    fn ResetTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn PauseTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> windows::core::Result<()> { Ok(()) }
}
pub fn trash(p: &Path) -> Result<PathBuf, String> {
    let (bin, refused, hr) = (Rc::new(RefCell::new(None)), Rc::new(RefCell::new(false)), Rc::new(RefCell::new(0)));
    let r = (|| unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_NO_CONNECTED_ELEMENTS | FILEOPERATION_FLAGS(FOFX_EARLYFAILURE.0 | FOFX_RECYCLEONDELETE.0))?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(p).as_ptr()), None)?;
        let sink: IFileOperationProgressSink = Sink { bin: bin.clone(), refused: refused.clone(), hr: hr.clone() }.into();
        op.DeleteItem(&item, &sink)?; op.PerformOperations()?; op.GetAnyOperationsAborted()
    })();
    let left = fs::symlink_metadata(p).is_ok();
    if left { if *refused.borrow() { return Err("nobin".into()) } 
        // 파일 탐색기의 복사 도구는 자기만의 번호로 이유를 알려 줍니다: 다른 프로그램이 쓰는 중, 권한 없음
        return Err(match (*hr.borrow(), r) { (0x80270027 | 0x80270028 | 0x80070020 | 0x80070021, _) => "inuse".into(), (0x80270021 | 0x80270022 | 0x80270002 | 0x80070005, _) => if busy(p) { "inuse" } else { "denied" }.into(), _ if busy(p) => "inuse".into(), (_, Err(e)) => why(&os(e)), _ => "inuse".into() }) }
    // Windows가 위치를 알려 주지 않으면 휴지통에서 찾습니다.
    let b = bin.borrow_mut().take().filter(|b| crate::bin::owns(&bins(), b)).or_else(|| crate::bin::list(&bins()).into_iter().find(|b| crate::ops::low(&b.from) == crate::ops::low(p)).map(|b| b.bin));
    Ok(b.unwrap_or_default())
}
fn sid() -> Option<String> {
    unsafe {
        let mut t = HANDLE::default(); OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        let mut b = [0u64; 32]; let mut n = 0; let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n); let _ = CloseHandle(t); r.ok()?;
        let mut s = PWSTR::null(); ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).ok()?; let o = s.to_string().ok(); windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(s.0 as _))); o
    }
}
/// 드라이브마다 있는 내 휴지통 폴더
pub fn bins() -> Vec<PathBuf> {
    static S: OnceLock<Option<String>> = OnceLock::new(); let Some(s) = S.get_or_init(sid) else { return vec![] };
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mask & (1 << i) != 0).map(|i| format!("{}:\\", (b'A' + i) as char)).filter(|d| matches!(unsafe { GetDriveTypeW(PCWSTR(wide(d).as_ptr())) }, 2 | 3)).map(|d| PathBuf::from(d).join("$Recycle.Bin").join(s)).filter(|p| p.is_dir()).collect()
}
/// 바탕 화면의 휴지통 그림을 새로 고칩니다.
pub fn bin_changed() { use windows::Win32::UI::Shell::{SHCNE_UPDATEDIR, SHCNF_PATHW}; for d in bins() { unsafe { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW, Some(wide(d).as_ptr() as _), None) } } }

pub fn shortcut(to: &Path, at: &Path) -> Result<(), String> {
    (|| unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL)?; l.SetPath(PCWSTR(wide(to).as_ptr()))?;
        if let Some(d) = to.parent().filter(|_| to.is_file()) { l.SetWorkingDirectory(PCWSTR(wide(d).as_ptr()))? }
        l.cast::<IPersistFile>()?.Save(PCWSTR(wide(at).as_ptr()), true)
    })().map_err(|e| why(&os(e)))
}
/// (안쪽까지 보호할 곳, 폴더 자체만 보호할 곳)
pub fn system_dirs() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let v = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut inner: Vec<PathBuf> = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"].iter().filter_map(|k| v(k)).collect(); inner.sort(); inner.dedup();
    let mut own: Vec<PathBuf> = known().into_iter().map(|k| k.1).chain(cloud_roots()).chain(["USERPROFILE", "PUBLIC", "APPDATA", "LOCALAPPDATA", "TEMP"].iter().filter_map(|k| v(k))).collect();
    own.extend((b'A'..=b'Z').map(|c| PathBuf::from(format!("{}:\\", c as char)))); (inner, own)
}

/* 클립보드: 파일 탐색기와 잘라내기, 복사, 붙여넣기를 주고받습니다 */
struct Clip; impl Clip { fn open() -> Option<Clip> { for _ in 0..10 { if unsafe { OpenClipboard(Some(HWND::default())) }.is_ok() { return Some(Clip) } thread::sleep(std::time::Duration::from_millis(15)) } None } }
impl Drop for Clip { fn drop(&mut self) { unsafe { let _ = CloseClipboard(); } } }
fn effect() -> u32 { unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) } }
unsafe fn hold(b: &[u8]) -> windows::core::Result<HGLOBAL> { let h = GlobalAlloc(GMEM_MOVEABLE, b.len())?; let p = GlobalLock(h) as *mut u8; if p.is_null() { let _ = GlobalFree(Some(h)); return Err(windows::core::Error::from_thread()) } std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); let _ = GlobalUnlock(h); Ok(h) }
pub fn clip_set(paths: &[PathBuf], cut: bool) -> Result<(), String> {
    let head = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, pt: POINT::default(), fNC: false.into(), fWide: true.into() };
    let mut b = unsafe { std::slice::from_raw_parts(&head as *const _ as *const u8, size_of::<DROPFILES>()) }.to_vec();
    for p in paths { b.extend(wide(p).iter().flat_map(|c| c.to_le_bytes())) } b.extend([0, 0]);
    let _c = Clip::open().ok_or("inuse")?;
    if paths.is_empty() { return unsafe { EmptyClipboard() }.map_err(|e| why(&os(e))) }
    (|| unsafe { EmptyClipboard()?; SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(hold(&b)?.0)))?; SetClipboardData(effect(), Some(HANDLE(hold(&(if cut { 2u32 } else { 5 }).to_le_bytes())?.0)))?; Ok(()) })().map_err(|e: windows::core::Error| why(&os(e)))
}
pub fn clip_get() -> Option<(Vec<PathBuf>, bool)> {
    let _c = Clip::open()?;
    unsafe {
        let d = HDROP(GetClipboardData(CF_HDROP.0 as u32).ok()?.0); let n = DragQueryFileW(d, u32::MAX, None);
        let v: Vec<PathBuf> = (0..n).map(|i| { let mut b = vec![0u16; DragQueryFileW(d, i, None) as usize + 1]; let k = DragQueryFileW(d, i, Some(&mut b)) as usize; PathBuf::from(std::ffi::OsString::from_wide(&b[..k])) }).collect();
        let cut = GetClipboardData(effect()).ok().is_some_and(|h| { let h = HGLOBAL(h.0); if GlobalSize(h) < 4 { return false } let p = GlobalLock(h) as *const u32; if p.is_null() { return false } let e = p.read_unaligned(); let _ = GlobalUnlock(h); e & 2 != 0 && e & 1 == 0 });
        (!v.is_empty()).then_some((v, cut))
    }
}

/// 비슷한 사진을 찾을 때 쓰는 작은 그림. Windows가 만들어 둔 것이 있으면 그것을 씁니다.
pub fn pixels(path: &Path, size: u32) -> Option<(usize, usize, Vec<u8>)> {
    unsafe {
        let _c = Com::new(); let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok()?;
        let b = f.GetImage(SIZE { cx: size as i32, cy: size as i32 }, SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY).ok()?; let r = raw(b); let _ = DeleteObject(b.into()); r
    }
}
/// 이름이 달라도 같은 파일인지 알아보는 번호
pub fn file_id(p: &Path) -> Option<(u64, u64)> {
    use std::os::windows::io::AsRawHandle; let f = std::fs::File::open(p).ok()?; let mut i = windows::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION::default();
    unsafe { windows::Win32::Storage::FileSystem::GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut i).ok()? }; Some((i.dwVolumeSerialNumber as u64, (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64))
}

/// 바로 가기가 가리키는 곳. 찾아다니거나 고치지 않고 적힌 대로만 읽습니다.
pub fn target(p: &Path) -> Option<PathBuf> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL).ok()?; l.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(p).as_ptr()), windows::Win32::System::Com::STGM_READ).ok()?;
        let mut b = [0u16; 1024]; l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?; let mut t = text(&b);
        // 적힌 글자가 깨졌거나 그 자리에 없으면, 함께 저장된 다른 표시로 한 번 더 봅니다. 멀쩡한 바로 가기를 깨졌다고 하지 않으려는 것입니다.
        if t.contains('?') || !Path::new(&t).exists() { if let Ok(id) = l.GetIDList() { if !id.is_null() { let mut c = [0u16; 1024]; let ok = windows::Win32::UI::Shell::SHGetPathFromIDListEx(id, &mut c, windows::Win32::UI::Shell::GPFIDL_FLAGS(0)).as_bool(); CoTaskMemFree(Some(id as _)); let u = text(&c); if ok && (t.contains('?') || Path::new(&u).exists()) { t = u } } } }
        if t.contains('?') { return None }
        // 너무 길어 잘렸을 수 있거나, 설치 프로그램이 관리하는 바로 가기는 판단하지 않습니다.
        (!t.is_empty() && t.encode_utf16().count() < 259 && !t.to_lowercase().contains("\\installer\\")).then(|| t.into())
    }
}
/// 지금 연결된, 떼어 낼 수 없는 드라이브의 경로인지
pub fn here(p: &Path) -> bool { let s = p.to_string_lossy().to_lowercase(); drives().iter().any(|d| d.kind == "fixed" && s.starts_with(&d.path.to_lowercase())) }
/// 이 폴더가 있는 드라이브의 남은 공간
pub fn room(d: &Path) -> Option<u64> { let mut n = 0u64; unsafe { GetDiskFreeSpaceExW(PCWSTR(wide(d).as_ptr()), Some(&mut n), None, None).ok()? }; Some(n) }
/// Windows에 설치된 코덱으로 그림을 읽습니다(HEIC 등). 색은 RGBA 순서입니다.
pub fn decode(p: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    use windows::Win32::Graphics::Imaging::*;
    unsafe {
        let _c = Com::new(); let no = |_| "codec".to_string(); let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL).map_err(no)?;
        let d = f.CreateDecoderFromFilename(PCWSTR(wide(p).as_ptr()), None, windows::Win32::Foundation::GENERIC_READ, WICDecodeMetadataCacheOnDemand).map_err(no)?; let s = d.GetFrame(0).map_err(no)?; let c = f.CreateFormatConverter().map_err(no)?;
        c.Initialize(&s, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom).map_err(no)?; let (mut w, mut h) = (0, 0); c.GetSize(&mut w, &mut h).map_err(no)?;
        if w as u64 * h as u64 > 400_000_000 { return Err("toobig".into()) } let mut b = vec![0u8; w as usize * h as usize * 4]; c.CopyPixels(std::ptr::null(), w * 4, &mut b).map_err(|_| "broken".to_string())?; Ok((w, h, b))
    }
}
/// 실행한 프로그램을 잠시 멈추거나 이어 갑니다.
pub fn pause(c: &std::process::Child, on: bool) {
    use std::os::windows::io::AsRawHandle; #[link(name = "ntdll")] unsafe extern "system" { fn NtSuspendProcess(h: *mut std::ffi::c_void) -> i32; fn NtResumeProcess(h: *mut std::ffi::c_void) -> i32; }
    unsafe { if on { NtSuspendProcess(c.as_raw_handle()); } else { NtResumeProcess(c.as_raw_handle()); } }
}

/* ---------- 지금 열려 있는 파일과 폴더(스냅샷) ---------- */
/// Windows는 열린 파일의 목록을 한 번에 알려 주지 않습니다. 그래서 파일 탐색기 창, 프로그램이 스스로 등록한 문서, 실행할 때 받은 파일, 창 제목과 최근 항목을 모아 맞춥니다.
pub fn opened() -> Vec<Opened> {
    let _c = Com::new(); let mut out: Vec<Opened> = vec![]; let wins = windows_now(); let recent = recents();
    let since = |p: &Path, d: i64| { let k = crate::ops::low(p); recent.iter().find(|r| crate::ops::low(&r.0) == k).map_or(d, |r| r.1) };
    let mut add = |p: PathBuf, app: String, at: i64| { let Some(e) = crate::entry::one(&p) else { return }; if e.flags & (crate::entry::HIDDEN | crate::entry::SYSTEM) != 0 || (!e.dir && ["exe", "dll", "lnk", "dotx", "dotm", "xlam", "xlb", "xla"].contains(&&*crate::entry::ext(&e.name))) { return } let k = crate::ops::low(&p); if !out.iter().any(|o| crate::ops::low(&o.path) == k) { out.push(Opened { at: since(&p, at), path: p, dir: e.dir, app }) } };
    for p in explorer().unwrap_or_default() { add(p, "explorer".into(), 0) }
    let named = |p: &Path| { let (n, s) = (p.file_name().unwrap_or_default().to_string_lossy().to_lowercase(), p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()); wins.iter().find(|w| { let t = w.title.to_lowercase(); t.contains(&n) || t == s || (t.starts_with(&s) && t[s.len()..].trim_start_matches('*').starts_with([' ', '-', '['])) || (t.starts_with('*') && t[1..].starts_with(&s)) }) };
    for p in documents().unwrap_or_default() { let w = named(&p); add(p, w.map(|w| w.app.clone()).unwrap_or_default(), w.map_or(0, |w| w.at)) }
    for w in &wins { for p in &w.args { if named(p).is_some_and(|x| x.pid == w.pid) { add(p.clone(), w.app.clone(), w.at) } } }
    for (p, at) in recent.iter().filter(|r| !r.0.is_dir()) { if let Some(w) = named(p) { add(p.clone(), w.app.clone(), *at) } }
    out
}
struct Win { h: isize, pid: u32, title: String, app: String, at: i64, args: Vec<PathBuf> }
fn explorer() -> windows::core::Result<Vec<PathBuf>> {
    use windows::{core::Interface, Win32::{System::{Com::{CoCreateInstance, CLSCTX_ALL}, Variant::VARIANT}, UI::Shell::{IShellWindows, IWebBrowser2, PathCreateFromUrlW, ShellWindows}}};
    unsafe {
        let l: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?; let mut v = vec![];
        for i in 0..l.Count()? {
            let Ok(u) = l.Item(&VARIANT::from(i)).and_then(|d| d.cast::<IWebBrowser2>()).and_then(|b| b.LocationURL()) else { continue }; let u = u.to_string(); if !u.starts_with("file:") { continue }
            let (mut b, mut n) = ([0u16; 2084], 2084u32); if PathCreateFromUrlW(PCWSTR(wide(&u).as_ptr()), windows::core::PWSTR(b.as_mut_ptr()), &mut n, 0).is_ok() { v.push(text(&b).into()) }
        } Ok(v)
    }
}
/// Word, Excel처럼 연 문서를 Windows에 등록해 두는 프로그램
fn documents() -> windows::core::Result<Vec<PathBuf>> {
    use windows::Win32::System::Com::{CreateBindCtx, GetRunningObjectTable};
    unsafe {
        let (t, c) = (GetRunningObjectTable(0)?, CreateBindCtx(0)?); let e = t.EnumRunning()?; let mut v = vec![];
        loop { let mut m = [None]; let mut n = 0; if e.Next(&mut m, Some(&mut n)).is_err() || n == 0 { break } let Some(m) = &m[0] else { break };
            if let Ok(s) = m.GetDisplayName(&c, None) { let p = PathBuf::from(s.to_string().unwrap_or_default()); CoTaskMemFree(Some(s.0 as _)); if p.is_absolute() && p.is_file() { v.push(p) } } }
        Ok(v)
    }
}
fn recents() -> Vec<(PathBuf, i64)> {
    let Some(d) = std::env::var_os("APPDATA") else { return vec![] }; let d = Path::new(&d).join("Microsoft\\Windows\\Recent");
    let mut l: Vec<crate::entry::Entry> = crate::entry::list(&d, true).unwrap_or_default().into_iter().filter(|e| crate::entry::ext(&e.name) == "lnk").collect(); l.sort_by_key(|e| std::cmp::Reverse(e.modified)); l.truncate(300);
    l.into_iter().filter_map(|e| Some((target(&d.join(&e.name))?, e.modified))).collect()
}
fn windows_now() -> Vec<Win> {
    use windows::Win32::{Foundation::{HWND, LPARAM}, UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER}};
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        unsafe {
            let v = &mut *(l.0 as *mut Vec<(isize, u32, String)>); let (mut b, mut pid) = ([0u16; 1024], 0);
            if IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid()) && GetWindowTextW(h, &mut b) > 0 { GetWindowThreadProcessId(h, Some(&mut pid)); v.push((h.0 as isize, pid, text(&b))) } true.into()
        }
    }
    let mut l: Vec<(isize, u32, String)> = vec![]; unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)); }
    let me = std::process::id(); let mut known: std::collections::HashMap<u32, (String, i64, Vec<PathBuf>)> = Default::default();
    l.into_iter().filter(|x| x.1 != me).map(|(h, pid, title)| { let (app, at, args) = known.entry(pid).or_insert_with(|| process(pid)).clone(); Win { h, pid, title, app, at, args } }).collect()
}
/// 프로그램 이름, 시작한 때, 실행할 때 받은 파일
fn process(pid: u32) -> (String, i64, Vec<PathBuf>) {
    use windows::Win32::{Foundation::{CloseHandle, FILETIME, LocalFree, HLOCAL}, System::Threading::{GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION}, UI::Shell::CommandLineToArgvW};
    #[link(name = "ntdll")] unsafe extern "system" { fn NtQueryInformationProcess(h: *mut std::ffi::c_void, c: u32, b: *mut u8, n: u32, r: *mut u32) -> i32; }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return Default::default() };
        let (mut b, mut n) = ([0u16; 1024], 1024u32); let exe = if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n).is_ok() { text(&b) } else { String::new() };
        let (mut a, mut x, mut y, mut z) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default()); let at = if GetProcessTimes(h, &mut a, &mut x, &mut y, &mut z).is_ok() { ((a.dwHighDateTime as i64) << 32 | a.dwLowDateTime as i64) / 10_000 - 11_644_473_600_000 } else { 0 };
        // 60은 실행할 때의 명령줄입니다. 앞에 길이와 주소가 있고 그 뒤에 글자가 옵니다.
        let mut raw = vec![0u64; 9000]; let mut got = 0; let mut args = vec![];
        if NtQueryInformationProcess(h.0, 60, raw.as_mut_ptr() as _, 72_000, &mut got) >= 0 {
            let len = *(raw.as_ptr() as *const u16) as usize / 2; let mut s = std::slice::from_raw_parts((raw.as_ptr() as *const u8).add(16) as *const u16, len.min(35_000)).to_vec(); s.push(0);
            let mut c = 0; let v = CommandLineToArgvW(PCWSTR(s.as_ptr()), &mut c); if !v.is_null() { for i in 1..c as usize { let p = PathBuf::from((*v.add(i)).to_string().unwrap_or_default()); if p.is_absolute() && p.is_file() { args.push(p) } } LocalFree(Some(HLOCAL(v as _))); }
        }
        let _ = CloseHandle(h); (app_name(&exe), at, args)
    }
}
/// 프로그램 파일에 적힌 이름("Word"). 없으면 파일 이름
fn app_name(exe: &str) -> String {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let own = Path::new(exe).file_stem().unwrap_or_default().to_string_lossy().into_owned(); if exe.is_empty() { return own }
    unsafe {
        let w = wide(exe); let n = GetFileVersionInfoSizeW(PCWSTR(w.as_ptr()), None); if n == 0 { return own } let mut b = vec![0u8; n as usize]; if GetFileVersionInfoW(PCWSTR(w.as_ptr()), None, n, b.as_mut_ptr() as _).is_err() { return own }
        let ask = |k: &str| { let (mut p, mut n) = (std::ptr::null_mut(), 0u32); (VerQueryValueW(b.as_ptr() as _, PCWSTR(wide(k).as_ptr()), &mut p, &mut n).as_bool() && n > 0).then_some((p, n)) };
        let Some((p, n)) = ask("\\VarFileInfo\\Translation").filter(|x| x.1 >= 4) else { return own }; let l = std::slice::from_raw_parts(p as *const u16, n as usize / 2);
        ask(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", l[0], l[1])).map(|(p, n)| text(std::slice::from_raw_parts(p as *const u16, n as usize)).trim().to_string()).filter(|s| !s.is_empty()).unwrap_or(own)
    }
}
/// 다른 프로그램이 아직 쓰고 있는 파일인지
pub fn busy(p: &Path) -> bool { use std::os::windows::fs::OpenOptionsExt; matches!(std::fs::OpenOptions::new().read(true).share_mode(0).open(p), Err(e) if matches!(e.raw_os_error(), Some(32 | 33))) }

/* ---------- 자동 실행과 파일 탐색기 우클릭 메뉴. 이 사용자의 설정에만 적습니다 ---------- */
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run"; const MENU: &str = "Software\\Classes\\AllFilesystemObjects\\shell\\MyFiles";
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
fn exe() -> Option<String> { Some(std::env::current_exe().ok()?.to_string_lossy().into_owned()) }
fn reg(e: windows_registry::Result<()>) -> Result<(), String> { e.map_err(|e| format!("other {e}")) }
pub fn boot_set(on: bool, quiet: bool) -> Result<(), String> { reg((|| { let k = CURRENT_USER.create(RUN)?; if on { k.set_string("My Files", format!("\"{}\"{}", exe().unwrap_or_default(), if quiet { " --hidden" } else { "" })) } else { let _ = k.remove_value("My Files"); Ok(()) } })()) }
/// (켜져 있는지, 창 없이 시작하는지)
pub fn boot_get() -> (bool, bool) { match CURRENT_USER.open(RUN).and_then(|k| k.get_string("My Files")) { Ok(s) => (true, s.ends_with("--hidden")), Err(_) => (false, true) } }
/// 메뉴를 적습니다. 비어 있으면 지웁니다. items는 (하는 일, 보일 말)
pub fn menu_set(title: &str, items: &[(String, String)]) -> Result<(), String> {
    if items.is_empty() { let _ = CURRENT_USER.remove_tree(MENU); return Ok(()) } let exe = exe().ok_or("other")?;
    // 켤 때마다 부르므로, 달라진 것이 없으면 레지스트리를 건드리지 않습니다.
    let sig = format!("{exe}|{title}|{items:?}"); if CURRENT_USER.open(MENU).and_then(|k| k.get_string("Sig")).is_ok_and(|s| s == sig) { return Ok(()) } let _ = CURRENT_USER.remove_tree(MENU);
    reg((|| {
        let k = CURRENT_USER.create(MENU)?; k.set_string("MUIVerb", title)?; k.set_string("Icon", format!("\"{exe}\",0"))?; k.set_string("SubCommands", "")?; k.set_string("MultiSelectModel", "Player")?;
        for (i, (id, name)) in items.iter().enumerate() { let s = CURRENT_USER.create(format!("{MENU}\\shell\\{i:02}{id}"))?; s.set_string("MUIVerb", name)?; s.set_string("MultiSelectModel", "Player")?; CURRENT_USER.create(format!("{MENU}\\shell\\{i:02}{id}\\command"))?.set_string("", format!("\"{exe}\" --do {id} \"%1\""))? } k.set_string("Sig", &sig)
    })())
}

/* ---------- 옮겨진 파일 찾기 ---------- */
fn peek(p: &Path) -> Option<HANDLE> {
    use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    // 정보만 읽으므로 온라인 전용 파일을 내려받지 않고, 다른 프로그램도 막지 않습니다.
    unsafe { CreateFileW(PCWSTR(long(p).as_ptr()), FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None).ok() }
}
fn number(h: HANDLE) -> Option<(u64, u64)> { let mut i = windows::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION::default(); unsafe { windows::Win32::Storage::FileSystem::GetFileInformationByHandle(h, &mut i).ok()? }; Some((i.dwVolumeSerialNumber as u64, (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64)) }
/// 드라이브 번호와 파일 번호. 폴더도 됩니다.
pub fn ident(p: &Path) -> Option<(u64, u64)> { let h = peek(p)?; let r = number(h); unsafe { let _ = CloseHandle(h); } r }
/// 같은 드라이브에서 이 번호를 가진 것의 지금 위치
pub fn by_id(near: &Path, id: (u64, u64)) -> Option<PathBuf> {
    use windows::Win32::Storage::FileSystem::{FileIdType, GetFinalPathNameByHandleW, OpenFileById, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GETFINALPATHNAMEBYHANDLE_FLAGS};
    if !here(near) { return None } let root = peek(near.ancestors().last()?)?;
    unsafe {
        let r = (|| {
            if number(root)?.0 != id.0 { return None } let d = FILE_ID_DESCRIPTOR { dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32, Type: FileIdType, Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: id.1 as i64 } };
            let h = OpenFileById(root, &d, FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, FILE_FLAG_BACKUP_SEMANTICS).ok()?;
            let mut b = vec![0u16; 32768]; let n = GetFinalPathNameByHandleW(h, &mut b, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) as usize; let _ = CloseHandle(h); if n == 0 || n >= b.len() { return None }
            Some(PathBuf::from(String::from_utf16_lossy(&b[..n]).trim_start_matches(r"\\?\")))
        })(); let _ = CloseHandle(root); r
    }
}

/* ---------- 사용 중인 파일 ---------- */
/// 이 파일들을 쓰고 있는 프로그램(번호, 이름). Windows의 다시 시작 관리자에게 묻습니다.
fn holders(l: &[PathBuf]) -> Vec<(u32, String)> {
    use windows::Win32::System::RestartManager::*;
    unsafe {
        let (mut s, mut key) = (0u32, [0u16; CCH_RM_SESSION_KEY as usize + 1]); if RmStartSession(&mut s, None, PWSTR(key.as_mut_ptr())).0 != 0 { return vec![] }
        let w: Vec<Vec<u16>> = l.iter().map(|p| wide(p)).collect(); let v: Vec<PCWSTR> = w.iter().map(|w| PCWSTR(w.as_ptr())).collect(); let mut out = vec![];
        if RmRegisterResources(s, Some(&v), None, None).0 == 0 {
            let (mut need, mut why) = (0u32, 0u32);
            for _ in 0..4 { let mut b = vec![RM_PROCESS_INFO::default(); need as usize]; let mut n = need; let e = RmGetList(s, &mut need, &mut n, (!b.is_empty()).then_some(b.as_mut_ptr()), &mut why).0; if e == 234 { need += 4; continue } if e == 0 { out = b.into_iter().take(n as usize).map(|p| (p.Process.dwProcessId, text(&p.strAppName))).collect() } break }
        }
        let _ = RmEndSession(s); let me = std::process::id(); out.retain(|p| p.0 != me); out
    }
}
/// 어느 파일을 누가 쓰는지. 쓰는 것이 없는 묶음은 한 번만 물어보고 넘깁니다.
pub fn using(l: &[PathBuf]) -> Vec<Using> {
    fn go(l: &[PathBuf], left: &mut u32, out: &mut Vec<(PathBuf, u32, String)>) { if l.is_empty() || *left == 0 { return } *left -= 1; let h = holders(l); if h.is_empty() { return } if l.len() == 1 { return out.extend(h.into_iter().map(|(p, n)| (l[0].clone(), p, n))) } let m = l.len() / 2; go(&l[..m], left, out); go(&l[m..], left, out) }
    let mut v = vec![]; go(l, &mut 400, &mut v); let mut known: std::collections::HashMap<u32, (String, i64)> = Default::default();
    v.into_iter().map(|(path, pid, name)| { let (app, at) = known.entry(pid).or_insert_with(|| { let p = process(pid); (p.0, p.1) }).clone(); Using { path, pid, app: if app.is_empty() { name } else { app }, at } }).collect()
}
/// 그 파일을 연 창을 앞으로 가져오거나(close = false), 닫아 달라고 합니다. 강제로 끝내지 않습니다.
pub fn ask_window(pid: u32, file: &Path, close: bool) -> Result<(), String> {
    use windows::Win32::{Foundation::{LPARAM, WPARAM}, UI::WindowsAndMessaging::{IsIconic, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, WM_CLOSE}};
    let l: Vec<Win> = windows_now().into_iter().filter(|w| w.pid == pid).collect(); let (n, s) = (file.file_name().unwrap_or_default().to_string_lossy().to_lowercase(), file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase());
    let own = l.iter().find(|w| w.title.to_lowercase().contains(&n)).or_else(|| l.iter().find(|w| w.title.to_lowercase().contains(&s)));
    // 다른 문서까지 닫지 않도록, 닫기는 이 파일의 창이거나 창이 하나뿐일 때만 부탁합니다. 바탕 화면(파일 탐색기)은 닫지 않습니다.
    let w = match own { Some(w) => w, None if !close || l.len() == 1 => l.first().ok_or("nowindow")?, None => return Err("manywin".into()) }; if close && l.iter().any(|w| w.title == "Program Manager") { return Err("nowindow".into()) }
    unsafe { let h = HWND(w.h as _); if close { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|e| why(&os(e))) } else { if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } let _ = SetForegroundWindow(h); Ok(()) } }
}
/// OneDrive: 항상 이 장치에 유지(keep) 또는 공간 확보. 파일의 표시만 바꾸고 나머지는 OneDrive가 합니다.
pub fn pin(p: &Path, keep: bool) -> Result<(), String> {
    use windows::Win32::Storage::FileSystem::{GetFileAttributesW, SetFileAttributesW, FILE_FLAGS_AND_ATTRIBUTES}; let w = long(p); let (pin, free) = (0x80000u32, 0x100000u32);
    unsafe { let a = GetFileAttributesW(PCWSTR(w.as_ptr())); if a == u32::MAX { return Err(why(&io::Error::last_os_error())) } let b = if keep { a & !free | pin } else { a & !pin | free }; if a == b { return Ok(()) } SetFileAttributesW(PCWSTR(w.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(b)).map_err(|e| why(&os(e))) }
}
pub fn pc() -> String { std::env::var("COMPUTERNAME").unwrap_or_default() }

/// 작업 표시줄에 쓸 그림을 창에 직접 붙입니다. 붙이지 않으면 설치하고 처음 열 때 기본 그림이 나옵니다.
pub fn window_icon(window: isize) {
    use windows::Win32::{Foundation::{HWND, LPARAM, WPARAM}, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
    unsafe {
        let Ok(m) = GetModuleHandleW(None) else { return }; let w = HWND(window as _);
        for (kind, x, y) in [(ICON_BIG, SM_CXICON, SM_CYICON), (ICON_SMALL, SM_CXSMICON, SM_CYSMICON)] {
            if let Ok(i) = LoadImageW(Some(m.into()), windows_core::PCWSTR(32512 as _), IMAGE_ICON, GetSystemMetrics(x), GetSystemMetrics(y), LR_SHARED) { SendMessageW(w, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(i.0 as isize))); }
        }
    }
}
