use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashSet};
use std::fmt::Write;

use crate::model::{DirNode, DiskSnapshot, format_bytes, format_unix_date};

#[derive(Clone, Debug)]
pub struct MdOptions {
    /// Target character budget for the entire Markdown output (`0` = unlimited).
    pub budget_chars: usize,
}

impl Default for MdOptions {
    fn default() -> Self {
        Self {
            budget_chars: 12_000,
        }
    }
}

#[derive(Eq, PartialEq)]
struct Candidate {
    bytes: u64,
    tree_idx: usize,
    path_indices: Vec<usize>,
}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> Ordering {
        self.bytes
            .cmp(&other.bytes)
            .then_with(|| other.path_indices.len().cmp(&self.path_indices.len()))
    }
}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn render_markdown(snap: &DiskSnapshot) -> String {
    render_markdown_with_options(snap, &MdOptions::default())
}

pub fn render_markdown_with_options(snap: &DiskSnapshot, opts: &MdOptions) -> String {
    let mut header = String::with_capacity(2048);

    let roots_label = snap
        .roots
        .iter()
        .map(|r| format!("`{r}`"))
        .collect::<Vec<_>>()
        .join(", ");

    let _ = writeln!(
        header,
        "# Disk Snapshot ({roots_label}) — {} ({} ms)\n",
        snap.generated_at_utc, snap.scan_duration_ms
    );

    // 1. Volume & System Baseline
    let _ = writeln!(header, "## Volume & Baseline");
    if let Some(v) = &snap.volume {
        let _ = writeln!(
            header,
            "- **Capacity**: {} used / {} total — **{} free ({:.1}%)**",
            format_bytes(v.used_bytes),
            format_bytes(v.total_bytes),
            format_bytes(v.free_bytes),
            v.free_pct
        );
    }

    let mut sys_parts: Vec<String> = Vec::new();
    if let Some(b) = snap.system_baseline.hiberfil_bytes {
        sys_parts.push(format!("hiberfil.sys: {}", format_bytes(b)));
    } else {
        sys_parts.push("hiberfil.sys: none".to_string());
    }
    if let Some(b) = snap.system_baseline.pagefile_bytes {
        sys_parts.push(format!("pagefile.sys: {}", format_bytes(b)));
    }
    if let Some(b) = snap.system_baseline.swapfile_bytes {
        sys_parts.push(format!("swapfile.sys: {}", format_bytes(b)));
    }
    if let (Some(b), Some(n)) = (
        snap.system_baseline.recycle_bin_bytes,
        snap.system_baseline.recycle_bin_items,
    ) {
        sys_parts.push(format!("Recycle Bin: {} ({n} items)", format_bytes(b)));
    }
    if !sys_parts.is_empty() {
        let _ = writeln!(header, "- **System files**: {}", sys_parts.join(" | "));
    }

    if !snap.system_baseline.wsl_distros.is_empty() {
        let wsl_list: Vec<String> = snap
            .system_baseline
            .wsl_distros
            .iter()
            .map(|d| format!("{} (WSL{}, `{}`)", d.name, d.version, d.base_path))
            .collect();
        let _ = writeln!(header, "- **WSL distros**: {}", wsl_list.join(" | "));
    }

    let st = &snap.scan_stats;
    let mut cov = format!(
        "- **Scan coverage**: {} on-disk ({} logical) across {} files, {} dirs | denied: {}, reparse skipped: {}, cloud skipped: {}",
        format_bytes(st.scanned_bytes),
        format_bytes(st.logical_bytes),
        st.files_scanned,
        st.dirs_scanned,
        st.access_denied_dirs,
        st.reparse_points_skipped,
        st.cloud_placeholders_skipped
    );
    if let Some(unacc) = st.unaccounted_bytes
        && unacc > 0
    {
        let _ = write!(
            cov,
            " | unaccounted (system/VSS/denied): {}",
            format_bytes(unacc as u64)
        );
    }
    let _ = writeln!(header, "{cov}\n");

    // 3. Pre-render Global Largest Files so we know exact remaining budget for the tree.
    let mut footer = String::with_capacity(2048);
    if !snap.largest_files.is_empty() {
        let _ = writeln!(
            footer,
            "## Largest Files (Top {})",
            snap.largest_files.len()
        );
        let _ = writeln!(footer, "| Size | Modified | Path |");
        let _ = writeln!(footer, "|---:|---|---|");
        for f in &snap.largest_files {
            let size_col = if f.logical_bytes > f.bytes + (f.bytes / 10)
                && f.logical_bytes > 10 * 1024 * 1024
            {
                format!(
                    "{} *(logical {})*",
                    format_bytes(f.bytes),
                    format_bytes(f.logical_bytes)
                )
            } else {
                format_bytes(f.bytes)
            };
            let _ = writeln!(
                footer,
                "| {} | {} | `{}` |",
                size_col,
                format_unix_date(f.mtime_unix),
                f.path
            );
        }
    }

    // 2. Adaptive Directory Tree with Best-First budget allocation
    let expanded = select_expanded_nodes(
        &snap.trees,
        opts.budget_chars,
        header.len() + footer.len() + 64,
    );

    let mut out = String::with_capacity(header.len() + footer.len() + 8192);
    out.push_str(&header);
    let _ = writeln!(out, "## Directory Tree (by on-disk size)");
    for (tree_idx, tree) in snap.trees.iter().enumerate() {
        let mut path_indices = Vec::new();
        render_node(&mut out, tree, tree_idx, &mut path_indices, &expanded);
    }
    let _ = writeln!(out);
    out.push_str(&footer);
    out
}

fn node_at<'a>(trees: &'a [DirNode], tree_idx: usize, path_indices: &[usize]) -> &'a DirNode {
    let mut cur = &trees[tree_idx];
    for &i in path_indices {
        cur = &cur.children[i];
    }
    cur
}

fn format_node_line(node: &DirNode, depth: usize) -> String {
    let indent = "  ".repeat(depth);
    let label = if depth == 0 {
        node.path.as_str()
    } else {
        node.name.as_str()
    };

    let stale_30_pct = if node.bytes > 0 {
        ((node.stale_30d_bytes as f64 / node.bytes as f64) * 100.0).round() as u64
    } else {
        0
    };
    let stale_90_pct = if node.bytes > 0 {
        ((node.stale_90d_bytes as f64 / node.bytes as f64) * 100.0).round() as u64
    } else {
        0
    };

    let exts = if node.top_exts.is_empty() {
        String::new()
    } else {
        let joined: Vec<String> = node
            .top_exts
            .iter()
            .map(|e| format!("{} {}", e.ext, format_bytes(e.bytes)))
            .collect();
        format!(" | exts: {}", joined.join(", "))
    };

    let top_hint = match &node.dominant_file {
        Some(h) => format!(" | top: `{}` {}", h.name, format_bytes(h.bytes)),
        None => String::new(),
    };

    format!(
        "{indent}- `{label}` — **{}** ({} files | mtime {} | >30d {}%, >90d {}%{exts}{top_hint})\n",
        format_bytes(node.bytes),
        node.file_count,
        format_unix_date(node.latest_mtime_unix),
        stale_30_pct,
        stale_90_pct,
    )
}

/// Best-First selection of which directory nodes to expand within `budget_chars`.
/// Returns `None` when unlimited (`budget_chars == 0`), meaning expand everything.
fn select_expanded_nodes(
    trees: &[DirNode],
    budget_chars: usize,
    fixed_overhead: usize,
) -> Option<HashSet<(usize, Vec<usize>)>> {
    if budget_chars == 0 {
        return None;
    }

    let mut used = fixed_overhead;
    let mut expanded: HashSet<(usize, Vec<usize>)> = HashSet::new();
    let mut heap: BinaryHeap<Candidate> = BinaryHeap::new();

    for (tree_idx, root) in trees.iter().enumerate() {
        used += format_node_line(root, 0).len();
        if !root.children.is_empty() {
            heap.push(Candidate {
                bytes: root.bytes,
                tree_idx,
                path_indices: Vec::new(),
            });
        }
    }

    while let Some(cand) = heap.pop() {
        let node = node_at(trees, cand.tree_idx, &cand.path_indices);
        let child_depth = cand.path_indices.len() + 1;
        let expansion_cost: usize = node
            .children
            .iter()
            .map(|c| format_node_line(c, child_depth).len())
            .sum::<usize>()
            + if node.omitted_children_count > 0 {
                52
            } else {
                0
            };

        // Always allow expanding roots (depth 0) even if budget is tight.
        let is_root = cand.path_indices.is_empty();
        if !is_root && used + expansion_cost > budget_chars {
            continue;
        }

        used += expansion_cost;
        expanded.insert((cand.tree_idx, cand.path_indices.clone()));

        for (i, child) in node.children.iter().enumerate() {
            if !child.children.is_empty() {
                let mut next_path = cand.path_indices.clone();
                next_path.push(i);
                heap.push(Candidate {
                    bytes: child.bytes,
                    tree_idx: cand.tree_idx,
                    path_indices: next_path,
                });
            }
        }
    }

    Some(expanded)
}

fn render_node(
    out: &mut String,
    node: &DirNode,
    tree_idx: usize,
    path_indices: &mut Vec<usize>,
    expanded: &Option<HashSet<(usize, Vec<usize>)>>,
) {
    let depth = path_indices.len();
    out.push_str(&format_node_line(node, depth));

    let should_expand = match expanded {
        None => true,
        Some(set) => set.contains(&(tree_idx, path_indices.clone())),
    };

    if should_expand && !node.children.is_empty() {
        for (i, child) in node.children.iter().enumerate() {
            path_indices.push(i);
            render_node(out, child, tree_idx, path_indices, expanded);
            path_indices.pop();
        }
        if node.omitted_children_count > 0 && node.omitted_children_bytes > 0 {
            let child_indent = "  ".repeat(depth + 1);
            let _ = writeln!(
                out,
                "{child_indent}- *(+{} smaller subdirs totaling {})*",
                node.omitted_children_count,
                format_bytes(node.omitted_children_bytes)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ScanStats, SystemBaseline};

    fn dummy_node(name: &str, bytes: u64, children: Vec<DirNode>) -> DirNode {
        DirNode {
            name: name.to_string(),
            path: format!("C:\\{name}"),
            bytes,
            logical_bytes: bytes,
            file_count: 10,
            dir_count: children.len() as u64,
            latest_mtime_unix: 1_700_000_000,
            stale_30d_bytes: bytes / 2,
            stale_90d_bytes: 0,
            top_exts: Vec::new(),
            dominant_file: None,
            children,
            omitted_children_count: 0,
            omitted_children_bytes: 0,
        }
    }

    #[test]
    fn test_budget_prioritizes_largest_branch() {
        let big_child = dummy_node("BigLeaf", 9_000_000_000, Vec::new());
        let big_branch = dummy_node("BigBranch", 10_000_000_000, vec![big_child]);
        let small_child = dummy_node("SmallLeaf", 200_000_000, Vec::new());
        let small_branch = dummy_node("SmallBranch", 300_000_000, vec![small_child]);
        let root = dummy_node("C:\\", 10_300_000_000, vec![big_branch, small_branch]);

        let snap = DiskSnapshot {
            schema_version: "2.0",
            generated_at_utc: "2026-12-17T00:00:00Z".to_string(),
            scan_duration_ms: 10,
            roots: vec!["C:\\".to_string()],
            volume: None,
            system_baseline: SystemBaseline::default(),
            scan_stats: ScanStats::default(),
            trees: vec![root],
            largest_files: Vec::new(),
        };

        // Tight budget that allows root + BigBranch expansion, but not SmallBranch expansion
        let md = render_markdown_with_options(&snap, &MdOptions { budget_chars: 700 });
        assert!(md.contains("BigLeaf"), "largest branch should be expanded");
        assert!(
            !md.contains("SmallLeaf"),
            "smaller branch should stay collapsed under tight budget"
        );
    }
}
