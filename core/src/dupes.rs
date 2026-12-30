//! 중복 파일과 비슷한 사진 찾기. 찾기만 하고 지우지 않습니다. 지우는 일은 ops가 내용을 다시 확인하고 합니다.
use crate::{entry::{self, Entry}, index::{self, write_safely, Index}, sys, view::Item};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, fs, io::{self, Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed}, Mutex}, thread};

/// 찾는 동안의 진행 상태
#[derive(Default)]
pub struct Find { pub stop: AtomicBool, pub done: AtomicU64, pub all: AtomicU64, pub found: AtomicU64, look: index::Progress }
impl Find { fn off(&self) -> bool { self.stop.load(Relaxed) } pub fn cancel(&self) { self.stop.store(true, Relaxed); self.look.cancel() } }

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Same { pub path: PathBuf, pub size: u64, #[serde(skip)] pub made: i64, #[serde(skip)] pub modified: i64, pub dim: Option<String> }
/// keep은 남기기를 추천하는 파일의 순서, why는 그 까닭
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Group { pub files: Vec<Same>, pub keep: usize, pub why: &'static str }

/// 사진 한 장의 특징: 밝기가 바뀌는 모양 128칸과 대강의 색
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Print { h: u64, v: u64, color: Vec<u8>, ratio: f32 }
/// 바뀌지 않은 파일은 다시 읽지 않도록 기억해 둡니다.
#[derive(Serialize, Deserialize, Default)]
pub struct Cache { hash: HashMap<String, (u64, i64, [u8; 32])>, print: HashMap<String, (u64, i64, Option<Print>)> }
impl Cache {
    pub fn load(f: &Path) -> Cache { fs::read(f).ok().and_then(|b| postcard::from_bytes(&b).ok()).unwrap_or_default() }
    pub fn save(&self, f: &Path) -> io::Result<()> { write_safely(f, &postcard::to_stdvec(self).map_err(io::Error::other)?) }
    /// 일부 폴더만 비교했을 때, 살펴보지 않은 파일의 기억을 되살립니다.
    pub fn keep(&mut self, old: Cache) { for (k, v) in old.hash { self.hash.entry(k).or_insert(v); } for (k, v) in old.print { self.print.entry(k).or_insert(v); } }
}

/// 프로그램과 게임이 쓰는 폴더는 같은 파일이 있어도 건드리지 않습니다.
const APPS: [&str; 15] = ["windows", "program files", "program files (x86)", "programdata", "appdata", "$recycle.bin", "steamapps", "steamlibrary", "epic games", "riot games", "xboxgames", "windowsapps", "node_modules", ".git", ".svn"];
pub fn app_dir(p: &Path) -> bool { p.components().any(|c| APPS.contains(&&*c.as_os_str().to_string_lossy().to_lowercase())) }
/// 살펴볼 파일. 찾는 동안 목록을 붙잡고 있지 않도록 먼저 골라 둡니다.
pub fn pool(ix: &Index, photo: bool) -> Vec<Item> {
    let mut apps: HashMap<PathBuf, bool> = HashMap::new();
    ix.under(None, false, None).into_iter().filter(|i| i.e.size > 0 && i.e.flags & (entry::ONLINE | entry::LINK) == 0 && (!photo || entry::kind(&i.e.name) == "image") && !*apps.entry(i.at.to_path_buf()).or_insert_with(|| app_dir(&i.at))).collect()
}
/// 고른 폴더와 그 하위 폴더의 파일만. 스캔한 목록에 없는 폴더도 고를 수 있도록 지금 폴더를 읽습니다. 멈추면 None
pub fn pool_in(dirs: Vec<PathBuf>, photo: bool, f: &Find) -> Option<Vec<Item>> { Some(pool(&index::scan(dirs, &f.look)?, photo)) }
/// 목록을 만든 뒤 바뀌었을 수 있어 지금의 크기와 날짜를 다시 봅니다.
fn now(i: Item) -> Option<(PathBuf, Entry)> { let p = i.path(); let e = entry::one(&p)?; (!e.dir && e.size > 0 && e.flags & (entry::ONLINE | entry::LINK) == 0).then_some((p, e)) }

const EDGE: u64 = 16 << 10;
fn edges(p: &Path, size: u64) -> io::Result<[u8; 32]> {
    let mut f = fs::File::open(p)?; let mut b = vec![]; (&mut f).take(EDGE * 2).read_to_end(&mut b)?;
    if size > EDGE * 2 { b.truncate(EDGE as usize); f.seek(SeekFrom::End(-(EDGE as i64)))?; f.take(EDGE).read_to_end(&mut b)?; }
    Ok(*blake3::hash(&b).as_bytes())
}
fn whole(p: &Path, f: &Find) -> io::Result<[u8; 32]> {
    let mut r = fs::File::open(p)?; let (mut h, mut b) = (blake3::Hasher::new(), vec![0u8; 1 << 20]);
    loop { if f.off() { return Err(io::ErrorKind::Interrupted.into()) } let n = r.read(&mut b)?; if n == 0 { return Ok(*h.finalize().as_bytes()) } h.update(&b[..n]); f.done.fetch_add(n as u64, Relaxed); }
}
/// 여러 파일을 동시에 봅니다. 느린 디스크를 생각해 한 번에 적은 수만 읽습니다.
fn each<T: Sync, R: Send>(l: &[T], n: usize, f: &Find, go: impl Fn(&T) -> R + Sync) -> Vec<Option<R>> {
    let (at, out) = (AtomicUsize::new(0), Mutex::new((0..l.len()).map(|_| None).collect::<Vec<_>>()));
    thread::scope(|s| for _ in 0..n { s.spawn(|| loop { let i = at.fetch_add(1, Relaxed); if i >= l.len() || f.off() { return } let r = go(&l[i]); out.lock().unwrap()[i] = Some(r); }); });
    out.into_inner().unwrap()
}
fn split<K: std::hash::Hash + Eq>(l: Vec<(K, usize)>) -> Vec<Vec<usize>> { let mut m: HashMap<K, Vec<usize>> = HashMap::new(); for (k, i) in l { m.entry(k).or_default().push(i) } m.into_values().filter(|v| v.len() > 1).collect() }

/// 내용이 완전히 같은 파일. 크기, 앞뒤 조각, 전체의 순서로 좁혀 갑니다. 멈추면 None
pub fn same(l: Vec<Item>, c: &mut Cache, f: &Find) -> Option<Vec<Group>> {
    let mut by: HashMap<u64, Vec<Item>> = HashMap::new(); for i in l { by.entry(i.e.size).or_default().push(i) }
    let l: Vec<(PathBuf, Entry)> = by.into_values().filter(|v| v.len() > 1).flatten().filter_map(|i| if f.off() { None } else { now(i) }).collect();
    let groups = split(l.iter().enumerate().map(|(i, x)| (x.1.size, i)).collect()); let cand: Vec<usize> = groups.into_iter().flatten().collect();
    f.all.store(cand.len() as u64, Relaxed);
    let e = each(&cand, 3, f, |&i| { let r = edges(&l[i].0, l[i].1.size).ok(); f.done.fetch_add(1, Relaxed); r }); if f.off() { return None }
    let near = split(cand.iter().zip(e).filter_map(|(&i, h)| Some(((l[i].1.size, h??), i))).collect());
    // 작은 파일은 앞뒤 조각이 곧 전체입니다.
    let (small, big): (Vec<_>, Vec<_>) = near.into_iter().partition(|g| l[g[0]].1.size <= EDGE * 2); let big: Vec<usize> = big.into_iter().flatten().collect();
    let key = |i: usize| l[i].0.to_string_lossy().into_owned();
    let hit = |i: usize| c.hash.get(&key(i)).filter(|h| (h.0, h.1) == (l[i].1.size, l[i].1.modified)).map(|h| h.2);
    f.done.store(0, Relaxed); f.all.store(big.iter().filter(|&&i| hit(i).is_none()).map(|&i| l[i].1.size).sum(), Relaxed);
    let h = each(&big, 2, f, |&i| hit(i).or_else(|| whole(&l[i].0, f).ok())); if f.off() { return None }
    c.hash = big.iter().zip(&h).filter_map(|(&i, h)| Some((key(i), (l[i].1.size, l[i].1.modified, (*h)??)))).collect();
    let mut out = small; out.extend(split(big.iter().zip(h).filter_map(|(&i, h)| Some((h??, i))).collect()));
    let mut out: Vec<Group> = out.into_iter().filter_map(|g| {
        // 이름만 여러 개인 한 파일(하드 링크)은 지워도 공간이 늘지 않으니 하나만 남깁니다.
        let mut ids = HashSet::new(); let g: Vec<Same> = g.into_iter().filter(|&i| sys::file_id(&l[i].0).is_none_or(|k| ids.insert(k))).map(|i| one(&l[i], None)).collect(); (g.len() > 1).then(|| best(g, false))
    }).collect();
    sort(&mut out); Some(out)
}
fn one((p, e): &(PathBuf, Entry), dim: Option<String>) -> Same { Same { path: p.clone(), size: e.size, made: e.created, modified: e.modified, dim } }
fn sort(l: &mut [Group]) { l.sort_by(|a, b| gain(b).cmp(&gain(a)).then_with(|| a.files[0].path.cmp(&b.files[0].path))) }
pub fn gain(g: &Group) -> u64 { g.files.iter().map(|f| f.size).sum::<u64>() - g.files[g.keep].size }

/// "사진 (2).jpg", "보고서 - 복사본.docx"처럼 복사해서 생긴 이름인지
pub fn copied(name: &str) -> bool {
    let stem = name.rsplit_once('.').map_or(name, |x| x.0).trim().to_lowercase();
    let num = stem.strip_suffix(')').and_then(|s| s.rsplit_once('(')).is_some_and(|(a, n)| !a.trim().is_empty() && !n.is_empty() && n.len() < 3 && n.chars().all(|c| c.is_ascii_digit()));
    num || ["복사본", " copy", "-copy", "_copy", "コピー"].iter().any(|w| stem.contains(w)) || stem.starts_with("copy of ")
}
/// 남길 파일을 추천합니다. 고르는 것은 사람입니다.
fn best(mut g: Vec<Same>, photo: bool) -> Group {
    g.sort_by(|a, b| a.path.cmp(&b.path));
    let name = |f: &Same| f.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let temp = |f: &Same| f.path.components().any(|c| matches!(&*c.as_os_str().to_string_lossy().to_lowercase(), "downloads" | "다운로드" | "temp" | "tmp"));
    let area = |f: &Same| f.dim.as_ref().and_then(|d| { let (a, b) = d.split_once(" × ")?; Some(a.parse::<u64>().ok()? * b.parse::<u64>().ok()?) }).unwrap_or(0);
    let born = |f: &Same| [f.made, f.modified].into_iter().filter(|t| *t != 0).min().unwrap_or(i64::MAX);
    type Rate<'a> = (&'static str, Box<dyn Fn(&Same) -> i64 + 'a>); let mut rules: Vec<Rate> = vec![];
    if photo { rules.push(("dim", Box::new(|f| -(area(f) as i64)))); rules.push(("size", Box::new(|f| -(f.size as i64)))) }
    rules.push(("name", Box::new(|f| copied(&name(f)) as i64))); rules.push(("place", Box::new(|f| temp(f) as i64))); rules.push(("old", Box::new(born))); rules.push(("path", Box::new(|f| f.path.as_os_str().len() as i64)));
    // 앞의 기준부터 보고, 처음으로 차이를 낸 기준을 까닭으로 적습니다.
    let (mut left, mut why) = ((0..g.len()).collect::<Vec<_>>(), "");
    for (w, r) in &rules { let m = left.iter().map(|&i| r(&g[i])).min().unwrap(); let n = left.len(); left.retain(|&i| r(&g[i]) == m); if left.len() < n && why.is_empty() { why = w } if left.len() == 1 { break } }
    let keep = left[0]; Group { files: g, keep, why: if why.is_empty() { "path" } else { why } }
}

/// 작은 그림(RGBA)에서 특징을 뽑습니다.
pub fn print(w: usize, h: usize, px: &[u8]) -> Option<Print> {
    if w < 9 || h < 9 || px.len() < w * h * 4 { return None }
    // 칸마다 평균을 내서 줄입니다. 투명한 곳은 흰색으로 봅니다.
    let cell = |c: usize, r: usize, i: usize, j: usize| { let (x0, x1, y0, y1) = (i * w / c, ((i + 1) * w / c).max(i * w / c + 1), j * h / r, ((j + 1) * h / r).max(j * h / r + 1)); let mut s = [0u64; 3]; for y in y0..y1 { for x in x0..x1 { let p = &px[(y * w + x) * 4..][..4]; let a = p[3] as u64; for k in 0..3 { s[k] += (p[k] as u64 * a + 255 * (255 - a)) / 255 } } } let n = ((x1 - x0) * (y1 - y0)) as u64; s.map(|v| (v / n) as u8) };
    let gray = |c: [u8; 3]| c[0] as i32 * 3 + c[1] as i32 * 6 + c[2] as i32; let (mut a, mut b) = (0u64, 0u64);
    for j in 0..8 { for i in 0..8 { a = a << 1 | (gray(cell(9, 8, i + 1, j)) > gray(cell(9, 8, i, j)) + 8) as u64; b = b << 1 | (gray(cell(8, 9, i, j + 1)) > gray(cell(8, 9, i, j)) + 8) as u64 } }
    Some(Print { h: a, v: b, color: (0..16).flat_map(|k| cell(4, 4, k % 4, k / 4)).collect(), ratio: w as f32 / h as f32 })
}
pub fn alike(a: &Print, b: &Print) -> bool {
    let d = (a.h ^ b.h).count_ones() + (a.v ^ b.v).count_ones(); if d > 12 || (a.ratio / b.ratio - 1.0).abs() > 0.06 { return false }
    let diff: Vec<i32> = a.color.iter().zip(&b.color).map(|(x, y)| (*x as i32 - *y as i32).abs()).collect(); diff.iter().sum::<i32>() / diff.len().max(1) as i32 <= 10 && *diff.iter().max().unwrap_or(&0) <= 48
}
/// 비슷해 보이는 사진. 완전히 같은 파일은 "같은 파일"에서 다루므로 하나만 봅니다. pic은 작은 그림을 (너비, 높이, RGBA)로 돌려줍니다.
pub fn similar(l: Vec<Item>, c: &mut Cache, f: &Find, pic: &(dyn Fn(&Path) -> Option<(usize, usize, Vec<u8>)> + Sync)) -> Option<Vec<Group>> {
    let l: Vec<(PathBuf, Entry)> = l.into_iter().filter_map(|i| if f.off() { None } else { now(i) }).collect(); f.all.store(l.len() as u64, Relaxed);
    let key = |p: &Path| p.to_string_lossy().into_owned();
    let p = each(&l, 4, f, |(p, e)| { let r = match c.print.get(&key(p)).filter(|h| (h.0, h.1) == (e.size, e.modified)) { Some(h) => h.2.clone(), None => pic(p).and_then(|(w, h, b)| print(w, h, &b)) }; f.done.fetch_add(1, Relaxed); r }); if f.off() { return None }
    c.print = l.iter().zip(&p).map(|((p, e), r)| (key(p), (e.size, e.modified, r.clone().flatten()))).collect();
    let mut seen = HashSet::new(); let mut sets: Vec<(Print, Vec<usize>)> = vec![];
    for (i, r) in p.into_iter().enumerate() {
        let Some(r) = r.flatten() else { continue }; if f.off() { return None } if !seen.insert((l[i].1.size, r.h, r.v, r.color.clone())) { continue }
        match sets.iter_mut().find(|s| alike(&s.0, &r)) { Some(s) => s.1.push(i), None => sets.push((r, vec![i])) }
    }
    let mut out: Vec<Group> = sets.into_iter().filter(|s| s.1.len() > 1).map(|s| best(s.1.into_iter().map(|i| one(&l[i], crate::info::dimensions(&l[i].0))).collect(), true)).collect();
    sort(&mut out); Some(out)
}
/// 그사이 지우거나 바뀐 파일을 뺀 묶음. 하나만 남은 묶음은 사라집니다.
pub fn fresh(l: &[Group]) -> Vec<(usize, Group)> {
    l.iter().enumerate().filter_map(|(i, g)| { let ok: Vec<usize> = (0..g.files.len()).filter(|&k| entry::one(&g.files[k].path).is_some_and(|e| (e.size, e.modified) == (g.files[k].size, g.files[k].modified))).collect(); if ok.len() < 2 { return None } if ok.len() == g.files.len() { return Some((i, g.clone())) } Some((i, best(ok.into_iter().map(|k| g.files[k].clone()).collect(), g.files.iter().any(|f| f.dim.is_some())))) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 비스듬한 무늬에 동그라미 하나. shift로 조금씩 다른 사진을 만듭니다.
    fn art(w: usize, h: usize, cx: f32, light: i32) -> Vec<u8> { (0..w * h).flat_map(|i| { let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32); let c = if (x - cx).powi(2) + (y - 0.4).powi(2) < 0.05 { [220, 90, 60] } else { [(x * 160.0) as i32 + 30, (y * 200.0) as i32 + 20, ((1.0 - x) * 140.0) as i32 + 40] }; [(c[0] + light).clamp(0, 255) as u8, (c[1] + light).clamp(0, 255) as u8, (c[2] + light).clamp(0, 255) as u8, 255] }).collect() }
    #[test]
    fn prints() {
        let a = print(128, 96, &art(128, 96, 0.3, 0)).unwrap();
        assert!(alike(&a, &print(64, 48, &art(64, 48, 0.3, 0)).unwrap()), "크기만 다름"); assert!(alike(&a, &print(128, 96, &art(128, 96, 0.3, 6)).unwrap()), "조금 밝음");
        assert!(!alike(&a, &print(128, 96, &art(128, 96, 0.75, 0)).unwrap()), "다른 자리"); assert!(!alike(&a, &print(96, 128, &art(96, 128, 0.3, 0)).unwrap()), "세로 사진");
        let flat = |c: u8| print(64, 64, &[c, c, c, 255].repeat(64 * 64)).unwrap(); assert!(!alike(&flat(10), &flat(240)), "검은 그림과 흰 그림");
    }
    #[test]
    fn copy_names() { for n in ["사진 (2).jpg", "보고서 - 복사본.docx", "a - Copy.txt", "x - コピー.png"] { assert!(copied(n), "{n}") } for n in ["사진.jpg", "(2).jpg", "여행 (2026).jpg", "copyright.txt"] { assert!(!copied(n), "{n}") } }
}
