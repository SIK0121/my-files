//! Microsoft Store 버전의 파일 탐색기 우클릭 메뉴. Windows가 별도의 프로세스(dllhost)에서 불러 메뉴를 물어보고, 고르면 프로그램을 --do로 실행합니다.
//! 제목과 항목은 프로그램이 설정 폴더에 적어 둔 menu.txt를 따릅니다. 파일이 없거나 항목이 없으면 메뉴를 숨깁니다. 고른 파일은 읽거나 바꾸지 않습니다.
#![cfg(windows)]
use std::{cell::Cell, ffi::c_void, os::windows::ffi::OsStringExt, path::PathBuf, sync::atomic::{AtomicUsize, Ordering::SeqCst}};
use windows::{core::{implement, w, Interface, Ref, Result, BOOL, GUID, HRESULT, HSTRING, PCWSTR, PWSTR}, Win32::{
    Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, ERROR_SUCCESS, E_FAIL, E_NOTIMPL, E_POINTER, HMODULE, S_FALSE, S_OK},
    Storage::Packaging::Appx::GetCurrentPackageFamilyName,
    System::{Com::{CoCreateInstance, CoTaskMemFree, IBindCtx, IClassFactory, IClassFactory_Impl, CLSCTX_ALL}, LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT}},
    UI::{Shell::{ApplicationActivationManager, IApplicationActivationManager, IEnumExplorerCommand, IEnumExplorerCommand_Impl, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray, SHStrDupW, AO_NONE, ECF_DEFAULT, ECF_HASSUBCOMMANDS, ECS_ENABLED, ECS_HIDDEN, SIGDN_FILESYSPATH}, WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY}},
}};

/// 매니페스트의 com:Class, desktop5:Verb와 같은 값
pub const ID: GUID = GUID::from_u128(0x7c0e4b52_3f1d_4c86_9a57_d2b18e6f40a3);
/// 이 DLL과 같은 폴더에 있는 프로그램. 아이콘만 씁니다.
const EXE: &str = "my-files.exe";
/// 프로그램의 설정 폴더 이름(tauri.conf.json의 identifier)
const DATA: &str = "io.github.sik0121.myfiles";
/// 매니페스트의 Application Id
const APP: &str = "App";
/// 한 번에 넘길 수 있는 명령줄의 길이(Windows의 한계는 32,767자)
const LONG: usize = 30_000;

/// 살아 있는 개체의 수. 0이면 Windows가 DLL을 내릴 수 있습니다.
static LIVE: AtomicUsize = AtomicUsize::new(0);
struct Live; impl Live { fn new() -> Live { LIVE.fetch_add(1, SeqCst); Live } } impl Drop for Live { fn drop(&mut self) { LIVE.fetch_sub(1, SeqCst); } }

/// (제목, [(하는 일, 보일 말)])
fn menu() -> Option<(String, Vec<(String, String)>)> {
    let s = std::fs::read_to_string(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(DATA).join("menu.txt")).ok()?; let mut l = s.lines();
    let title = l.next()?.to_string(); let items: Vec<_> = l.filter_map(|x| x.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect(); (!items.is_empty()).then_some((title, items))
}
fn text(s: &str) -> Result<PWSTR> { unsafe { SHStrDupW(&HSTRING::from(s)) } }
fn icon() -> Option<String> {
    let (mut m, mut b) = (HMODULE::default(), [0u16; 1024]);
    let n = unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(&LIVE as *const _ as *const u16), &mut m).ok()?; GetModuleFileNameW(Some(m), &mut b) } as usize;
    Some(format!("{},0", PathBuf::from(std::ffi::OsString::from_wide(&b[..n])).with_file_name(EXE).display()))
}

/// None은 맨 위 메뉴, Some은 그 안의 항목
#[implement(IExplorerCommand)]
struct Item { one: Option<(String, String)>, _live: Live }
fn item(one: Option<(String, String)>) -> IExplorerCommand { Item { one, _live: Live::new() }.into() }
impl IExplorerCommand_Impl for Item_Impl {
    fn GetTitle(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> { match &self.one { Some(x) => text(&x.1), None => text(&menu().ok_or(E_FAIL)?.0) } }
    fn GetIcon(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> { if self.one.is_some() { return Err(E_NOTIMPL.into()) } text(&icon().ok_or(E_FAIL)?) }
    fn GetToolTip(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> { Err(E_NOTIMPL.into()) }
    fn GetCanonicalName(&self) -> Result<GUID> { Ok(if self.one.is_some() { GUID::zeroed() } else { ID }) }
    fn GetState(&self, _: Ref<IShellItemArray>, _: BOOL) -> Result<u32> { Ok(if self.one.is_some() || menu().is_some() { ECS_ENABLED.0 } else { ECS_HIDDEN.0 } as u32) }
    fn GetFlags(&self) -> Result<u32> { Ok(if self.one.is_some() { ECF_DEFAULT.0 } else { ECF_HASSUBCOMMANDS.0 } as u32) }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> { if self.one.is_some() { return Err(E_NOTIMPL.into()) } Ok(Items { l: menu().map(|m| m.1).unwrap_or_default(), at: Cell::new(0), _live: Live::new() }.into()) }
    fn Invoke(&self, l: Ref<IShellItemArray>, _: Ref<IBindCtx>) -> Result<()> { let (Some((what, _)), Some(l)) = (&self.one, l.as_ref()) else { return Ok(()) }; run(what, &paths(l)?) }
}
/// 실제 파일이 아닌 항목(제어판 같은 것)은 건너뜁니다.
fn paths(l: &IShellItemArray) -> Result<Vec<String>> {
    unsafe { let mut v = vec![]; for i in 0..l.GetCount()? { if let Ok(p) = l.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH) { if let Ok(s) = p.to_string() { v.push(s) } CoTaskMemFree(Some(p.0 as *const c_void)) } } Ok(v) }
}
/// 많이 골라 명령줄에 다 들어가지 않으면 나누어 부르고, 프로그램이 다시 모읍니다.
fn lines(what: &str, l: &[String]) -> Vec<String> {
    let mut v: Vec<String> = vec![]; let mut n = 0;
    // 경로가 \로 끝나면(드라이브) 뒤의 따옴표가 글자로 읽히므로 하나 더 붙입니다.
    for p in l { let a = format!(" \"{p}{}\"", if p.ends_with('\\') { "\\" } else { "" }); let k = a.encode_utf16().count(); if v.is_empty() || n + k > LONG { v.push(format!("--do {what}")); n = 0 } n += k; v.last_mut().unwrap().push_str(&a) } v
}
fn run(what: &str, l: &[String]) -> Result<()> {
    let (mut b, mut n) = ([0u16; 256], 256u32); if unsafe { GetCurrentPackageFamilyName(&mut n, Some(PWSTR(b.as_mut_ptr()))) } != ERROR_SUCCESS { return Err(E_FAIL.into()) }
    let id = HSTRING::from(format!("{}!{APP}", String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)])));
    unsafe { let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?; let _ = AllowSetForegroundWindow(ASFW_ANY); for a in lines(what, l) { m.ActivateApplication(&id, &HSTRING::from(a), AO_NONE)?; } } Ok(())
}

#[implement(IEnumExplorerCommand)]
struct Items { l: Vec<(String, String)>, at: Cell<usize>, _live: Live }
impl IEnumExplorerCommand_Impl for Items_Impl {
    fn Next(&self, n: u32, out: *mut Option<IExplorerCommand>, got: *mut u32) -> HRESULT {
        if out.is_null() { return E_POINTER } let at = self.at.get(); let k = (n as usize).min(self.l.len().saturating_sub(at));
        unsafe { for i in 0..n as usize { out.add(i).write((i < k).then(|| item(Some(self.l[at + i].clone())))) } if !got.is_null() { *got = k as u32 } } self.at.set(at + k); if k == n as usize { S_OK } else { S_FALSE }
    }
    fn Skip(&self, n: u32) -> Result<()> { self.at.set((self.at.get() + n as usize).min(self.l.len())); Ok(()) }
    fn Reset(&self) -> Result<()> { self.at.set(0); Ok(()) }
    fn Clone(&self) -> Result<IEnumExplorerCommand> { Ok(Items { l: self.l.clone(), at: self.at.clone(), _live: Live::new() }.into()) }
}

#[implement(IClassFactory)]
struct Factory;
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<windows::core::IUnknown>, iid: *const GUID, out: *mut *mut c_void) -> Result<()> { if outer.is_some() { return Err(CLASS_E_NOAGGREGATION.into()) } unsafe { item(None).query(iid, out).ok() } }
    fn LockServer(&self, on: BOOL) -> Result<()> { if on.as_bool() { LIVE.fetch_add(1, SeqCst); } else { LIVE.fetch_sub(1, SeqCst); } Ok(()) }
}
#[no_mangle]
unsafe extern "system" fn DllGetClassObject(class: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if class.is_null() || iid.is_null() || out.is_null() { return E_POINTER } *out = std::ptr::null_mut(); if *class != ID { return CLASS_E_CLASSNOTAVAILABLE } IClassFactory::from(Factory).query(iid, out)
}
#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT { if LIVE.load(SeqCst) == 0 { S_OK } else { S_FALSE } }
