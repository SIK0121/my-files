//! 두 폴더 비교. 비교만 하고, 맞추는 일은 ops가 합니다.
use crate::{dupes::Find, entry::{self, Entry}, ops::low};
use serde::Serialize;
use std::{collections::BTreeMap, fs, io::Read, path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed};

/// 휴지통을 쓸 수 없는 드라이브에서, 덮어쓰기 전의 파일을 모아 두는 폴더
pub const OLD: &str = ".myfiles-old";
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Side { pub size: u64, pub at: i64, pub when: String }
/// st: left(왼쪽에만), right(오른쪽에만), diff(다름), same(같음), clash(한쪽은 파일, 한쪽은 폴더)
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Row { pub rel: PathBuf, pub kind: &'static str, pub l: Option<Side>, pub r: Option<Side>, pub st: &'static str, pub online: bool }
#[derive(Serialize, Default, Debug)]
pub struct Found { pub rows: Vec<Row>, /** 읽을 수 없어서 양쪽 모두 뺀 폴더 */ pub denied: Vec<PathBuf> }

type Tree = BTreeMap<PathBuf, (PathBuf, Entry)>;
fn walk(root: &Path, rel: &Path, out: &mut Tree, bad: &mut Vec<PathBuf>, f: &Find) {
    if f.stop.load(Relaxed) { return } let Ok(l) = entry::list(&root.join(rel), true) else { bad.push(rel.into()); return };
    for e in l {
        if e.flags & entry::LINK != 0 || (rel.as_os_str().is_empty() && (e.name == OLD || ["$recycle.bin", "system volume information"].contains(&&*e.name.to_lowercase()))) || (e.name.starts_with(".myfiles-") && e.name.ends_with(".part")) { continue }
        let p = rel.join(&e.name); if e.dir { out.insert(low(&p), (p.clone(), e)); walk(root, &p, out, bad, f) } else { f.done.fetch_add(1, Relaxed); out.insert(low(&p), (p, e)); }
    }
}
fn alike(a: &Path, b: &Path, f: &Find) -> bool {
    let (Ok(mut x), Ok(mut y)) = (fs::File::open(a), fs::File::open(b)) else { return false }; let (mut p, mut q) = (vec![0u8; 1 << 18], vec![0u8; 1 << 18]);
    loop { if f.stop.load(Relaxed) { return false } let Ok(n) = x.read(&mut p) else { return false }; if n == 0 { return y.read(&mut q).is_ok_and(|k| k == 0) } if y.read_exact(&mut q[..n]).is_err() || p[..n] != q[..n] { return false } }
}
/// 멈추면 None. 크기와 수정한 날짜가 같으면 같은 파일로 보고, 날짜만 다르면 내용을 읽어 봅니다.
pub fn compare(l: &Path, r: &Path, f: &Find) -> Result<Option<Found>, String> {
    if !l.is_dir() || !r.is_dir() { return Err("missing".into()) }
    let real = |p: &Path| low(&fs::canonicalize(p).unwrap_or_else(|_| p.into())); let (a, b) = (real(l), real(r)); if a == b { return Err("samedir".into()) } if a.starts_with(&b) || b.starts_with(&a) { return Err("nested".into()) }
    let (mut x, mut y, mut bad) = (Tree::new(), Tree::new(), vec![]); walk(l, Path::new(""), &mut x, &mut bad, f); walk(r, Path::new(""), &mut y, &mut bad, f); if f.stop.load(Relaxed) { return Ok(None) }
    if bad.iter().any(|p| p.as_os_str().is_empty()) { return Err("denied".into()) }
    let hid: Vec<PathBuf> = bad.iter().map(|p| low(p)).collect(); let mut keys: Vec<&PathBuf> = x.keys().chain(y.keys()).collect(); keys.sort(); keys.dedup(); let mut rows = vec![];
    for k in keys {
        if hid.iter().any(|h| k.starts_with(h)) { continue } if f.stop.load(Relaxed) { return Ok(None) }
        let (a, b) = (x.get(k), y.get(k)); let side = |e: Option<&(PathBuf, Entry)>| e.map(|(_, e)| Side { size: e.size, at: e.modified, when: entry::when(e.modified) });
        let st = match (a, b) {
            // 폴더는 파일을 복사할 때 함께 만들어지므로 줄로 보이지 않습니다.
            (Some((_, e)), None) | (None, Some((_, e))) if e.dir => continue, (Some(_), None) => "left", (None, Some(_)) => "right",
            (Some((_, e)), Some((_, g))) => match (e.dir, g.dir) { (true, true) => continue, (false, false) => if e.size != g.size { "diff" } else if (e.modified - g.modified).abs() <= 2000 || ((e.flags | g.flags) & entry::ONLINE == 0 && alike(&l.join(&a.unwrap().0), &r.join(&b.unwrap().0), f)) { "same" } else { "diff" }, _ => "clash" }, _ => continue,
        };
        let (rel, e) = a.or(b).unwrap(); rows.push(Row { kind: if e.dir { "folder" } else { entry::kind(&e.name) }, rel: rel.clone(), l: side(a), r: side(b), st, online: [a, b].into_iter().flatten().any(|x| x.1.flags & entry::ONLINE != 0) });
    }
    if f.stop.load(Relaxed) { return Ok(None) } Ok(Some(Found { rows, denied: bad }))
}
