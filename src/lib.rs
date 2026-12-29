pub mod format_json;
pub mod format_md;
pub mod model;
pub mod scanner;
pub mod win32;

pub use format_json::render_json;
pub use format_md::{MdOptions, render_markdown, render_markdown_with_options};
pub use model::{
    DirNode, DiskSnapshot, ExtStat, FileEntry, ScanConfig, ScanStats, SystemBaseline, TopFileHint,
    VolumeInfo, WslDistroInfo,
};
pub use scanner::scan_drive;
