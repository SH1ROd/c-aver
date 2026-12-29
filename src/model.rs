use serde::Serialize;

#[derive(Debug, Clone)]
pub struct ScanConfig {
    pub roots: Vec<String>,
    pub min_dir_bytes: u64,
    pub max_depth: usize,
    pub top_files: usize,
    pub top_children: usize,
    pub top_exts: usize,
    pub collapse_os: bool,
    pub redact: bool,
    pub threads: Option<usize>,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            roots: vec!["C:\\".to_string()],
            min_dir_bytes: 100 * 1024 * 1024, // 100 MiB
            max_depth: 6,
            top_files: 25,
            top_children: 15,
            top_exts: 3,
            collapse_os: false,
            redact: false,
            threads: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskSnapshot {
    pub schema_version: &'static str,
    pub generated_at_utc: String,
    pub scan_duration_ms: u64,
    pub roots: Vec<String>,
    pub volume: Option<VolumeInfo>,
    pub system_baseline: SystemBaseline,
    pub scan_stats: ScanStats,
    pub trees: Vec<DirNode>,
    pub largest_files: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VolumeInfo {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub free_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WslDistroInfo {
    pub name: String,
    pub base_path: String,
    pub version: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SystemBaseline {
    pub hiberfil_bytes: Option<u64>,
    pub pagefile_bytes: Option<u64>,
    pub swapfile_bytes: Option<u64>,
    pub recycle_bin_bytes: Option<u64>,
    pub recycle_bin_items: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wsl_distros: Vec<WslDistroInfo>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ScanStats {
    pub scanned_bytes: u64,
    pub logical_bytes: u64,
    pub files_scanned: u64,
    pub dirs_scanned: u64,
    pub access_denied_dirs: u64,
    pub reparse_points_skipped: u64,
    pub cloud_placeholders_skipped: u64,
    pub unaccounted_bytes: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopFileHint {
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirNode {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub logical_bytes: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub latest_mtime_unix: i64,
    pub stale_30d_bytes: u64,
    pub stale_90d_bytes: u64,
    pub top_exts: Vec<ExtStat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dominant_file: Option<TopFileHint>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<DirNode>,
    #[serde(skip_serializing_if = "is_zero_usize")]
    pub omitted_children_count: usize,
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub omitted_children_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtStat {
    pub ext: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    pub path: String,
    pub bytes: u64,
    pub logical_bytes: u64,
    pub mtime_unix: i64,
}

fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

/// Convert Unix timestamp (seconds) to `YYYY-MM-DD` UTC string without external date crates.
pub fn format_unix_date(unix_secs: i64) -> String {
    if unix_secs <= 0 {
        return "-".to_string();
    }
    let days = unix_secs.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Convert Unix timestamp (seconds) to `YYYY-MM-DDTHH:MM:SSZ` UTC string.
pub fn format_unix_iso_utc(unix_secs: i64) -> String {
    if unix_secs <= 0 {
        return "1970-01-01T00:00:00Z".to_string();
    }
    let days = unix_secs.div_euclid(86_400);
    let rem = unix_secs.rem_euclid(86_400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Howard Hinnant's algorithm: days since 1970-01-01 -> (year, month, day).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

/// Human-readable binary size (e.g. `12.32 GB`, `456.0 MB`, `8.1 KB`).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    let b = bytes as f64;
    if b >= TIB {
        format!("{:.2} TB", b / TIB)
    } else if b >= GIB {
        format!("{:.2} GB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Redact `C:\Users\<username>` into `C:\Users\<USER>` when requested.
pub fn redact_path(path: &str, username: Option<&str>) -> String {
    let Some(user) = username else {
        return path.to_string();
    };
    if user.is_empty() {
        return path.to_string();
    }
    let needle = format!("\\Users\\{user}");
    let lower_path = path.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    if let Some(idx) = lower_path.find(&lower_needle) {
        let end = idx + needle.len();
        let at_boundary = end == path.len()
            || path.as_bytes().get(end) == Some(&b'\\')
            || path.as_bytes().get(end) == Some(&b'/');
        if at_boundary {
            let mut out = String::with_capacity(path.len());
            out.push_str(&path[..idx]);
            out.push_str("\\Users\\<USER>");
            out.push_str(&path[end..]);
            return out;
        }
    }
    path.to_string()
}

pub fn redact_snapshot(snapshot: &mut DiskSnapshot, username: Option<&str>) {
    let Some(user) = username else {
        return;
    };
    for r in &mut snapshot.roots {
        *r = redact_path(r, Some(user));
    }
    for d in &mut snapshot.system_baseline.wsl_distros {
        d.base_path = redact_path(&d.base_path, Some(user));
    }
    for t in &mut snapshot.trees {
        redact_dir_node(t, user);
    }
    for f in &mut snapshot.largest_files {
        f.path = redact_path(&f.path, Some(user));
    }
}

fn redact_dir_node(node: &mut DirNode, user: &str) {
    if node.name.eq_ignore_ascii_case(user)
        && node
            .path
            .to_ascii_lowercase()
            .ends_with(&format!("\\users\\{}", user.to_ascii_lowercase()))
    {
        node.name = "<USER>".to_string();
    }
    node.path = redact_path(&node.path, Some(user));
    for c in &mut node.children {
        redact_dir_node(c, user);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(100 * 1024 * 1024), "100.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn test_format_unix_dates() {
        assert_eq!(format_unix_date(0), "-");
        assert_eq!(format_unix_date(1_700_000_000), "2023-11-14");
        assert_eq!(format_unix_iso_utc(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn test_redact_path() {
        assert_eq!(
            redact_path(r"C:\Users\alice\AppData\Local", Some("alice")),
            r"C:\Users\<USER>\AppData\Local"
        );
        assert_eq!(
            redact_path(r"C:\Users\ALICE", Some("alice")),
            r"C:\Users\<USER>"
        );
        // Should not redact partial prefix match
        assert_eq!(
            redact_path(r"C:\Users\alice2\Documents", Some("alice")),
            r"C:\Users\alice2\Documents"
        );
    }
}
