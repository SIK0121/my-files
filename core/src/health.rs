//! 드라이브 상태: 드라이브가 스스로 기록한 값(S.M.A.R.T.)을 읽어 정상, 주의, 위험으로 나눕니다. 드라이브에는 아무것도 쓰지 않습니다.
use serde::Serialize;

/// level: ok, warn, bad, none(확인할 수 없음). why는 심한 것부터 적습니다.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Health {
    pub level: &'static str, pub why: Vec<&'static str>, pub model: String, #[serde(rename = "type")] pub kind: String,
    /** 섭씨 */ pub temp: Option<i32>, pub hours: Option<u64>, /** 예상 남은 수명(%) */ pub life: Option<u8>, /** 예비 공간(%) */ pub spare: Option<u8>,
    /** 재할당된 섹터 */ pub realloc: Option<u64>, /** 보류 중인 섹터 */ pub pend: Option<u64>, /** 복구할 수 없는 섹터 */ pub lost: Option<u64>, /** 데이터 오류 */ pub errors: Option<u64>,
}
impl Default for Health { fn default() -> Self { Health { level: "none", why: vec![], model: String::new(), kind: String::new(), temp: None, hours: None, life: None, spare: None, realloc: None, pend: None, lost: None, errors: None } } }

const BAD: [&str; 4] = ["predict", "spare", "weak", "readonly"];
pub fn rank(level: &str) -> u8 { match level { "bad" => 2, "warn" => 1, _ => 0 } }
impl Health {
    fn judge(mut self) -> Self { self.why.sort_by_key(|w| !BAD.contains(w)); self.level = match self.why.first() { None => "ok", Some(w) if BAD.contains(w) => "bad", _ => "warn" }; self }
}
fn num(b: &[u8]) -> u64 { b.iter().rev().fold(0u64, |a, x| a << 8 | *x as u64) }

/// NVMe SSD가 돌려준 상태 기록(로그 페이지 2, 512바이트)
pub fn nvme(b: &[u8]) -> Option<Health> {
    // 가상 드라이브는 모두 0으로 채워 돌려주기도 합니다.
    if b.len() < 512 || b[1..200].iter().all(|x| *x == 0) { return None }
    let (warn, used, errors, kelvin) = (b[0], b[5], num(&b[160..168]), num(&b[1..3]) as i32); let life = 100 - used.min(100);
    let why = [(warn & 1 != 0, "spare"), (warn & 4 != 0, "weak"), (warn & 8 != 0, "readonly"), (warn & 2 != 0, "heat"), (errors > 0, "error"), (life <= 10, "worn")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
    Some(Health { why, temp: (kelvin > 0).then_some(kelvin - 273), hours: Some(num(&b[128..136])), life: Some(life), spare: Some(b[3].min(100)), errors: Some(errors), ..Default::default() }.judge())
}

/// SATA 드라이브의 상태 기록(512바이트). predict는 드라이브가 고장을 예측했는지입니다.
pub fn ata(predict: bool, b: &[u8]) -> Option<Health> {
    let mut h = Health::default(); let mut any = false;
    // 2바이트 뒤부터 12바이트씩 30칸: 번호, 표시(2), 현재 값, 최저 값, 원래 값(6), 예비
    for a in b.get(2..362).unwrap_or_default().chunks_exact(12) {
        let raw = &a[5..11]; if a[0] != 0 { any = true }
        // 원래 값의 뒤쪽 바이트에 다른 값을 함께 넣는 제조사가 있어, 뜻이 정해진 앞쪽만 읽습니다.
        match a[0] { 5 => h.realloc = Some(num(&raw[..2])), 9 => h.hours = Some(num(&raw[..3])), 194 => h.temp = Some(raw[0] as i32), 190 if h.temp.is_none() => h.temp = Some(raw[0] as i32), 197 => h.pend = Some(num(&raw[..4])), 198 => h.lost = Some(num(&raw[..4])), _ => {} }
    }
    if !any && !predict { return None } h.temp = h.temp.filter(|t| (1..=120).contains(t));
    if predict { h.why.push("predict") } if [h.realloc, h.pend, h.lost].into_iter().flatten().any(|n| n > 0) { h.why.push("sector") } Some(h.judge())
}

/// STORAGE_DEVICE_DESCRIPTOR에서 모델 이름과 연결 방식을 꺼냅니다.
pub fn device(b: &[u8]) -> (String, u32) {
    let at = |i: usize| b.get(i..i + 4).map(num).unwrap_or(0) as usize;
    let text = |o: usize| if o == 0 || o >= b.len() { String::new() } else { String::from_utf8_lossy(&b[o..b[o..].iter().position(|c| *c == 0).map_or(b.len(), |n| o + n)]).trim().to_string() };
    let (v, p) = (text(at(12)), text(at(16))); (if v.is_empty() || v == "NVMe" || v == "ATA" || p.starts_with(&v) { p } else { format!("{v} {p}") }.trim().to_string(), at(28) as u32)
}
/// 화면에 적을 종류. bus: 3 ATA, 7 USB, 11 SATA, 17 NVMe
pub fn kind(bus: u32, nvme: bool, spins: Option<bool>) -> String {
    let b = match bus { _ if nvme => "NVMe ", 17 => "NVMe ", 3 | 11 => "SATA ", 7 => "USB ", _ => "" };
    match spins { _ if nvme || bus == 17 => "NVMe SSD".into(), Some(true) => if bus == 7 { "USB HDD".into() } else { "HDD".into() }, Some(false) => format!("{b}SSD"), None => b.trim().into() }
}

/// 드라이브 하나가 여러 장치에 걸쳐 있으면 가장 나쁜 것을 보여 줍니다.
pub fn worst(l: Vec<Health>) -> Health { l.into_iter().reduce(|a, b| if rank(b.level) > rank(a.level) || a.level == "none" { b } else { a }).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    fn log(f: impl Fn(&mut [u8])) -> Health { let mut b = vec![0u8; 512]; b[1..3].copy_from_slice(&315u16.to_le_bytes()); b[3] = 100; b[4] = 10; b[5] = 3; b[128..130].copy_from_slice(&8214u16.to_le_bytes()); f(&mut b); nvme(&b).unwrap() }
    #[test]
    fn nvme_log() {
        let h = log(|_| {}); assert_eq!((h.level, h.temp, h.hours, h.life, h.spare, h.errors), ("ok", Some(42), Some(8214), Some(97), Some(100), Some(0)));
        assert_eq!(log(|b| b[5] = 90).why, ["worn"]); assert_eq!(log(|b| b[5] = 255).life, Some(0)); assert_eq!(log(|b| b[160] = 2).level, "warn"); assert_eq!(log(|b| b[0] = 2).why, ["heat"]);
        let h = log(|b| { b[0] = 1 | 2 | 4 | 8; b[5] = 100 }); assert_eq!((h.level, h.why), ("bad", vec!["spare", "weak", "readonly", "heat", "worn"])); assert!(nvme(&[0; 512]).is_none() && nvme(&[1; 20]).is_none());
    }
    #[test]
    fn ata_log() {
        let make = |l: &[(u8, [u8; 6])]| { let mut b = vec![0u8; 512]; b[0] = 16; for (i, (id, raw)) in l.iter().enumerate() { let o = 2 + i * 12; b[o] = *id; b[o + 3] = 100; b[o + 5..o + 11].copy_from_slice(raw) } b };
        let good = [(5, [0; 6]), (9, [0x10, 0x27, 0, 0x55, 0, 0]), (194, [38, 0, 20, 0, 45, 0]), (197, [0; 6]), (198, [0; 6])]; let h = ata(false, &make(&good)).unwrap(); assert_eq!((h.level, h.hours, h.temp, h.realloc, h.pend, h.life), ("ok", Some(10000), Some(38), Some(0), Some(0), None));
        let mut l = good; l[3].1[0] = 8; let h = ata(false, &make(&l)).unwrap(); assert_eq!((h.level, h.why.clone(), h.pend), ("warn", vec!["sector"], Some(8))); assert_eq!(ata(true, &make(&l)).unwrap().why, ["predict", "sector"]);
        assert!(ata(false, &[0; 512]).is_none()); assert_eq!(ata(true, &[0; 512]).unwrap().level, "bad");
    }
    #[test]
    fn names() {
        let mut b = vec![0u8; 100]; b[16] = 40; b[28] = 17; b[40..58].copy_from_slice(b"Samsung SSD 990   "); assert_eq!(device(&b), ("Samsung SSD 990".into(), 17));
        assert_eq!((kind(17, true, None), kind(8, true, Some(false)), kind(11, false, Some(false)), kind(11, false, Some(true)), kind(7, false, Some(true)), kind(14, false, None)), ("NVMe SSD".into(), "NVMe SSD".into(), "SATA SSD".into(), "HDD".into(), "USB HDD".into(), "".into()));
        assert_eq!(worst(vec![Health::default(), log(|_| {}), log(|b| b[5] = 95)]).level, "warn"); assert_eq!(worst(vec![]).level, "none");
    }
}
