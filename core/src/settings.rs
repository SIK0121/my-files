//! 설정 파일. 화면이 정한 값을 그대로 보관하고, 망가진 파일은 옆에 남겨 둔 뒤 새로 시작합니다.
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};
use std::{fs, io, path::Path};

pub fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(b) = fs::read(path) else { return T::default() };
    serde_json::from_slice(&b).unwrap_or_else(|_| { let _ = fs::rename(path, path.with_extension("bad")); T::default() })
}
/// 1.0.0까지의 이름(My Files)으로 저장된 알림 영역 메뉴와 자동 백업 파일 이름은 새 이름으로 바꿔 읽습니다.
pub fn load(path: &Path) -> Value {
    let mut v = Value::Object(read::<Map<String, Value>>(path));
    for p in ["/tray_text/0", "/autobk/name"] { if let Some(Value::String(s)) = v.pointer_mut(p) { *s = s.replace("My Files", "Filebrook").replace("MyFiles", "Filebrook") } } v
}
pub fn save(path: &Path, v: &impl Serialize) -> io::Result<()> { crate::index::write_safely(path, &serde_json::to_vec_pretty(v)?) }
