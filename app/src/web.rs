//! 창 만들기. 화면은 프로그램에 든 파일만 보여 주므로, 화면을 그리는 WebView2가 스스로 인터넷에 연결하는 길을 막습니다.
//! 오류로 멈췄을 때 WebView2가 메모리 내용을 Microsoft로 보내는 것도 끕니다(파일 이름이 들어 있을 수 있습니다).
use crate::App;
use std::thread;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

type Builder<'a> = WebviewWindowBuilder<'a, tauri::Wry, AppHandle>;
/// 창은 다른 스레드에서 만듭니다. 알림 영역이나 두 번째 실행이 부르는 자리(화면 스레드)에서 바로 만들면 Windows에서는 빈 창인 채로 멈춥니다.
pub fn window(app: &AppHandle, label: &'static str, page: &'static str, set: impl FnOnce(Builder) -> Builder + Send + 'static, then: impl FnOnce(&WebviewWindow) + Send + 'static) {
    let app = app.clone(); thread::spawn(move || {
        let b = set(WebviewWindowBuilder::new(&app, label, WebviewUrl::App(page.into())).title("Filebrook").center().decorations(false));
        #[cfg(windows)] let b = {
            // 준비가 안 되더라도 창은 열고(인터넷 연결은 똑같이 막습니다), 까닭을 남깁니다.
            let bad = app.state::<App>().dir.join("web.err"); match win::environment(&app) { Ok(e) => { let _ = std::fs::remove_file(bad); b.with_environment(e) } Err(e) => { let _ = std::fs::write(bad, e); b.additional_browser_args(win::ARGS) } }
        };
        if let Ok(w) = b.build() { then(&w) }
    });
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::sync::mpsc;
    use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*};
    use windows::{core::{HSTRING, PCWSTR}, Win32::{Foundation::E_POINTER, System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED}}};

    /// 앞의 줄은 Tauri가 원래 쓰는 것이고, 나머지는 스스로 하는 연결을 끄고 어떤 주소도 찾지 못하게 하는 것입니다.
    pub const ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
        --disable-background-networking --disable-component-update --disable-domain-reliability --no-pings --no-proxy-server --host-resolver-rules=\"MAP * ~NOTFOUND\"";
    struct Env(ICoreWebView2Environment);
    /// 만들기와 쓰기는 모두 화면 스레드에서 하고, 여기서는 건네주기만 합니다.
    unsafe impl Send for Env {}
    impl Env { fn take(self) -> ICoreWebView2Environment { self.0 } }

    pub fn environment(app: &AppHandle) -> Result<ICoreWebView2Environment, String> {
        let dir = HSTRING::from(app.state::<App>().dir.as_path()); let (tx, rx) = mpsc::channel();
        app.run_on_main_thread(move || { let _ = tx.send(make(&dir).map(Env).map_err(|e| format!("{e:?}"))); }).map_err(|e| e.to_string())?; rx.recv().map_err(|e| e.to_string())?.map(Env::take)
    }
    fn make(dir: &HSTRING) -> Result<ICoreWebView2Environment, webview2_com::Error> {
        let o = CoreWebView2EnvironmentOptions::default(); let (tx, rx) = mpsc::channel();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); o.set_additional_browser_arguments(ARGS.into()); o.set_language(filebrook_core::sys::language()); o.set_is_custom_crash_reporting_enabled(true);
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), dir, &ICoreWebView2EnvironmentOptions::from(o), &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |e, env| { let _ = tx.send(e.and_then(|_| env.ok_or_else(|| E_POINTER.into()))); Ok(()) })))?
        }
        Ok(webview2_com::wait_with_pump(rx)??)
    }
}

/// Store 버전: WebView2가 없으면 창을 만들 수 없으므로 내려받을 곳을 안내하고 끝냅니다. (GitHub 버전은 설치 프로그램이 설치합니다.)
pub fn missing() {
    let l = filebrook_core::sys::language(); let text = match l.split('-').next().unwrap_or("") {
        "ko" => "이 프로그램을 실행하려면 Microsoft Edge WebView2 런타임이 필요합니다.\n\n확인을 누르면 Microsoft의 다운로드 페이지가 열립니다. 설치한 후 다시 실행하세요.",
        "ja" => "このプログラムを実行するには Microsoft Edge WebView2 ランタイムが必要です。\n\n[OK] をクリックすると Microsoft のダウンロード ページが開きます。インストール後にもう一度実行してください。",
        "th" => "ต้องมี Microsoft Edge WebView2 Runtime จึงจะเรียกใช้โปรแกรมนี้ได้\n\nคลิก ตกลง เพื่อเปิดหน้าดาวน์โหลดของ Microsoft แล้วเรียกใช้โปรแกรมอีกครั้งหลังจากติดตั้ง",
        "es" => "Este programa necesita Microsoft Edge WebView2 Runtime.\n\nSeleccione Aceptar para abrir la página de descarga de Microsoft. Después de instalarlo, inicie el programa de nuevo.",
        "id" => "Program ini memerlukan Microsoft Edge WebView2 Runtime.\n\nPilih OK untuk membuka halaman unduhan Microsoft. Setelah menginstalnya, jalankan program lagi.",
        _ => "This program requires the Microsoft Edge WebView2 Runtime.\n\nSelect OK to open the Microsoft download page. After installing it, start the program again.",
    };
    if filebrook_core::store::warn("Filebrook", text) { let _ = filebrook_core::sys::open(std::path::Path::new("https://go.microsoft.com/fwlink/p/?LinkId=2124703")); }
}
