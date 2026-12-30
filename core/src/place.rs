//! 좌표를 지역 이름으로 바꿉니다. 프로그램에 들어 있는 표만 쓰며, 좌표는 이 PC 밖으로 나가지 않습니다. 표는 places/make.js로 만듭니다.
use serde::Serialize;

static CITIES: &[u8] = include_bytes!("../places/cities.bin");
static CITY: &str = include_str!("../places/cities.txt");
static ADMIN: &str = include_str!("../places/admin.txt");
static KOREA: &[u8] = include_bytes!("../places/korea.bin");
static TOWN: &str = include_str!("../places/korea.txt");

/// 나라 부호와 지역 이름. 가까운 곳이 없으면 이름은 비우고 좌표만 줍니다.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Place { pub cc: String, pub area: String, pub town: String, pub lat: f64, pub lon: f64 }

fn i24(b: &[u8]) -> i32 { i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8 }
fn u16le(b: &[u8]) -> usize { u16::from_le_bytes([b[0], b[1]]) as usize }
const KM: f64 = 111.2;

pub fn find(lat: f64, lon: f64, lang: &str) -> Place {
    let col = ["en", "ko", "ja", "th", "es", "id"].iter().position(|l| *l == lang).unwrap_or(0); let c = lat.to_radians().cos();
    let put = |cc: &str, area: &str, town: &str| Place { cc: cc.into(), area: area.into(), town: town.into(), lat, lon };
    let korea = (32.5..39.5).contains(&lat) && (124. ..132.5).contains(&lon); let (inside, edge) = if korea { border(lat, lon, c) } else { (None, (f64::MAX, 0)) };
    let korean = |i: usize| { let l: Vec<&str> = TOWN.lines().nth(i).unwrap_or_default().split('\t').collect(); let g = |k: usize| l.get(k).copied().unwrap_or(""); match col { 1 => put("KR", g(1), g(4)), 2 => put("KR", g(2), g(3)), _ => put("KR", g(0), g(3)) } };
    if let Some(i) = inside { return korean(i) }
    let (mut best, mut at) = (f64::MAX, 0);
    for (i, b) in CITIES.chunks_exact(8).enumerate() { let (y, mut x) = (i24(b) as f64 / 1e4 - lat, (i24(&b[3..]) as f64 / 1e4 - lon).abs()); if x > 180. { x = 360. - x } let d = y * y + (x * c).powi(2); if d < best { best = d; at = i } }
    let km = best.sqrt() * KM;
    // 바닷가나 배 위에서 찍은 사진은 경계선 밖에 있을 수 있습니다.
    if edge.0 * KM < km.min(20.) { return korean(edge.1) }
    if km > 150. { return put("", "", "") }
    let pick = |l: &str, from: usize| { let v: Vec<&str> = l.split('\t').collect(); let g = |k: usize| v.get(from + k).copied().unwrap_or(""); if g(col).is_empty() { g(0) } else { g(col) }.to_string() };
    let area = ADMIN.lines().nth(u16le(&CITIES[at * 8 + 6..])).unwrap_or_default();
    put(area.split('\t').next().unwrap_or(""), &pick(area, 1), &if km > 50. { String::new() } else { pick(CITY.lines().nth(at).unwrap_or_default(), 0) })
}

/// 경계선을 한 번 훑어 좌표가 들어 있는 시군구와, 가장 가까운 경계의 거리와 시군구를 찾습니다.
fn border(lat: f64, lon: f64, c: f64) -> (Option<usize>, (f64, usize)) {
    let mut odd = vec![false; TOWN.lines().count()]; let mut near = (f64::MAX, 0); let mut b = KOREA;
    while b.len() >= 6 {
        let (one, two, n) = (u16le(b), u16le(&b[2..]), u16le(&b[4..])); let (mut cross, mut last) = (false, None::<(f64, f64)>);
        for p in b[6..6 + n * 6].chunks_exact(6) {
            let (y, x) = (i24(p) as f64 / 1e4 - lat, (i24(&p[3..]) as f64 / 1e4 - lon) * c);
            if let Some((py, px)) = last { let (dy, dx): (f64, f64) = (y - py, x - px); if (py > 0.) != (y > 0.) && px - py * dx / dy > 0. { cross = !cross } let z = dx * dx + dy * dy; let u = if z == 0. { 0. } else { (-(px * dx + py * dy) / z).clamp(0., 1.) }; let d = (px + u * dx).hypot(py + u * dy); if d < near.0 { near = (d, one) } }
            last = Some((y, x));
        }
        if cross { odd[one] ^= true; if let Some(o) = odd.get_mut(two) { *o ^= true } }
        b = &b[6 + n * 6..];
    }
    (odd.iter().position(|o| *o), near)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places() {
        for (lat, lon, want) in [(37.5116, 127.0590, "KR 서울특별시 강남구"), (33.2478, 126.5650, "KR 제주특별자치도 서귀포시"), (33.4581, 126.9425, "KR 제주특별자치도 서귀포시"), (35.1587, 129.1604, "KR 부산광역시 해운대구"), (37.4602, 126.4407, "KR 인천광역시 영종구"), (37.4757, 126.6170, "KR 인천광역시 제물포구"), (37.5950, 126.7000, "KR 인천광역시 검단구"), (37.5330, 126.6440, "KR 인천광역시 서해구"), (37.4563, 126.7052, "KR 인천광역시 남동구"),
            (35.1469, 126.9230, "KR 전남광주통합특별시 동구"), (34.8118, 126.3922, "KR 전남광주통합특별시 목포시"), (36.4800, 127.2890, "KR 세종특별자치시 "), (37.2596, 127.0465, "KR 경기도 수원시 영통구"), (37.7519, 128.8761, "KR 강원특별자치도 강릉시"), (37.4844, 130.9057, "KR 경상북도 울릉군"), (37.2411, 131.8644, "KR 경상북도 울릉군"), (36.2428, 128.5728, "KR 대구광역시 군위군"), (35.1000, 129.2000, "KR 부산광역시 해운대구"),
            (35.6595, 139.7005, "JP 도쿄도 시부야구"), (48.8584, 2.2945, "FR 파리 파리"), (40.7580, -73.9855, "US 뉴욕 뉴욕"), (13.7500, 100.4913, "TH 방콕 "), (34.2000, 129.2900, "JP 나가사키현 ")] {
            let p = find(lat, lon, "ko"); let got = format!("{} {} {}", p.cc, p.area, p.town); println!("{got}"); assert!(got.starts_with(want), "{lat} {lon}: {got}, 기대 {want}");
        }
        let en = find(37.5116, 127.0590, "en"); assert_eq!((en.area.as_str(), en.town.as_str()), ("Seoul", "Gangnam-gu"));
        // 스페인어와 인도네시아어: 이름이 따로 없으면 영어 이름
        for (lang, lat, lon, want) in [("es", 40.7580, -73.9855, "US Nueva York Nueva York"), ("es", 51.5007, -0.1246, "GB Inglaterra Londres"), ("es", 37.5116, 127.0590, "KR Seoul Gangnam-gu"), ("es", 40.4168, -3.7038, "ES Madrid Madrid"), ("id", -6.1754, 106.8272, "ID Jakarta Jakarta"), ("id", 1.2839, 103.8607, "SG  ")] {
            let p = find(lat, lon, lang); let got = format!("{} {} {}", p.cc, p.area, p.town); println!("{got}"); assert!(got.starts_with(want), "{lang} {lat} {lon}: {got}, 기대 {want}");
        }
        let sea = find(20., -40., "ko"); assert_eq!((sea.cc.as_str(), sea.lat), ("", 20.));
        for (lat, lon) in [(90., 0.), (-90., 180.), (0., -180.), (51.5, 0.)] { find(lat, lon, "th"); }
    }
}
