//! 일괄 이름 바꾸기: 규칙으로 새 이름을 정합니다. 여기서는 파일을 바꾸지 않습니다.
use crate::{entry, ops};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::PathBuf};
use unicode_normalization::UnicodeNormalization;

/// 화면에서 고른 규칙. 예약 작업도 같은 모양으로 저장합니다.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Rule {
    pub find: String, pub rep: String,
    /** left, right, range. 비면 지우지 않음 */ pub cut: String, pub cn: usize, pub ca: usize, pub cb: usize,
    /** date, text, num, keep의 순서 */ pub order: Vec<String>,
    #[serde(rename = "dateOn")] pub date_on: bool, /** shot, made, mod */ pub date: String, pub fmt: String,
    #[serde(rename = "textOn")] pub text_on: bool, pub text: String, pub num: bool, pub from: u64, pub dig: usize, pub keep: bool,
    pub sep: String, /** lower, upper. 비면 그대로 */ pub ext: String, /** num, skip */ pub clash: String,
}
impl Default for Rule {
    fn default() -> Self { Rule { find: "".into(), rep: "".into(), cut: "".into(), cn: 0, ca: 1, cb: 0, order: ["date", "text", "num", "keep"].map(Into::into).into(), date_on: false, date: "shot".into(), fmt: "YYYY-MM-DD".into(), text_on: false, text: "".into(), num: false, from: 1, dig: 1, keep: true, sep: "_".into(), ext: "".into(), clash: "num".into() } }
}
/// 날짜는 "2026-10-09 17:56" 모양이고, 없으면 비어 있습니다.
#[derive(Clone, Debug, Default)]
pub struct Src { pub path: PathBuf, pub dir: bool, pub shot: String, pub made: String, pub modified: String }
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Plan { pub path: PathBuf, pub from: String, pub to: String, /** 지울 글자의 [시작, 끝) */ pub x: usize, pub y: usize, /** new, same, num, skip, empty, bad */ pub st: &'static str, pub kind: &'static str }

fn span(r: &Rule, n: usize) -> (usize, usize) {
    match r.cut.as_str() { "left" => (0, r.cn.min(n)), "right" => (n - r.cn.min(n), n), "range" => { let (a, b) = (r.ca.max(1), r.cb.min(n)); if b >= a { (a - 1, b) } else { (0, 0) } } _ => (0, 0) }
}
/// (확장명을 뺀 새 이름, 확장명, 지울 글자의 자리)
fn compose(r: &Rule, f: &Src, name: &str, i: usize) -> (String, String, usize, usize) {
    let (stem, ext) = match name.rfind('.') { Some(k) if k > 0 && !f.dir => name.split_at(k), _ => (name, "") };
    let ch: Vec<char> = stem.chars().collect(); let (x, y) = span(r, ch.len());
    let mut keep: String = ch[..x].iter().chain(&ch[y..]).collect();
    if !r.find.is_empty() { keep = keep.replace(&*r.find.nfc().collect::<String>(), &r.rep) }
    let day = [match r.date.as_str() { "mod" => &f.modified, "made" => &f.made, _ => &f.shot }, &f.made, &f.modified].into_iter().find(|s| !s.is_empty()).map(|s| s.chars().take(10).collect::<String>()).unwrap_or_default();
    let day = match r.fmt.as_str() { "YYYYMMDD" => day.replace('-', ""), "YYMMDD" => day.replace('-', "").chars().skip(2).collect(), _ => day };
    let part = |k: &str| match k {
        "date" if r.date_on => day.clone(), "text" if r.text_on => r.text.clone(),
        "num" if r.num => format!("{:0w$}", r.from.saturating_add(i as u64), w = r.dig.clamp(1, 9)), "keep" if r.keep => keep.trim().to_string(), _ => String::new(),
    };
    let base = r.order.iter().map(|k| part(k)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(&r.sep);
    let base: String = base.chars().filter(|c| *c >= ' ' && !"\\/:*?\"<>|".contains(*c)).collect();
    let ext = match r.ext.as_str() { "lower" => ext.to_lowercase(), "upper" => ext.to_uppercase(), _ => ext.into() };
    let base = base.trim(); (if ext.is_empty() { base.trim_end_matches(['.', ' ']) } else { base }.into(), ext, x, y)
}

/// 화면에 보이는 순서대로 받아 새 이름을 정합니다. taken은 폴더마다 이미 있는 이름(소문자)입니다.
pub fn plan(r: &Rule, files: &[Src], taken: &HashMap<PathBuf, HashSet<String>>) -> Vec<Plan> {
    let own = |f: &Src| f.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let at = |f: &Src| f.path.parent().map(ops::low).unwrap_or_default();
    // Mac에서 온 풀어 쓴 한글도 화면에 보이는 글자 수로 셉니다.
    let names: Vec<(String, String)> = files.iter().map(|f| { let n = own(f); let c = n.nfc().collect(); (n, c) }).collect();
    let made: Vec<_> = files.iter().zip(&names).enumerate().map(|(i, (f, n))| compose(r, f, &n.1, i)).collect();
    // 이름이 그대로인 파일의 자리를 먼저 맡아 둡니다. 건너뛴 파일이 생기면 그 이름도 맡고 다시 정합니다.
    let mut mine: HashMap<PathBuf, HashSet<String>> = HashMap::new(); for (f, n) in files.iter().zip(&names) { mine.entry(at(f)).or_default().insert(n.0.to_lowercase()); }
    let mut st: Vec<Option<&'static str>> = made.iter().zip(&names).map(|((b, e, ..), n)| if b.is_empty() { Some("empty") } else { let t = format!("{b}{e}"); if t == n.1 { Some("same") } else if !ops::good_name(&t) { Some("bad") } else { None } }).collect();
    loop {
        let mut used: HashMap<PathBuf, HashSet<String>> = HashMap::new();
        for (d, l) in taken { let m = mine.get(d); used.insert(d.clone(), l.iter().filter(|n| !m.is_some_and(|m| m.contains(*n))).cloned().collect()); }
        for ((f, n), s) in files.iter().zip(&names).zip(&st) { if s.is_some() { used.entry(at(f)).or_default().insert(n.0.to_lowercase()); } }
        let (mut out, mut again) = (Vec::with_capacity(files.len()), false);
        for (i, f) in files.iter().enumerate() {
            let (b, e, x, y) = &made[i]; let from = names[i].1.clone();
            let mut p = Plan { path: f.path.clone(), to: from.clone(), from, x: *x, y: *y, st: st[i].unwrap_or("new"), kind: if f.dir { "folder" } else { entry::kind(&names[i].0) } };
            if st[i].is_none() {
                let u = used.entry(at(f)).or_default(); let mut to = format!("{b}{e}");
                if u.contains(&to.to_lowercase()) {
                    if r.clash == "skip" { st[i] = Some("skip"); again = true; out.push(p); continue }
                    to = (2u64..).map(|k| format!("{b} ({k}){e}")).find(|t| !u.contains(&t.to_lowercase())).unwrap(); p.st = "num";
                    if !ops::good_name(&to) { st[i] = Some("bad"); again = true; out.push(p); continue }
                    if to == p.from { p.st = "same" }
                }
                u.insert(to.to_lowercase()); p.to = to;
            }
            out.push(p);
        }
        if !again { return out }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(n: &str) -> Src { Src { path: PathBuf::from("d").join(n), shot: "2026-10-09 17:56".into(), made: "2026-10-12 21:05".into(), ..Default::default() } }
    fn go(r: Rule, l: &[&str], other: &[&str]) -> Vec<(String, &'static str)> { let t = HashMap::from([(PathBuf::from("d"), l.iter().chain(other).map(|s| s.to_lowercase()).collect())]); plan(&r, &l.iter().map(|n| f(n)).collect::<Vec<_>>(), &t).into_iter().map(|p| (p.to, p.st)).collect() }
    #[test]
    fn builds_names_in_order() {
        let r = Rule { date_on: true, text_on: true, text: "제주".into(), num: true, dig: 3, keep: false, ext: "lower".into(), ..Default::default() };
        assert_eq!(go(r.clone(), &["IMG_1.HEIC", "IMG_2.JPG"], &[]), [("2026-10-09_제주_001.heic".into(), "new"), ("2026-10-09_제주_002.jpg".into(), "new")]);
        assert_eq!(go(Rule { order: ["num", "text"].map(Into::into).into(), sep: "-".into(), ..r.clone() }, &["a.b"], &[]), [("001-제주.b".into(), "new")]);
        assert_eq!(go(Rule { date: "made".into(), fmt: "YYMMDD".into(), num: false, text_on: false, ..r }, &["a.b", "c.b"], &["261012 (2).b"]), [("261012.b".into(), "new"), ("261012 (3).b".into(), "num")]);
    }
    #[test]
    fn cuts_and_replaces() {
        let c = |cut: &str, cn, ca, cb| Rule { cut: cut.into(), cn, ca, cb, ..Default::default() };
        assert_eq!(go(c("left", 4, 0, 0), &["IMG_벚꽃.jpg"], &[])[0].0, "벚꽃.jpg"); assert_eq!(go(c("right", 1, 0, 0), &["벚꽃1.jpg"], &[])[0].0, "벚꽃.jpg"); assert_eq!(go(c("range", 0, 2, 3), &["abcd.x"], &[])[0].0, "ad.x");
        assert_eq!(go(c("left", 99, 0, 0), &["abc.jpg"], &[]), [("abc.jpg".into(), "empty")]);
        // 풀어 쓴 한글도 글자 하나로 셉니다.
        assert_eq!(go(c("left", 1, 0, 0), &["\u{1112}\u{1161}\u{11ab}글.txt"], &[])[0].0, "글.txt");
        assert_eq!(go(Rule { find: "가".into(), rep: "나:?".into(), ..Default::default() }, &["가방.txt"], &[])[0].0, "나방.txt");
        assert_eq!(go(Rule { find: "x".into(), rep: "CON".into(), ..Default::default() }, &["x.txt"], &[]), [("x.txt".into(), "bad")]);
    }
    #[test]
    fn clashes() {
        let r = Rule { find: "a".into(), rep: "b".into(), ..Default::default() }; let skip = Rule { clash: "skip".into(), ..r.clone() };
        // 이름이 그대로인 파일의 자리는 빼앗지 않습니다.
        assert_eq!(go(r.clone(), &["a.t", "b.t"], &[]), [("b (2).t".into(), "num"), ("b.t".into(), "same")]);
        assert_eq!(go(skip, &["a.t", "b.t"], &[]), [("a.t".into(), "skip"), ("b.t".into(), "same")]);
        // 비게 될 이름은 쓸 수 있습니다.
        assert_eq!(go(Rule { num: true, keep: false, ..Default::default() }, &["2.t", "1.t"], &[]), [("1.t".into(), "new"), ("2.t".into(), "new")]);
    }
}

/// 파일을 살펴보고 새 이름을 정합니다. 찍은 날짜는 필요할 때만 읽습니다.
/// 이름이 바뀌는 것만 작업 항목으로
pub fn items(l: Vec<Plan>) -> Vec<ops::Item> { l.into_iter().filter(|p| p.from != p.to).map(|p| ops::Item { to: Some(p.path.with_file_name(&p.to)), from: p.path, ..Default::default() }).collect() }
pub fn look(paths: &[PathBuf], rule: &Rule, shot: &mut dyn FnMut(&std::path::Path, entry::Entry) -> String) -> Vec<Plan> {
    let mut taken = HashMap::new(); let need = rule.date_on && rule.date == "shot";
    let l: Vec<Src> = paths.iter().filter_map(|p| {
        let e = entry::one(p)?; if let Some(d) = p.parent() { taken.entry(ops::low(d)).or_insert_with(|| std::fs::read_dir(d).map(|r| r.flatten().map(|x| x.file_name().to_string_lossy().to_lowercase()).collect()).unwrap_or_default()); }
        let (made, modified, dir) = (entry::when(e.created), entry::when(e.modified), e.dir); let shot = if need { shot(p, e) } else { String::new() }; Some(Src { path: p.clone(), dir, shot, made, modified })
    }).collect();
    plan(rule, &l, &taken)
}
