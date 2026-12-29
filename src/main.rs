use std::fs;
use std::path::PathBuf;

use clap::{Parser, ValueEnum};

use c_aver::{MdOptions, ScanConfig, render_json, render_markdown_with_options, scan_drive, win32};

#[derive(Copy, Clone, Debug, ValueEnum)]
enum OutputFormat {
    /// Compact, token-efficient Markdown for LLM chat / context input
    Md,
    /// Structured JSON for AI agents, MCP tools, and frontends
    Json,
    /// Minified single-line JSON
    JsonCompact,
}

#[derive(Parser, Debug)]
#[command(
    name = "c-aver",
    version,
    about = "Ultra-fast, objective Windows disk telemetry collector for LLM context input"
)]
struct Cli {
    /// One or more target drives or directories to scan (defaults to C:\)
    #[arg(default_values_t = vec!["C:\\".to_string()])]
    paths: Vec<String>,

    /// Output format
    #[arg(short, long, value_enum, default_value_t = OutputFormat::Md)]
    format: OutputFormat,

    /// Minimum directory size in MiB to include in the tree
    #[arg(long, default_value_t = 100)]
    min_mb: u64,

    /// Maximum directory tree depth to preserve during scan
    #[arg(long, default_value_t = 6)]
    depth: usize,

    /// Target character budget for Markdown output (0 = unlimited; expands largest dirs first)
    #[arg(long, default_value_t = 12_000)]
    budget: usize,

    /// Collapse Windows / Program Files into single summary lines to save tokens for user data
    #[arg(long)]
    collapse_os: bool,

    /// Number of largest files to include globally
    #[arg(long, default_value_t = 25)]
    top_files: usize,

    /// Maximum subdirectories shown per parent directory
    #[arg(long, default_value_t = 15)]
    top_children: usize,

    /// Mask current Windows username (C:\Users\<USER>) for privacy
    #[arg(long)]
    redact: bool,

    /// Copy output directly to the Windows clipboard
    #[arg(long)]
    clip: bool,

    /// Write output to a file path instead of stdout
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Override worker thread count (defaults to all logical CPU cores)
    #[arg(short = 'j', long)]
    threads: Option<usize>,
}

fn main() {
    let cli = Cli::parse();

    let config = ScanConfig {
        roots: cli.paths,
        min_dir_bytes: cli.min_mb.saturating_mul(1024 * 1024),
        max_depth: cli.depth,
        top_files: cli.top_files,
        top_children: cli.top_children,
        top_exts: 3,
        collapse_os: cli.collapse_os,
        redact: cli.redact,
        threads: cli.threads,
    };

    let snapshot = scan_drive(&config);

    let rendered = match cli.format {
        OutputFormat::Md => render_markdown_with_options(
            &snapshot,
            &MdOptions {
                budget_chars: cli.budget,
            },
        ),
        OutputFormat::Json => match render_json(&snapshot, true) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("c-aver: JSON serialization failed: {e}");
                std::process::exit(1);
            }
        },
        OutputFormat::JsonCompact => match render_json(&snapshot, false) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("c-aver: JSON serialization failed: {e}");
                std::process::exit(1);
            }
        },
    };

    if cli.clip {
        match win32::copy_to_clipboard(&rendered) {
            Ok(()) => eprintln!(
                "c-aver: copied snapshot to clipboard ({} chars, scanned in {} ms)",
                rendered.len(),
                snapshot.scan_duration_ms
            ),
            Err(e) => eprintln!("c-aver: warning: clipboard copy failed: {e}"),
        }
    }

    if let Some(out_path) = cli.output {
        if let Err(e) = fs::write(&out_path, &rendered) {
            eprintln!("c-aver: failed to write {}: {e}", out_path.display());
            std::process::exit(1);
        }
        eprintln!(
            "c-aver: wrote snapshot to {} ({} bytes, scanned in {} ms)",
            out_path.display(),
            rendered.len(),
            snapshot.scan_duration_ms
        );
    } else if !cli.clip {
        print!("{rendered}");
    }
}
