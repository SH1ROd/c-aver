use std::collections::HashMap;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use rayon::prelude::*;

use crate::model::{
    DirNode, DiskSnapshot, ExtStat, FileEntry, ScanConfig, ScanStats, TopFileHint,
    format_unix_iso_utc, redact_snapshot,
};
use crate::win32;

const SECS_30_DAYS: i64 = 30 * 86_400;
const SECS_90_DAYS: i64 = 90 * 86_400;
const MAX_EXT_TRACKED_PER_MERGE: usize = 8;
const MIN_DOMINANT_FILE_BYTES: u64 = 10 * 1024 * 1024; // 10 MiB

struct ScanCtx {
    now_unix: i64,
    cutoff_30d: i64,
    cutoff_90d: i64,
    min_dir_bytes: u64,
    max_depth: usize,
    top_files: usize,
    top_children: usize,
    top_exts: usize,
    collapse_os: bool,
}

struct NodeResult {
    node: DirNode,
    access_denied_dirs: u64,
    reparse_points_skipped: u64,
    cloud_placeholders_skipped: u64,
    ext_map: HashMap<String, u64>,
    largest_files: Vec<FileEntry>,
    max_file: Option<(String, u64)>,
}

pub fn scan_drive(config: &ScanConfig) -> DiskSnapshot {
    let start = Instant::now();
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let roots: Vec<String> = if config.roots.is_empty() {
        vec!["C:\\".to_string()]
    } else {
        config.roots.iter().map(|r| normalize_root(r)).collect()
    };

    let primary_root = &roots[0];
    let volume = win32::query_volume_info(primary_root);
    let system_baseline = win32::query_system_baseline(primary_root);

    let ctx = ScanCtx {
        now_unix,
        cutoff_30d: now_unix.saturating_sub(SECS_30_DAYS),
        cutoff_90d: now_unix.saturating_sub(SECS_90_DAYS),
        min_dir_bytes: config.min_dir_bytes,
        max_depth: config.max_depth,
        top_files: config.top_files,
        top_children: config.top_children,
        top_exts: config.top_exts,
        collapse_os: config.collapse_os,
    };

    let run_scan = || {
        if roots.len() == 1 {
            vec![scan_dir(&roots[0], &roots[0], 0, &ctx)]
        } else {
            roots
                .par_iter()
                .map(|r| scan_dir(r, r, 0, &ctx))
                .collect::<Vec<_>>()
        }
    };

    let results = if let Some(threads) = config.threads {
        if let Ok(pool) = rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .build()
        {
            pool.install(run_scan)
        } else {
            run_scan()
        }
    } else {
        run_scan()
    };

    let mut trees = Vec::with_capacity(results.len());
    let mut scanned_bytes: u64 = 0;
    let mut logical_bytes: u64 = 0;
    let mut files_scanned: u64 = 0;
    let mut dirs_scanned: u64 = 0;
    let mut access_denied_dirs: u64 = 0;
    let mut reparse_points_skipped: u64 = 0;
    let mut cloud_placeholders_skipped: u64 = 0;
    let mut largest_files: Vec<FileEntry> = Vec::new();

    for r in results {
        scanned_bytes = scanned_bytes.saturating_add(r.node.bytes);
        logical_bytes = logical_bytes.saturating_add(r.node.logical_bytes);
        files_scanned += r.node.file_count;
        dirs_scanned += r.node.dir_count + 1;
        access_denied_dirs += r.access_denied_dirs;
        reparse_points_skipped += r.reparse_points_skipped;
        cloud_placeholders_skipped += r.cloud_placeholders_skipped;

        for f in r.largest_files {
            if config.top_files > 0 {
                let min_in_top = if largest_files.len() >= config.top_files {
                    largest_files.last().map(|x| x.bytes).unwrap_or(0)
                } else {
                    0
                };
                if f.bytes > min_in_top {
                    insert_top_file(&mut largest_files, f, config.top_files);
                }
            }
        }
        trees.push(r.node);
    }

    let is_single_drive_root = roots.len() == 1
        && roots[0].len() == 3
        && roots[0].as_bytes()[1] == b':'
        && roots[0].as_bytes()[2] == b'\\';

    let unaccounted_bytes = if is_single_drive_root {
        volume
            .as_ref()
            .map(|v| v.used_bytes as i64 - scanned_bytes as i64)
    } else {
        None
    };

    let scan_stats = ScanStats {
        scanned_bytes,
        logical_bytes,
        files_scanned,
        dirs_scanned,
        access_denied_dirs,
        reparse_points_skipped,
        cloud_placeholders_skipped,
        unaccounted_bytes,
    };

    let mut snapshot = DiskSnapshot {
        schema_version: "2.0",
        generated_at_utc: format_unix_iso_utc(ctx.now_unix),
        scan_duration_ms: start.elapsed().as_millis() as u64,
        roots,
        volume,
        system_baseline,
        scan_stats,
        trees,
        largest_files,
    };

    if config.redact {
        let username = std::env::var("USERNAME").ok();
        redact_snapshot(&mut snapshot, username.as_deref());
    }

    snapshot
}

fn normalize_root(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        format!("{trimmed}\\")
    } else if trimmed.len() > 3 && trimmed.ends_with('\\') {
        trimmed.trim_end_matches('\\').to_string()
    } else {
        trimmed.to_string()
    }
}

fn join_win_path(parent: &str, name: &str) -> String {
    let mut out = String::with_capacity(parent.len() + name.len() + 1);
    out.push_str(parent);
    if !parent.ends_with('\\') {
        out.push('\\');
    }
    out.push_str(name);
    out
}

fn extract_ext(filename: &str) -> String {
    if let Some(pos) = filename.rfind('.')
        && pos > 0
        && pos + 1 < filename.len()
    {
        let ext = &filename[pos..];
        if ext.len() <= 16 {
            return ext.to_ascii_lowercase();
        }
    }
    "(noext)".to_string()
}

fn is_os_dir(path: &str, depth: usize) -> bool {
    if depth != 1 {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    lower.ends_with(r":\windows")
        || lower.ends_with(r":\program files")
        || lower.ends_with(r":\program files (x86)")
}

fn scan_dir(path: &str, name: &str, depth: usize, ctx: &ScanCtx) -> NodeResult {
    let entries = match win32::read_dir_fast(path) {
        Ok(e) => e,
        Err(_) => {
            return NodeResult {
                node: DirNode {
                    name: name.to_string(),
                    path: path.to_string(),
                    bytes: 0,
                    logical_bytes: 0,
                    file_count: 0,
                    dir_count: 0,
                    latest_mtime_unix: 0,
                    stale_30d_bytes: 0,
                    stale_90d_bytes: 0,
                    top_exts: Vec::new(),
                    dominant_file: None,
                    children: Vec::new(),
                    omitted_children_count: 0,
                    omitted_children_bytes: 0,
                },
                access_denied_dirs: 1,
                reparse_points_skipped: 0,
                cloud_placeholders_skipped: 0,
                ext_map: HashMap::new(),
                largest_files: Vec::new(),
                max_file: None,
            };
        }
    };

    let mut bytes: u64 = 0;
    let mut logical_bytes: u64 = 0;
    let mut file_count: u64 = 0;
    let mut dir_count: u64 = 0;
    let mut latest_mtime: i64 = 0;
    let mut stale_30d_bytes: u64 = 0;
    let mut stale_90d_bytes: u64 = 0;
    let mut access_denied_dirs: u64 = 0;
    let mut reparse_points_skipped: u64 = 0;
    let mut cloud_placeholders_skipped: u64 = 0;

    let mut ext_map: HashMap<String, u64> = HashMap::new();
    let mut largest_files: Vec<FileEntry> = Vec::new();
    let mut max_file: Option<(String, u64)> = None;
    let mut subdirs: Vec<(String, String)> = Vec::new();

    for entry in entries {
        if entry.is_dir {
            if entry.is_reparse {
                reparse_points_skipped += 1;
                continue;
            }
            dir_count += 1;
            let child_path = join_win_path(path, &entry.name);
            subdirs.push((child_path, entry.name));
        } else {
            if entry.is_cloud_placeholder {
                cloud_placeholders_skipped += 1;
                continue;
            }
            if entry.is_reparse {
                reparse_points_skipped += 1;
                continue;
            }

            let actual = if entry.is_sparse_or_compressed {
                let full_path = join_win_path(path, &entry.name);
                win32::get_allocated_size(&full_path, entry.logical_size)
            } else {
                entry.logical_size
            };

            bytes = bytes.saturating_add(actual);
            logical_bytes = logical_bytes.saturating_add(entry.logical_size);
            file_count += 1;

            if entry.mtime_unix > latest_mtime {
                latest_mtime = entry.mtime_unix;
            }
            if entry.mtime_unix > 0 {
                if entry.mtime_unix < ctx.cutoff_30d {
                    stale_30d_bytes = stale_30d_bytes.saturating_add(actual);
                }
                if entry.mtime_unix < ctx.cutoff_90d {
                    stale_90d_bytes = stale_90d_bytes.saturating_add(actual);
                }
            }

            if actual > 0 {
                let ext = extract_ext(&entry.name);
                *ext_map.entry(ext).or_insert(0) += actual;

                if max_file.as_ref().map(|(_, s)| actual > *s).unwrap_or(true) {
                    max_file = Some((entry.name.clone(), actual));
                }

                if ctx.top_files > 0 {
                    let min_in_top = if largest_files.len() >= ctx.top_files {
                        largest_files.last().map(|f| f.bytes).unwrap_or(0)
                    } else {
                        0
                    };
                    if actual > min_in_top {
                        let full_path = join_win_path(path, &entry.name);
                        insert_top_file(
                            &mut largest_files,
                            FileEntry {
                                path: full_path,
                                bytes: actual,
                                logical_bytes: entry.logical_size,
                                mtime_unix: entry.mtime_unix,
                            },
                            ctx.top_files,
                        );
                    }
                }
            }
        }
    }

    let child_results: Vec<NodeResult> = if subdirs.len() > 1 && depth < 6 {
        subdirs
            .into_par_iter()
            .map(|(child_path, child_name)| scan_dir(&child_path, &child_name, depth + 1, ctx))
            .collect()
    } else {
        subdirs
            .into_iter()
            .map(|(child_path, child_name)| scan_dir(&child_path, &child_name, depth + 1, ctx))
            .collect()
    };

    let collapse_here = ctx.collapse_os && is_os_dir(path, depth);
    let mut kept_children: Vec<DirNode> = Vec::new();
    let mut omitted_children_count: usize = 0;
    let mut omitted_children_bytes: u64 = 0;

    for child in child_results {
        bytes = bytes.saturating_add(child.node.bytes);
        logical_bytes = logical_bytes.saturating_add(child.node.logical_bytes);
        file_count += child.node.file_count;
        dir_count += child.node.dir_count;
        if child.node.latest_mtime_unix > latest_mtime {
            latest_mtime = child.node.latest_mtime_unix;
        }
        stale_30d_bytes = stale_30d_bytes.saturating_add(child.node.stale_30d_bytes);
        stale_90d_bytes = stale_90d_bytes.saturating_add(child.node.stale_90d_bytes);
        access_denied_dirs += child.access_denied_dirs;
        reparse_points_skipped += child.reparse_points_skipped;
        cloud_placeholders_skipped += child.cloud_placeholders_skipped;

        if let Some((cname, csize)) = child.max_file
            && max_file.as_ref().map(|(_, s)| csize > *s).unwrap_or(true)
        {
            max_file = Some((cname, csize));
        }

        for (ext, sz) in child.ext_map {
            *ext_map.entry(ext).or_insert(0) += sz;
        }

        if ctx.top_files > 0 && !child.largest_files.is_empty() {
            for f in child.largest_files {
                let min_in_top = if largest_files.len() >= ctx.top_files {
                    largest_files.last().map(|x| x.bytes).unwrap_or(0)
                } else {
                    0
                };
                if f.bytes > min_in_top {
                    insert_top_file(&mut largest_files, f, ctx.top_files);
                }
            }
        }

        if !collapse_here && depth < ctx.max_depth && child.node.bytes >= ctx.min_dir_bytes {
            kept_children.push(child.node);
        } else if child.node.bytes > 0 {
            omitted_children_count += 1;
            omitted_children_bytes = omitted_children_bytes.saturating_add(child.node.bytes);
        }
    }

    kept_children.sort_unstable_by_key(|a| std::cmp::Reverse(a.bytes));
    if kept_children.len() > ctx.top_children {
        for extra in kept_children.drain(ctx.top_children..) {
            omitted_children_count += 1;
            omitted_children_bytes = omitted_children_bytes.saturating_add(extra.bytes);
        }
    }

    let mut ext_vec: Vec<(String, u64)> = ext_map.into_iter().collect();
    ext_vec.sort_unstable_by_key(|a| std::cmp::Reverse(a.1));

    let top_exts: Vec<ExtStat> = ext_vec
        .iter()
        .take(ctx.top_exts)
        .map(|(ext, b)| ExtStat {
            ext: ext.clone(),
            bytes: *b,
        })
        .collect();

    let pruned_ext_map: HashMap<String, u64> = ext_vec
        .into_iter()
        .take(MAX_EXT_TRACKED_PER_MERGE)
        .collect();

    // Mark dominant_file if a single file accounts for >= 30% of this directory and >= 10 MiB.
    let dominant_file = max_file.as_ref().and_then(|(fname, fbytes)| {
        if *fbytes >= MIN_DOMINANT_FILE_BYTES && bytes > 0 && (*fbytes * 100 / bytes) >= 30 {
            Some(TopFileHint {
                name: fname.clone(),
                bytes: *fbytes,
            })
        } else {
            None
        }
    });

    NodeResult {
        node: DirNode {
            name: name.to_string(),
            path: path.to_string(),
            bytes,
            logical_bytes,
            file_count,
            dir_count,
            latest_mtime_unix: latest_mtime,
            stale_30d_bytes,
            stale_90d_bytes,
            top_exts,
            dominant_file,
            children: kept_children,
            omitted_children_count,
            omitted_children_bytes,
        },
        access_denied_dirs,
        reparse_points_skipped,
        cloud_placeholders_skipped,
        ext_map: pruned_ext_map,
        largest_files,
        max_file,
    }
}

fn insert_top_file(list: &mut Vec<FileEntry>, entry: FileEntry, cap: usize) {
    let pos = list
        .binary_search_by(|probe| entry.bytes.cmp(&probe.bytes))
        .unwrap_or_else(|e| e);
    if pos < cap {
        list.insert(pos, entry);
        if list.len() > cap {
            list.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_root() {
        assert_eq!(normalize_root("C:"), "C:\\");
        assert_eq!(normalize_root("C:\\"), "C:\\");
        assert_eq!(normalize_root("C:\\Users\\test\\"), "C:\\Users\\test");
    }

    #[test]
    fn test_extract_ext() {
        assert_eq!(extract_ext("rootfs.VHDX"), ".vhdx");
        assert_eq!(extract_ext("README"), "(noext)");
        assert_eq!(extract_ext(".gitignore"), "(noext)");
    }

    #[test]
    fn test_insert_top_file() {
        let mut list = Vec::new();
        for sz in [10, 50, 20, 100, 40] {
            insert_top_file(
                &mut list,
                FileEntry {
                    path: format!("f{sz}"),
                    bytes: sz,
                    logical_bytes: sz,
                    mtime_unix: 0,
                },
                3,
            );
        }
        let sizes: Vec<u64> = list.iter().map(|f| f.bytes).collect();
        assert_eq!(sizes, vec![100, 50, 40]);
    }
}
