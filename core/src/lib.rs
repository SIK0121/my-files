//! Filebrook의 화면과 상관없는 부분: 폴더 읽기, 정렬, 첫 스캔, 설정, 파일 작업.
//! 파일을 바꾸는 코드는 ops와 bin에만 있습니다.
pub mod auto;
pub mod backup;
pub mod bin;
pub mod archive;
pub mod clean;
pub mod compare;
pub mod convert;
pub mod pdf;
pub mod dupes;
pub mod text;
pub mod entry;
pub mod health;
pub mod history;
pub mod index;
pub mod info;
pub mod jobs;
pub mod links;
pub mod marks;
pub mod naming;
pub mod net;
pub mod news;
pub mod ops;
pub mod place;
pub mod settings;
pub mod store;
pub mod usage;
pub mod view;

#[cfg(windows)]
#[path = "sys_windows.rs"]
pub mod sys;
#[cfg(not(windows))]
#[path = "sys_other.rs"]
pub mod sys;
