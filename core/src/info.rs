//! 사진과 동영상을 찍은 날짜와 좌표, 해상도, 문서 앞부분
use crate::entry;
use std::{fs::File, io::{BufReader, Read, Seek, SeekFrom}, path::Path};

/// 찍은 날짜 "2026-10-09 17:56"(없으면 빈 글자)과 찍은 곳의 위도, 경도
pub fn taken(path: &Path) -> (String, Option<(f64, f64)>) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match entry::kind(&name) { "image" => photo(path), "video" => video(path), _ => None }.unwrap_or_default()
}
pub fn shot(path: &Path) -> String { taken(path).0 }
type Taken = (String, Option<(f64, f64)>);
fn real((lat, lon): (f64, f64)) -> Option<(f64, f64)> { (lat.abs() <= 90. && lon.abs() <= 180. && (lat, lon) != (0., 0.)).then_some((lat, lon)) }

fn photo(path: &Path) -> Option<Taken> {
    if !matches!(entry::ext(path.to_str()?).as_str(), "jpg" | "jpeg" | "jfif" | "heic" | "heif" | "avif" | "tif" | "tiff" | "png" | "webp" | "dng" | "nef" | "arw" | "cr2") { return None }
    let e = exif::Reader::new().read_from_container(&mut BufReader::new(File::open(path).ok()?)).ok()?;
    let ascii = |t| match &e.get_field(t, exif::In::PRIMARY)?.value { exif::Value::Ascii(v) => v.first().cloned(), _ => None };
    let day = || {
        let d = exif::DateTime::from_ascii(&[exif::Tag::DateTimeOriginal, exif::Tag::DateTimeDigitized].into_iter().find_map(ascii)?).ok()?;
        (d.year >= 1826 && d.month != 0 && d.day != 0).then(|| format!("{:04}-{:02}-{:02} {:02}:{:02}", d.year, d.month, d.day, d.hour, d.minute))
    };
    // 도, 분, 초로 적힌 좌표. 남위와 서경은 빼기로 바꿉니다.
    let angle = |t, from, minus| { let exif::Value::Rational(v) = &e.get_field(t, exif::In::PRIMARY)?.value else { return None }; let a: f64 = v.iter().take(3).zip([1., 60., 3600.]).map(|(r, n)| if r.num == 0 { 0. } else { r.to_f64() / n }).sum(); Some(if ascii(from)?.first() == Some(&minus) { -a } else { a }) };
    let at = || real((angle(exif::Tag::GPSLatitude, exif::Tag::GPSLatitudeRef, b'S')?, angle(exif::Tag::GPSLongitude, exif::Tag::GPSLongitudeRef, b'W')?));
    Some((day().unwrap_or_default(), at()))
}

/// MP4와 MOV 안의 상자 하나를 찾아 내용이 있는 자리를 돌려줍니다.
fn find(f: &mut File, (mut at, end): (u64, u64), want: &[u8; 4]) -> Option<(u64, u64)> {
    for _ in 0..256 {
        if at + 8 > end { return None }
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut h = [0u8; 16];
        f.read_exact(&mut h[..8]).ok()?;
        let (mut size, mut head) = (u32::from_be_bytes(h[..4].try_into().unwrap()) as u64, 8u64);
        if size == 1 { f.read_exact(&mut h[8..]).ok()?; size = u64::from_be_bytes(h[8..].try_into().unwrap()); head = 16 }
        if size == 0 { size = end - at }
        if size < head { return None }
        let next = at.checked_add(size)?;
        if &h[4..8] == want { return Some((at + head, next.min(end))) }
        at = next
    }
    None
}
fn part(f: &mut File, (at, end): (u64, u64)) -> Option<Vec<u8>> { let mut b = vec![]; f.seek(SeekFrom::Start(at)).ok()?; f.take(end.saturating_sub(at).min(65536)).read_to_end(&mut b).ok()?; Some(b) }

fn video(path: &Path) -> Option<Taken> {
    if !matches!(entry::ext(path.to_str()?).as_str(), "mp4" | "mov" | "m4v" | "3gp") { return None }
    let mut f = File::open(path).ok()?; let all = (0, f.metadata().ok()?.len());
    let moov = find(&mut f, all, b"moov")?;
    Some((made(&mut f, moov).unwrap_or_default(), spot(&mut f, moov)))
}
/// 머리말(mvhd)에 적힌 만든 시각
fn made(f: &mut File, moov: (u64, u64)) -> Option<String> {
    let at = find(f, moov, b"mvhd")?; let b = part(f, at)?;
    let t = if *b.first()? == 1 { u64::from_be_bytes(b.get(4..12)?.try_into().unwrap()) } else { u32::from_be_bytes(b.get(4..8)?.try_into().unwrap()) as u64 };
    // 1904년부터 센 초. 비어 있거나 터무니없는 값은 버립니다.
    let unix = (t as i64).checked_sub(2_082_844_800)?;
    (unix > 315_532_800 && unix < 4_102_444_800).then(|| entry::when(unix * 1000))
}
/// 안드로이드와 예전 iPhone은 udta 안의 ©xyz에, 요즘 iPhone은 meta의 이름표에 좌표를 적습니다.
fn spot(f: &mut File, moov: (u64, u64)) -> Option<(f64, f64)> {
    let old = find(f, moov, b"udta").and_then(|u| find(f, u, b"\xa9xyz")).and_then(|x| part(f, x)).and_then(|b| iso6709(&String::from_utf8_lossy(b.get(4..)?)));
    if old.is_some() { return old }
    let mut meta = find(f, moov, b"meta")?; if find(f, meta, b"keys").is_none() { meta.0 += 4 }
    let at = find(f, meta, b"keys")?; let keys = part(f, at)?; let (mut i, mut n) = (8, 1u32);
    loop { let z = u32::from_be_bytes(keys.get(i..i + 4)?.try_into().unwrap()) as usize; if z < 8 { return None } if keys.get(i + 8..i + z)? == b"com.apple.quicktime.location.ISO6709" { break } i += z; n += 1 }
    let list = find(f, meta, b"ilst")?; let item = find(f, list, &n.to_be_bytes())?; let data = find(f, item, b"data")?; let b = part(f, data)?; iso6709(&String::from_utf8_lossy(b.get(8..)?))
}
/// "+37.5665+126.9780+010/" 같은 좌표. 도만 적기도 하고 분과 초까지 붙여 적기도 합니다.
fn iso6709(s: &str) -> Option<(f64, f64)> {
    let mut l = vec![]; for (i, c) in s.char_indices() { if c == '+' || c == '-' { l.push(i) } else if !c.is_ascii_digit() && c != '.' { l.push(i); break } } if l.len() < 2 { return None } l.push(s.len());
    let one = |k: usize, deg: usize| { let x = s.get(l[k]..l[k + 1])?; let (minus, d) = (x.starts_with('-'), x.get(1..)?); let whole = d.find('.').unwrap_or(d.len()); if whole < deg { return None } let mut v: f64 = d.get(..deg)?.parse().ok()?; let rest = &d[deg..]; if whole == deg { v = d.parse().ok()? } else if whole == deg + 2 { v += rest.parse::<f64>().ok()? / 60. } else if whole == deg + 4 { v += rest[..2].parse::<f64>().ok()? / 60. + rest[2..].parse::<f64>().ok()? / 3600. } else { return None } Some(if minus { -v } else { v }) };
    real((one(0, 2)?, one(1, 3)?))
}

pub fn dimensions(path: &Path) -> Option<String> { imagesize::size(path).ok().map(|s| format!("{} × {}", s.width, s.height)) }

/// 텍스트 문서의 앞부분. UTF-8이 아니면 Windows의 기본 글자 표로 읽습니다.
pub fn text_head(path: &Path) -> Option<String> {
    let mut b = Vec::new();
    File::open(path).ok()?.take(4096).read_to_end(&mut b).ok()?; decode(&b)
}
/// UTF-8, UTF-16, Windows의 기본 글자 표 중 맞는 것으로 읽습니다. 글이 아니면 None
pub fn decode(b: &[u8]) -> Option<String> {
    if let Some(u) = b.strip_prefix(&[0xff, 0xfe]) { return Some(String::from_utf16_lossy(&entry::wide(u).collect::<Vec<_>>())) }
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
    if b.contains(&0) { return None }
    match std::str::from_utf8(b) {
        Ok(s) => Some(s.into()),
        Err(e) if e.error_len().is_none() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into()), // 글자 중간에서 잘림
        Err(_) => Some(crate::sys::ansi(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: Option<(f64, f64)>, lat: f64, lon: f64) { let (x, y) = a.unwrap(); assert!((x - lat).abs() < 1e-4 && (y - lon).abs() < 1e-4, "{x} {y}") }
    #[test]
    fn iso() {
        near(iso6709("+37.5665+126.9780+010.000/"), 37.5665, 126.978); near(iso6709("-33.8568+151.2153/"), -33.8568, 151.2153); near(iso6709("+3733.990+12658.680/"), 37.5665, 126.978); near(iso6709("+373359.4-1265840.8/"), 37.5665, -126.978); near(iso6709("+37.5665+126.9780"), 37.5665, 126.978);
        for x in ["", "/", "+37", "+37.5/", "+00.0000+000.0000/", "+95.0+126.0/", "가나다", "+37.5+12.6/"] { assert!(iso6709(x).is_none(), "{x}") }
    }
}
