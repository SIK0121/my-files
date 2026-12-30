//! 화면에 보이는 목록: 정렬하고, 월별로 묶고, 보이는 줄만 꺼냅니다.
use crate::{entry::{self, Entry}, info, marks::{Group, Marks}, ops::low, sys};
use serde::Serialize;
use std::{cmp::Ordering, collections::HashMap, path::{Path, PathBuf}, sync::Arc};

pub struct Item { pub at: Arc<Path>, pub e: Entry, pub shot: Option<String> }
impl Item {
    pub fn new(at: Arc<Path>, e: Entry) -> Self { Item { at, e, shot: None } }
    pub fn path(&self) -> PathBuf { self.at.join(&self.e.name) }
}

enum Line { Item(u32), Month(String, usize), Group(Group, usize) }

#[derive(Default)]
pub struct View { pub items: Vec<Item>, lines: Vec<Line>, types: HashMap<String, String>, /** 즐겨찾기 항목마다 그룹의 이름. 그룹이 없으면 비어 있습니다 */ of: Vec<String> }

#[derive(Serialize, Default, Debug)]
pub struct Row {
    /// 월 이름 줄이면 "2026-10"
    #[serde(skip_serializing_if = "Option::is_none")] pub month: Option<String>,
    /// 즐겨찾기의 그룹 이름 줄. "그룹 없음"은 비어 있습니다
    #[serde(skip_serializing_if = "Option::is_none")] pub group: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub hot: bool, #[serde(skip_serializing_if = "std::ops::Not::not")] pub shut: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub n: Option<usize>,
    pub path: String, pub at: String, pub name: String, pub dir: bool, pub kind: &'static str, pub size: u64, pub typ: String,
    pub made: String, #[serde(rename = "mod")] pub modified: String, pub shot: String, pub online: bool, #[serde(skip_serializing_if = "std::ops::Not::not")] pub pin: bool, pub hidden: bool, #[serde(skip_serializing_if = "std::ops::Not::not")] pub gone: bool,
}

/// 찍은 날짜를 기억해 두는 곳. 파일이 바뀌면 다시 읽습니다.
#[derive(Default)]
pub struct Shots(HashMap<PathBuf, (i64, u64, String)>);
impl Shots {
    pub fn of(&mut self, p: &Path, e: Entry) -> String { self.get(&mut Item::new(p.parent().unwrap_or(p).into(), e)) }
    fn get(&mut self, i: &mut Item) -> String {
        if let Some(s) = &i.shot { return s.clone() }
        let s = if i.e.dir || i.e.flags & entry::ONLINE != 0 || !matches!(entry::kind(&i.e.name), "image" | "video") { String::new() } else {
            let p = i.path();
            match self.0.get(&p) { Some((m, z, s)) if (*m, *z) == (i.e.modified, i.e.size) => s.clone(), _ => { let s = info::shot(&p); self.0.insert(p, (i.e.modified, i.e.size, s.clone())); s } }
        };
        i.shot = Some(s.clone());
        s
    }
}

impl View {
    pub fn new(items: Vec<Item>) -> Self { View { items, ..Default::default() } }
    /// 그룹 열과 그룹별 목록에 쓸 그룹의 이름을 붙입니다. 정렬하기 전에 부릅니다.
    pub fn grouped(&mut self, m: &Marks) { let g = m.grouped(); self.of = self.items.iter().map(|i| g.get(&low(&i.path())).map(|s| s.to_string()).unwrap_or_default()).collect() }
    fn typ(&mut self, e: &Entry) -> String {
        let k = if e.dir { "/".into() } else { entry::ext(&e.name) };
        self.types.entry(k).or_insert_with_key(|k| sys::type_name(k)).clone()
    }

    /// 폴더가 먼저, 값이 없는 항목은 항상 맨 아래. key가 비어 있으면 이름순입니다.
    pub fn arrange(&mut self, key: &str, asc: bool, month: bool, shots: &mut Shots) {
        let dir = |o: Ordering| if asc { o } else { o.reverse() };
        if key == "shot" || month { for i in &mut self.items { shots.get(i); } }
        let types: Vec<String> = if key == "type" { let e: Vec<Entry> = self.items.iter().map(|i| i.e.clone()).collect(); e.iter().map(|e| self.typ(e)).collect() } else { vec![] };
        let names: Vec<sys::SortKey> = self.items.iter().map(|i| sys::sort_key(&i.e.name)).collect();
        let ats: Vec<String> = if key == "path" { self.items.iter().map(|i| i.at.to_string_lossy().to_lowercase()).collect() } else { vec![] };
        let of: Vec<sys::SortKey> = if key == "grp" { self.of.iter().map(|g| sys::sort_key(g)).collect() } else { vec![] };
        let last = |a: bool, b: bool, o: Ordering| match (a, b) { (true, true) => Ordering::Equal, (true, _) => Ordering::Greater, (_, true) => Ordering::Less, _ => dir(o) };
        let mut ix: Vec<u32> = (0..self.items.len() as u32).collect();
        let it = &self.items;
        ix.sort_by(|&a, &b| {
            let (a, b) = (a as usize, b as usize); let (x, y) = (&it[a].e, &it[b].e);
            let name = || sys::compare(&names[a], &names[b]);
            y.dir.cmp(&x.dir).then_with(|| match key {
                "size" if !x.dir => dir(x.size.cmp(&y.size)),
                "type" => dir(types[a].cmp(&types[b])),
                "mod" => last(x.modified == 0, y.modified == 0, x.modified.cmp(&y.modified)),
                "made" => last(x.created == 0, y.created == 0, x.created.cmp(&y.created)),
                "shot" => { let (s, t) = (it[a].shot.as_deref().unwrap_or(""), it[b].shot.as_deref().unwrap_or("")); last(s.is_empty(), t.is_empty(), s.cmp(t)) }
                "grp" if !of.is_empty() => last(self.of[a].is_empty(), self.of[b].is_empty(), sys::compare(&of[a], &of[b])),
                "path" => dir(ats[a].cmp(&ats[b])),
                "name" => dir(name()),
                _ => Ordering::Equal,
            }).then_with(name)
        });
        self.lines = if !month { ix.into_iter().map(Line::Item).collect() } else {
            let (d, f): (Vec<u32>, Vec<u32>) = ix.into_iter().partition(|&i| it[i as usize].e.dir);
            let mut m: std::collections::BTreeMap<String, Vec<u32>> = Default::default();
            for i in f { let x = &it[i as usize]; let s = x.shot.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| entry::when(x.e.created)); m.entry(s.chars().take(7).collect()).or_default().push(i) }
            d.into_iter().map(Line::Item).chain(m.into_iter().rev().flat_map(|(k, v)| std::iter::once(Line::Month(k, v.len())).chain(v.into_iter().map(Line::Item)))).collect()
        };
    }

    /// 정렬한 목록을 그룹으로 묶습니다. 그룹은 만든 순서대로, "그룹 없음"은 맨 아래에 놓고, 접힌 그룹의 항목은 뺍니다.
    pub fn fold(&mut self, groups: &[Group], shut: bool) {
        if groups.is_empty() { return } let ix: Vec<u32> = self.lines.iter().filter_map(|l| if let Line::Item(i) = l { Some(*i) } else { None }).collect(); self.lines.clear();
        for g in groups.iter().map(|g| Group { items: vec![], ..g.clone() }).chain([Group { shut, ..Default::default() }]) {
            let l: Vec<u32> = ix.iter().copied().filter(|&i| self.of[i as usize] == g.name).collect(); let shut = g.shut;
            self.lines.push(Line::Group(g, l.len())); if !shut { self.lines.extend(l.into_iter().map(Line::Item)) }
        }
    }
    /// 목록에 나와 있는 항목. 접힌 그룹의 항목은 빠집니다.
    pub fn shown(&self) -> impl Iterator<Item = &Item> { self.lines.iter().filter_map(|l| if let Line::Item(i) = l { Some(&self.items[*i as usize]) } else { None }) }

    pub fn len(&self) -> usize { self.lines.len() }
    pub fn is_empty(&self) -> bool { self.lines.is_empty() }

    pub fn rows(&mut self, start: usize, count: usize, shot: bool, shots: &mut Shots) -> Vec<Row> {
        let end = start.saturating_add(count).min(self.lines.len());
        (start.min(end)..end).map(|l| match &self.lines[l] {
            Line::Group(g, n) => Row { group: Some(g.name.clone()), hot: g.hot, shut: g.shut, n: Some(*n), ..Default::default() },
            Line::Month(k, n) => Row { month: Some(k.clone()), n: Some(*n), ..Default::default() },
            Line::Item(i) => {
                let i = *i as usize; let s = if shot { shots.get(&mut self.items[i]) } else { String::new() };
                let e = self.items[i].e.clone(); let typ = self.typ(&e);
                Row { path: self.items[i].path().to_string_lossy().into(), at: self.items[i].at.to_string_lossy().into(), kind: if e.dir { "folder" } else { entry::kind(&e.name) },
                    dir: e.dir, size: e.size, typ, made: entry::when(e.created), modified: entry::when(e.modified), shot: s, online: e.flags & entry::ONLINE != 0, pin: e.flags & entry::PIN != 0, hidden: entry::is_hidden(e.flags), gone: e.flags & entry::GONE != 0, name: e.name, ..Default::default() }
            }
        }).collect()
    }

    /// 선택에 쓰는 (줄 번호, 경로, 크기, 갈래). 월 이름 줄은 빼고 폴더는 넣습니다.
    pub fn keys(&self, from: usize, to: usize) -> Vec<(usize, String, u64, &'static str)> {
        let end = to.saturating_add(1).min(self.lines.len());
        (from.min(end)..end).filter_map(|l| match self.lines[l] { Line::Item(i) => { let x = &self.items[i as usize]; Some((l, x.path().to_string_lossy().into_owned(), x.e.size, if x.e.dir { "folder" } else { entry::kind(&x.e.name) })) } _ => None }).collect()
    }
}
