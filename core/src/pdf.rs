//! PDF 합치기와 나누기. 쪽과 그 쪽이 쓰는 것만 새 문서에 옮겨 담습니다.
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId};
use std::{collections::HashMap, fs::File, io::{BufWriter, Write}, path::Path};

use crate::ops::Res;
/// 망가진 문서를 읽다가 멈추더라도 프로그램은 계속 돌아가게 합니다. 여러 겹으로 된 문서를 읽으면 스택을 많이 쓰고, 모자라면 프로그램이 종료되므로 스택이 큰 스레드에서 실행합니다.
pub(crate) fn calm<T: Send>(f: impl FnOnce() -> Res<T> + Send) -> Res<T> { std::thread::scope(|s| std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, f).map_err(|_| "other".to_string())?.join().unwrap_or_else(|_| Err("broken".into()))) }
fn load(p: &Path) -> Res<Document> {
    calm(|| { let d = Document::load(p).map_err(|e| match e { lopdf::Error::IO(e) => crate::ops::why(&e), _ => "broken".into() })?; if d.trailer.get(b"Encrypt").is_ok() { return Err("password".into()) } Ok(d) })
}
pub fn pages(p: &Path) -> Res<usize> { let n = load(p)?.get_pages().len(); if n == 0 { Err("broken".into()) } else { Ok(n) } }

/// 위쪽 묶음에서 물려받는 값(크기, 방향, 글꼴)을 쪽에 직접 적습니다.
fn whole(d: &Document, id: ObjectId) -> Res<Dictionary> {
    let mut page = d.get_dictionary(id).map_err(|_| "broken")?.clone(); let mut up = page.get(b"Parent").and_then(Object::as_reference).ok();
    for _ in 0..64 { let Some(u) = up.and_then(|u| d.get_dictionary(u).ok()) else { break }; for k in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] { if !page.has(k) { if let Ok(v) = u.get(k) { page.set(k, v.clone()) } } } up = u.get(b"Parent").and_then(Object::as_reference).ok() }
    page.remove(b"Parent"); page.remove(b"StructParents"); Ok(page)
}
struct Out { d: Document, root: ObjectId, kids: Vec<Object> }
impl Out {
    fn new() -> Self { let mut d = Document::with_version("1.7"); let root = d.new_object_id(); Out { d, root, kids: vec![] } }
    /// src의 쪽들을 뒤에 붙입니다.
    fn add(&mut self, src: &Document, ids: &[ObjectId]) -> Res<()> {
        let mut map: HashMap<ObjectId, ObjectId> = ids.iter().map(|i| (*i, self.d.new_object_id())).collect(); let mut todo = vec![];
        for id in ids { let mut p = whole(src, *id)?; self.dict(src, &mut p, &mut map, &mut todo); p.set("Parent", self.root); let n = map[id]; self.d.objects.insert(n, Object::Dictionary(p)); self.kids.push(n.into()); }
        while let Some(id) = todo.pop() { let mut o = src.get_object(id).cloned().unwrap_or(Object::Null); self.fix(src, &mut o, &mut map, &mut todo); self.d.objects.insert(map[&id], o); } Ok(())
    }
    fn dict(&mut self, src: &Document, d: &mut Dictionary, map: &mut HashMap<ObjectId, ObjectId>, todo: &mut Vec<ObjectId>) { for (_, v) in d.iter_mut() { self.fix(src, v, map, todo) } }
    fn fix(&mut self, src: &Document, o: &mut Object, map: &mut HashMap<ObjectId, ObjectId>, todo: &mut Vec<ObjectId>) {
        match o {
            Object::Reference(id) => {
                if let Some(n) = map.get(id) { *o = (*n).into(); return }
                // 넣지 않는 쪽으로 가는 링크는 끊습니다. 그러지 않으면 다른 쪽까지 통째로 딸려 옵니다.
                if src.get_dictionary(*id).is_ok_and(|d| d.get(b"Type").and_then(Object::as_name).is_ok_and(|t| t == b"Page" || t == b"Pages" || t == b"Catalog")) { *o = Object::Null; return }
                let n = self.d.new_object_id(); map.insert(*id, n); todo.push(*id); *o = n.into();
            }
            Object::Array(a) => for v in a { self.fix(src, v, map, todo) }, Object::Dictionary(d) => self.dict(src, d, map, todo), Object::Stream(s) => self.dict(src, &mut s.dict, map, todo), _ => {}
        }
    }
    fn write(mut self, to: &Path) -> Res<()> {
        let n = self.kids.len(); let count = n as i64; self.d.objects.insert(self.root, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => self.kids, "Count" => count })); let c = self.d.add_object(dictionary! { "Type" => "Catalog", "Pages" => self.root }); self.d.trailer.set("Root", c);
        let io = |e: std::io::Error| crate::ops::why(&e); let mut f = BufWriter::new(File::create(to).map_err(io)?); self.d.save_to(&mut f).map_err(io)?; f.flush().map_err(io)?; drop(f);
        // 다시 열어 쪽 수가 맞는지 확인한 것만 남깁니다.
        if pages(to)? != n { return Err("broken".into()) } Ok(())
    }
}
pub fn merge(l: &[&Path], to: &Path, mut step: impl FnMut(&Path) -> Res<()>) -> Result<(), (usize, String)> {
    let mut o = Out::new(); for (i, p) in l.iter().enumerate() { step(p).map_err(|w| (i, w))?; let d = load(p).map_err(|w| (i, w))?; let ids: Vec<_> = d.get_pages().into_values().collect(); if ids.is_empty() { return Err((i, "broken".into())) } calm(|| o.add(&d, &ids)).map_err(|w| (i, w))? } calm(|| o.write(to)).map_err(|w| (0, w))
}
pub struct Source(Document, Vec<ObjectId>);
impl Source {
    pub fn open(p: &Path) -> Res<Self> { let d = load(p)?; let l = d.get_pages().into_values().collect(); Ok(Source(d, l)) }
    /// a쪽부터 z쪽까지(1부터 셈)
    pub fn part(&self, a: usize, z: usize, to: &Path) -> Res<()> { let ids = a.checked_sub(1).and_then(|a| self.1.get(a..z)).filter(|l| !l.is_empty()).ok_or("range")?; calm(|| { let mut o = Out::new(); o.add(&self.0, ids)?; o.write(to) }) }
}
