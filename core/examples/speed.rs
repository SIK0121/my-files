//! 스캔 속도와 목록 크기 재기: cargo run --release --example speed -- 폴더
use filebrook_core::index::{self, Index, Progress};
fn main() {
    let t = std::time::Instant::now(); let x = index::scan(std::env::args().skip(1).map(Into::into).collect(), &Progress::default()).unwrap(); println!("스캔 {}개 {:?}", x.count(), t.elapsed());
    let f = std::env::temp_dir().join("speed.bin"); x.save(&f).unwrap(); println!("목록 파일 {}KB", std::fs::metadata(&f).unwrap().len() / 1024);
    let t = std::time::Instant::now(); let x = Index::load(&f).unwrap(); println!("불러오기 {:?}", t.elapsed());
    let t = std::time::Instant::now(); println!("찾기 {}개 {:?}", x.search("일_49", false).len(), t.elapsed());
    let t = std::time::Instant::now(); println!("폴더 {}개 크기 {:?}", x.totals().len(), t.elapsed()); let _ = std::fs::remove_file(f);
}
