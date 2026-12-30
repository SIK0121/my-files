//! 문서 속 단어 찾기: 텍스트, 한글(hwp, hwpx), Word, Excel, PowerPoint, OpenDocument, PDF
use crate::{dupes::{app_dir, Find}, entry, index::Index, info, jobs::lock, view::Item};
use std::{collections::HashMap, fs::File, io::{Read, Seek}, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Mutex}, thread};
use unicode_normalization::UnicodeNormalization;

const PLAIN: [&str; 28] = ["txt", "md", "csv", "tsv", "log", "json", "xml", "html", "htm", "ini", "cfg", "yml", "yaml", "srt", "smi", "ass", "vtt", "tex", "css", "js", "ts", "py", "java", "c", "cpp", "cs", "sql", "ps1"];
const PACKED: [&str; 13] = ["docx", "docm", "dotx", "xlsx", "xlsm", "xltx", "pptx", "pptm", "ppsx", "hwpx", "odt", "ods", "odp"];
/// 읽을 수 있는 가장 큰 크기. 이보다 큰 문서는 이름으로만 찾습니다.
fn limit(ext: &str) -> u64 { if PLAIN.contains(&ext) { 20 << 20 } else { 100 << 20 } }
pub fn readable(name: &str, size: u64) -> bool { let x = entry::ext(name); (PLAIN.contains(&&*x) || PACKED.contains(&&*x) || x == "hwp" || x == "pdf") && size > 0 && size <= limit(&x) }

/// 대소문자, 풀어 쓴 한글, 줄바꿈과 여러 칸의 차이를 없앱니다.
pub fn plain(s: &str) -> String {
    let mut o = String::with_capacity(s.len()); let mut gap = true;
    for c in s.nfc().flat_map(char::to_lowercase) { if c.is_whitespace() || c == '\0' { if !gap { o.push(' ') } gap = true } else { o.push(c); gap = false } }
    if gap { o.pop(); } o
}
pub fn read(p: &Path) -> Option<String> {
    let x = entry::ext(&p.file_name()?.to_string_lossy());
    let s = match &*x { "pdf" => pdf(p)?, "hwp" => hwp(p)?, x if PACKED.contains(&x) => packed(p, x)?, x if PLAIN.contains(&x) => { let mut b = vec![]; File::open(p).ok()?.take(limit(x)).read_to_end(&mut b).ok()?; let s = info::decode(&b)?; if matches!(x, "html" | "htm") { bare(&s) } else { s } } _ => return None };
    Some(plain(&s))
}

const ROOM: u64 = 64 << 20;
/// 압축된 문서에서 글이 든 부분만 읽습니다.
fn packed(p: &Path, ext: &str) -> Option<String> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(File::open(p).ok()?)).ok()?; let mut names: Vec<String> = z.file_names().filter_map(|n| Some(n.ok()?.into_owned())).collect(); names.sort(); let (mut o, mut room) = (String::new(), ROOM);
    for n in names {
        let ok = n.ends_with(".xml") && match &ext[..2] { "do" => ["word/document", "word/header", "word/footer", "word/footnotes", "word/endnotes", "word/comments"].iter().any(|s| n.starts_with(s)), "xl" => n == "xl/sharedStrings.xml" || n.starts_with("xl/worksheets/sheet") || n.starts_with("xl/comments"), "pp" => n.starts_with("ppt/slides/slide") || n.starts_with("ppt/notesSlides/"), "hw" => n.starts_with("Contents/section"), _ => n == "content.xml" };
        if !ok { continue } let Ok(f) = z.by_name(&n) else { continue }; let mut b = vec![]; if f.take(room).read_to_end(&mut b).is_err() { continue } room -= b.len() as u64;
        let s = String::from_utf8_lossy(&b); if n.starts_with("xl/worksheets/") { inline(&s, &mut o) } else { o.push_str(&bare(&s)) } o.push('\n'); if room == 0 { break }
    }
    Some(o)
}
/// 시트에 바로 적힌 글과 숫자. 공유 글자표의 번호(t="s")는 내용이 아니므로 뺍니다.
fn inline(s: &str, o: &mut String) { for c in s.split("<c ").skip(1) { let c = c.split("</c>").next().unwrap_or(""); let head = c.split('>').next().unwrap_or(""); if head.ends_with('/') || head.contains("t=\"s\"") || head.contains("t=\"b\"") { continue } if let Some(v) = c.split("<v>").nth(1).and_then(|v| v.split("</v>").next()) { o.push_str(&unescape(v)); o.push('\n') } else if let Some(i) = c.find("<is>") { o.push_str(&bare(&c[i..])); o.push('\n') } } }
/// 표시를 걷어 내고 글만 남깁니다. 문단과 칸이 끝나는 곳에서만 띄웁니다.
fn bare(s: &str) -> String {
    let (mut o, mut r) = (String::with_capacity(s.len() / 4), s);
    while let Some(i) = r.find('<') {
        o.push_str(&unescape(&r[..i])); r = &r[i..]; let low = |t: &str| r.get(..t.len()).is_some_and(|x| x.eq_ignore_ascii_case(t));
        let end = if low("<!--") { r.find("-->").map(|e| e + 3) } else if low("<script") || low("<style") { let t = if low("<script") { "</script" } else { "</style" }; r.to_ascii_lowercase().find(t).and_then(|e| r[e..].find('>').map(|x| e + x + 1)) } else { r.find('>').map(|e| e + 1) };
        let Some(end) = end else { return o }; let tag = r[1..end - 1].trim_start_matches('/').split([' ', '/', '\n', '\t']).next().unwrap_or(""); let tag = tag.rsplit(':').next().unwrap_or("").to_ascii_lowercase();
        if matches!(&*tag, "p" | "si" | "tab" | "br" | "cr" | "tr" | "tc" | "td" | "th" | "li" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "title" | "s" | "linebreak" | "line-break" | "table-cell" | "h" | "comment") { o.push(' ') } r = &r[end..];
    }
    o.push_str(&unescape(r)); o
}
fn unescape(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains('&') { return s.into() } let (mut o, mut r) = (String::with_capacity(s.len()), s);
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]); r = &r[i..]; let e = r.as_bytes().iter().take(12).position(|c| *c == b';');
        let c = e.and_then(|e| match &r[1..e] { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '), x => { let x = x.strip_prefix('#')?; let n = match x.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => x.parse().ok()? }; char::from_u32(n) } });
        match (c, e) { (Some(c), Some(e)) => { o.push(c); r = &r[e + 1..] } _ => { o.push('&'); r = &r[1..] } }
    }
    o.push_str(r); o.into()
}

/// 한글 5.0 문서. 암호가 걸렸거나 배포용으로 잠근 문서는 읽지 않습니다.
fn hwp(p: &Path) -> Option<String> { hwp_from(File::open(p).ok()?) }
fn hwp_from<F: Read + Seek>(f: F) -> Option<String> {
    let mut c = cfb::CompoundFile::open(f).ok()?; let mut h = vec![]; c.open_stream("/FileHeader").ok()?.take(64).read_to_end(&mut h).ok()?; if h.len() < 40 || !h.starts_with(b"HWP Document File") { return None }
    let flags = u32::from_le_bytes(h[36..40].try_into().ok()?); if flags & 6 != 0 { return None } let (mut o, mut room) = (String::new(), ROOM);
    for n in 0.. {
        let Ok(s) = c.open_stream(format!("/BodyText/Section{n}")) else { break }; let mut b = vec![]; let r = if flags & 1 != 0 { flate2::read::DeflateDecoder::new(s).take(room).read_to_end(&mut b) } else { s.take(room).read_to_end(&mut b) }; if r.is_err() && b.is_empty() { break } room -= b.len() as u64; paragraphs(&b, &mut o); if room == 0 { break }
    }
    Some(o)
}
fn paragraphs(b: &[u8], o: &mut String) {
    let four = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap())); let mut i = 0;
    while let Some(h) = four(i) {
        i += 4; let mut n = (h >> 20) as usize; if n == 0xfff { let Some(x) = four(i) else { return }; n = x as usize; i += 4 } let Some(d) = i.checked_add(n).and_then(|e| b.get(i..e)) else { return }; i += n; if h & 0x3ff != 67 { continue }
        let w: Vec<u16> = entry::wide(d).collect(); let (mut k, mut run) = (0, vec![]);
        // 32보다 작은 값은 표나 그림 같은 조절 기호이고, 일부는 여덟 칸을 차지합니다.
        while k < w.len() { match w[k] { 0 | 10 | 13 | 24..=31 => { run.push(32); k += 1 } 1..=9 | 11 | 12 | 14..=23 => { if w[k] == 9 { run.push(32) } k += 8 } c => { run.push(c); k += 1 } } }
        o.push_str(&String::from_utf16_lossy(&run)); o.push('\n');
    }
}
fn pdf(p: &Path) -> Option<String> { let b = std::fs::read(p).ok()?; crate::pdf::calm(|| pdf_extract::extract_text_from_mem(&b).map_err(|_| "broken".into())).ok() }

/// 읽은 글을 창이 열려 있는 동안 기억합니다.
#[derive(Default)]
pub struct Memo(Mutex<(HashMap<PathBuf, (u64, i64, std::sync::Arc<str>)>, usize)>);
impl Memo {
    fn of(&self, p: &Path, size: u64, modified: i64) -> std::sync::Arc<str> {
        if let Some(x) = lock(&self.0).0.get(p).filter(|x| (x.0, x.1) == (size, modified)) { return x.2.clone() }
        let s: std::sync::Arc<str> = read(p).unwrap_or_default().into(); let mut m = lock(&self.0);
        if m.1 + s.len() < 64 << 20 { m.1 += s.len(); m.0.insert(p.into(), (size, modified, s.clone())); } s
    }
    pub fn clear(&self) { *lock(&self.0) = Default::default() }
}
pub fn pool(ix: &Index, hidden: bool) -> Vec<Item> { let mut apps: HashMap<PathBuf, bool> = HashMap::new(); let mut l: Vec<Item> = ix.under(None, hidden, None).into_iter().filter(|i| i.e.flags & (entry::ONLINE | entry::LINK) == 0 && readable(&i.e.name, i.e.size) && !*apps.entry(i.at.to_path_buf()).or_insert_with(|| app_dir(&i.at))).collect(); l.sort_by_key(|i| std::cmp::Reverse(i.e.modified)); l }
/// 최근에 고친 문서부터 읽고, 찾을 때마다 hit을 부릅니다.
pub fn find(l: Vec<Item>, q: &str, m: &Memo, f: &Find, hit: &(dyn Fn(Item) + Sync)) {
    let q = plain(q); if q.is_empty() { return } f.all.store(l.len() as u64, Relaxed); let at = AtomicUsize::new(0);
    // 복잡한 PDF를 읽다가 넘치지 않도록 자리를 넉넉히 줍니다.
    thread::scope(|s| for _ in 0..4 { let _ = thread::Builder::new().stack_size(32 << 20).spawn_scoped(s, || loop {
        let i = at.fetch_add(1, Relaxed); if i >= l.len() || f.stop.load(Relaxed) { return } let x = &l[i]; let p = x.path();
        if let Some(e) = entry::one(&p).filter(|e| e.flags & entry::ONLINE == 0) { if m.of(&p, e.size, e.modified).contains(&q) { f.found.fetch_add(1, Relaxed); hit(Item::new(x.at.clone(), e)) } } f.done.fetch_add(1, Relaxed);
    }); });
}

#[cfg(test)]
mod tests {
    use super::*; use std::io::{Cursor, Write};
    fn zipped(p: &Path, l: &[(&str, &str)]) { let mut z = zip::ZipWriter::new(File::create(p).unwrap()); for (n, s) in l { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(s.as_bytes()).unwrap() } z.finish().unwrap(); }
    #[test]
    fn office_text() {
        let d = tempfile::tempdir().unwrap(); let p = |n: &str| d.path().join(n);
        zipped(&p("a.docx"), &[("word/document.xml", "<w:p><w:r><w:t>계약</w:t></w:r><w:r><w:t>금액 &amp; 조건</w:t></w:r></w:p><w:p><w:t>둘째 줄</w:t></w:p>"), ("word/styles.xml", "<x>스타일</x>")]); assert_eq!(read(&p("a.docx")).unwrap(), "계약금액 & 조건 둘째 줄");
        zipped(&p("b.xlsx"), &[("xl/sharedStrings.xml", "<sst><si><t>합계</t></si><si><t>부산</t></si></sst>"), ("xl/worksheets/sheet1.xml", "<c r=\"A1\" t=\"s\"><v>777</v></c><c r=\"B1\"><v>125000</v></c><c r=\"C1\" t=\"inlineStr\"><is><t>바로 쓴 글</t></is></c>")]); let s = read(&p("b.xlsx")).unwrap(); assert!(s.contains("합계") && s.contains("125000") && s.contains("바로 쓴 글") && !s.contains("777"), "{s}");
        zipped(&p("c.hwpx"), &[("Contents/section0.xml", "<hp:p><hp:run><hp:t>한글 문서</hp:t></hp:run></hp:p>")]); assert_eq!(read(&p("c.hwpx")).unwrap(), "한글 문서"); zipped(&p("d.pptx"), &[("ppt/slides/slide1.xml", "<a:p><a:r><a:t>발표</a:t></a:r></a:p>")]); assert_eq!(read(&p("d.pptx")).unwrap(), "발표");
        std::fs::write(p("e.html"), "<title>제목</title><script>var 비밀</script><p>본문&#44032;").unwrap(); let s = read(&p("e.html")).unwrap(); assert!(s.contains("제목") && s.contains("본문가") && !s.contains("비밀")); std::fs::write(p("f.docx"), b"PK broken").unwrap(); assert!(read(&p("f.docx")).is_none());
    }
    #[test]
    fn hwp_text() {
        let make = |flags: u32| { let mut sec = vec![]; for (tag, t) in [(66u32, vec![1u16]), (67, { let mut v: Vec<u16> = "견적서".encode_utf16().collect(); v.extend([11, 0, 0, 0, 0, 0, 0, 11]); v.extend(" 제출".encode_utf16()); v.push(13); v })] { sec.extend((tag | (t.len() as u32 * 2) << 20).to_le_bytes()); for c in t { sec.extend(c.to_le_bytes()) } }
            let mut c = cfb::CompoundFile::create(Cursor::new(vec![])).unwrap(); let mut h = [0u8; 256]; h[..17].copy_from_slice(b"HWP Document File"); h[36..40].copy_from_slice(&flags.to_le_bytes()); c.create_stream("/FileHeader").unwrap().write_all(&h).unwrap(); c.create_storage("/BodyText").unwrap(); let body = if flags & 1 != 0 { let mut e = flate2::write::DeflateEncoder::new(vec![], Default::default()); e.write_all(&sec).unwrap(); e.finish().unwrap() } else { sec }; c.create_stream("/BodyText/Section0").unwrap().write_all(&body).unwrap(); c.flush().unwrap(); c.into_inner() };
        for f in [0, 1] { assert_eq!(plain(&hwp_from(make(f)).unwrap()), "견적서 제출") } assert!(hwp_from(make(3)).is_none(), "암호 문서");
    }
}
