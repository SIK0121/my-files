//! Microsoft Store 버전(MSIX)에서만 다른 것. GitHub 버전에서는 ON이 false이고 나머지는 쓰지 않습니다.
//! 패키지로 설치한 프로그램이 레지스트리에 적은 것은 Windows에 보이지 않으므로, 우클릭 메뉴와 자동 실행은 매니페스트에 등록한 것을 켜고 끕니다.
use std::path::PathBuf;

pub const ON: bool = cfg!(feature = "store");
/// 매니페스트(store/AppxManifest.xml)에 적은 시작 작업의 이름
pub const TASK: &str = "Startup";

/// 바로 아래에 새로 만든 것을 Windows가 이 프로그램의 전용 위치로 돌리는 폴더: (폴더, 전용 위치). 전용 위치는 제거할 때 지워집니다.
#[cfg(all(windows, feature = "store"))]
pub fn apart() -> Vec<(PathBuf, PathBuf)> {
    let (Some(local), Some(roam), Some(f)) = (std::env::var_os("LOCALAPPDATA").map(PathBuf::from), std::env::var_os("APPDATA").map(PathBuf::from), win::family()) else { return vec![] };
    let at = local.join("Packages").join(f).join("LocalCache"); let (l, r) = (at.join("Local"), at.join("Roaming")); let menu = "Microsoft\\Windows\\Start Menu\\Programs";
    vec![(local.join("Microsoft"), l.join("Microsoft")), (local, l), (roam.join("Microsoft"), r.join("Microsoft")), (roam.join("Microsoft\\Windows"), r.join("Microsoft\\Windows")), (roam.join("Microsoft\\Windows\\Start Menu"), r.join("Microsoft\\Windows\\Start Menu")), (roam.join(menu), r.join(menu)), (roam, r)]
}
#[cfg(not(all(windows, feature = "store")))]
pub fn apart() -> Vec<(PathBuf, PathBuf)> { vec![] }

/// 전용 위치에 있는 파일이면 그 실제 주소
pub fn real(p: PathBuf) -> PathBuf { apart().iter().filter_map(|(a, b)| Some(b.join(p.strip_prefix(a).ok()?))).find(|x| x.is_file()).unwrap_or(p) }

#[cfg(all(windows, feature = "store"))]
pub use win::{boot_get, boot_set, booted, warn};
#[cfg(all(windows, feature = "store"))]
mod win {
    use super::TASK;
    use windows::{core::{HSTRING, PWSTR}, ApplicationModel::{Activation::ActivationKind, AppInstance, StartupTask, StartupTaskState as S}, Win32::{Foundation::ERROR_SUCCESS, Storage::Packaging::Appx::GetCurrentPackageFamilyName, UI::WindowsAndMessaging::{MessageBoxW, IDOK, MB_ICONINFORMATION, MB_OKCANCEL, MB_SETFOREGROUND}}};

    pub fn family() -> Option<String> { let (mut b, mut n) = ([0u16; 256], 256u32); unsafe { (GetCurrentPackageFamilyName(&mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)])) } }
    /// WinRT는 스레드마다 준비가 필요하므로 일하는 스레드를 따로 씁니다.
    fn task<T: Send + 'static>(f: impl FnOnce(StartupTask) -> windows::core::Result<T> + Send + 'static) -> Result<T, String> { std::thread::spawn(move || StartupTask::GetAsync(&HSTRING::from(TASK)).and_then(|t| t.join()).and_then(f)).join().map_err(|_| "other".to_string())?.map_err(|e| format!("other {e}")) }
    pub fn boot_get() -> bool { task(|t| t.State()).is_ok_and(|s| matches!(s, S::Enabled | S::EnabledByPolicy)) }
    /// 사용자가 Windows 설정에서 끈 것은 프로그램이 다시 켤 수 없습니다(bootuser).
    pub fn boot_set(on: bool) -> Result<(), String> {
        let s = task(move |t| { if on { t.RequestEnableAsync()?.join() } else { t.Disable()?; t.State() } })?;
        match (on, s) { (true, S::Enabled | S::EnabledByPolicy) => Ok(()), (true, S::DisabledByUser) => Err("bootuser".into()), (false, S::Enabled | S::EnabledByPolicy) | (true, _) => Err("other".into()), _ => Ok(()) }
    }
    /// Windows를 시작할 때 자동으로 실행된 것인지
    pub fn booted() -> bool { std::thread::spawn(|| AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind()).is_ok_and(|k| k == ActivationKind::StartupTask)).join().unwrap_or(false) }
    /// 창을 만들 수 없을 때의 안내. 확인을 누르면 true
    pub fn warn(title: &str, text: &str) -> bool { unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), MB_OKCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND) == IDOK } }
}
#[cfg(not(all(windows, feature = "store")))]
mod other { pub fn boot_get() -> bool { false } pub fn boot_set(_: bool) -> Result<(), String> { Err("other".into()) } pub fn booted() -> bool { false } pub fn warn(_: &str, _: &str) -> bool { false } }
#[cfg(not(all(windows, feature = "store")))]
pub use other::*;
