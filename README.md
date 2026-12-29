# c-aver

**Ultra-fast, objective Windows disk telemetry collector designed for LLM context input.**

> 极速、纯客观的 Windows 磁盘元数据采集器：1–2 秒扫完整个盘，产出省 Token 的 Markdown / JSON 快照，直接喂给任意大模型（ChatGPT / Claude / Gemini / DeepSeek）或 AI Agent（Codex / Claude Code / Antigravity），让模型第一轮就能精准判断哪些能清、哪些不能动。

`c-aver` does **not** hardcode brittle cleanup rules and **never** deletes your files. It is strictly **read-only** (~960 KB single `.exe`, zero dependencies).

## Why?

- **Models keep getting smarter** — hardcoding cleanup heuristics quickly goes stale (especially for AI tools, local models, WSL `.vhdx`, IDE caches, and developer toolchains).
- **Eliminate slow back-and-forth scanning** — instead of an AI agent running 10+ slow PowerShell `Get-ChildItem -Recurse` commands, `c-aver` delivers the complete factual picture in ~1.5 seconds (~900k files).
- **Token-budgeted Best-First tree expansion (`--budget`)** — automatically expands the largest directories first within your target character budget, so outputs never overflow context windows.
- **Accurate Windows filesystem semantics** — skips reparse points/junctions (no double counting), skips OneDrive cloud placeholders (no accidental downloads), queries `GetCompressedFileSizeW` for sparse/compressed files (like WSL `.vhdx`), and reads registered WSL distros directly from the registry (<1 ms, never wakes VMs).

## Install

### Option 1: Download Prebuilt Binary (Recommended)
Download `c-aver-*-x86_64-pc-windows-msvc.exe` from [GitHub Releases](../../releases) — single file, zero dependencies, ready to run.

### Option 2: Build from Source
```powershell
git clone https://github.com/SH1ROd/c-aver.git
cd c-aver
cargo build --release
# Output: .\target\release\c-aver.exe (~960 KB)
```

## Quick Start

```powershell
# Scan C:\ within a 12,000-char budget, collapsing Windows/Program Files, redact username, copy to clipboard
.\c-aver.exe C:\ --collapse-os --redact --clip

# Scan D:\ (works on any drive or folder)
.\c-aver.exe D:\ --budget 12000 --redact --clip

# Drill down into multiple directories in one shot (shared baseline header)
.\c-aver.exe "$env:LOCALAPPDATA" "$env:APPDATA" --min-mb 100 --budget 12000

# Structured JSON output for AI Agents / MCP / frontends
.\c-aver.exe C:\ --format json-compact --min-mb 200 --depth 6
```

## Example Output

```markdown
# Disk Snapshot (`C:\`) — 2026-12-17T18:37:10Z (1506 ms)

## Volume & Baseline
- **Capacity**: 155.24 GB used / 200.00 GB total — **44.76 GB free (22.4%)**
- **System files**: hiberfil.sys: none | pagefile.sys: 4.50 GB | swapfile.sys: 16.0 MB | Recycle Bin: 0 B (0 items)
- **WSL distros**: docker-desktop (WSL2, `D:\Docker\wsl\DockerDesktopWSL\main`)
- **Scan coverage**: 144.38 GB on-disk (144.40 GB logical) across 925414 files, 133999 dirs | denied: 107, reparse skipped: 158, cloud skipped: 0

## Directory Tree (by on-disk size)
- `C:\` — **144.38 GB** (925414 files | mtime 2026-12-17 | >30d 71%, >90d 61% | exts: .dll 40.83 GB, (noext) 15.79 GB, .exe 14.93 GB)
  - `Users` — **72.31 GB** (725413 files | mtime 2026-12-17 | >30d 72%, >90d 57% | exts: (noext) 13.21 GB, .dll 10.27 GB, .exe 6.70 GB)
    - `<USER>` — **72.30 GB** (...)
      - `AppData` — **55.84 GB** (...)
        - `Roaming` — **29.22 GB** (...)
          - `PotPlayerMini64` — **8.85 GB** (5137 files | mtime 2026-05-01 | >30d 100%, >90d 100% | exts: .bin 4.56 GB, .dll 3.95 GB | top: `ggml-large-v3.bin` 2.88 GB)
  - `Windows` — **25.72 GB** (...)
```

## CLI Options

| Flag | Default | Description |
|---|---|---|
| `[PATHS]...` | `C:\` | One or more target drives or directories to scan |
| `-f, --format <FORMAT>` | `md` | Output format: `md`, `json`, `json-compact` |
| `--min-mb <N>` | `100` | Minimum directory size (MiB) to include in the tree |
| `--depth <N>` | `6` | Maximum directory tree depth to preserve during scan |
| `--budget <CHARS>` | `12000` | Target character budget for Markdown output (`0` = unlimited; Best-First expansion by size) |
| `--collapse-os` | `false` | Keep `Windows` and `Program Files*` as single summary lines to reserve budget for user data |
| `--top-files <N>` | `25` | Number of global largest files to include |
| `--top-children <N>` | `15` | Maximum subdirectories shown per parent directory |
| `--redact` | `false` | Mask current Windows username (`C:\Users\<USER>`) |
| `--clip` | `false` | Copy rendered snapshot directly to Windows clipboard |
| `-o, --output <FILE>` | stdout | Write snapshot to a file |
| `-j, --threads <N>` | all cores | Override worker thread count |

## Using with AI Agents

See [SKILL.md](./SKILL.md) to give Codex, Claude Code, Antigravity, or any other AI coding agent instant access to `c-aver`.

## License

[MIT](./LICENSE)
