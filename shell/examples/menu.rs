//! 시험용: 파일 탐색기처럼 등록된 우클릭 메뉴를 불러 내용을 적고, 고르면 실행합니다. menu.exe <하는 일의 보일 말 또는 -> <파일>... (@파일이면 그 파일에 적힌 줄마다 하나)
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::{core::{GUID, HSTRING, PWSTR}, Win32::{System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED}, UI::Shell::{Common::ITEMIDLIST, IExplorerCommand, SHCreateShellItemArrayFromIDLists, SHParseDisplayName}}};
    let mut a: Vec<String> = std::env::args().skip(1).collect(); if let Some(f) = a[1].strip_prefix('@') { let l = std::fs::read_to_string(f).unwrap(); a.truncate(1); a.extend(l.lines().map(String::from)) } let say = |s: windows::core::Result<PWSTR>| s.map(|p| unsafe { p.to_string() }.unwrap_or_default()).unwrap_or_else(|e| format!("({e})"));
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?; let mut l: Vec<*const ITEMIDLIST> = vec![]; for p in &a[1..] { let mut i = std::ptr::null_mut(); SHParseDisplayName(&HSTRING::from(p), None, &mut i, 0, None)?; l.push(i) } let f = SHCreateShellItemArrayFromIDLists(&l)?;
        let c: IExplorerCommand = CoCreateInstance(&GUID::from_u128(0x7c0e4b52_3f1d_4c86_9a57_d2b18e6f40a3), None, CLSCTX_LOCAL_SERVER)?; println!("상태 {} 표시 {}", c.GetState(&f, true)?, c.GetFlags()?); if c.GetState(&f, true)? == 2 { return Ok(()) }
        println!("제목 {}\n아이콘 {}", say(c.GetTitle(&f)), say(c.GetIcon(&f))); let e = c.EnumSubCommands()?;
        loop { let mut x = [None]; let mut n = 0; let _ = e.Next(&mut x, Some(&mut n)); let Some(x) = x[0].take() else { break }; let s = say(x.GetTitle(&f)); println!("항목 {s}"); if s == a[0] { x.Invoke(&f, None)?; println!("실행함") } }
    } Ok(())
}
