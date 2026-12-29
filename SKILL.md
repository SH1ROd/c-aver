---
name: c-aver
description: Ultra-fast, read-only Windows disk telemetry collector that produces an objective, token-budgeted snapshot of disk usage for LLM decision-making. Use this before running slow PowerShell/shell directory scans when investigating Windows disk space or C: drive cleanup.
---

# c-aver — Fast Windows Disk Snapshot Skill

`c-aver` is a strictly **read-only** native Windows CLI that scans an entire drive in ~1–2 seconds and returns objective disk metadata (volume baseline, registered WSL distros, Best-First token-budgeted directory tree with staleness/extension/dominant-file hints, and global top-N largest files).

## When to Use

- The user reports low disk space (`ENOSPC`, full `C:\` drive) or asks what is taking up space on Windows.
- You need to drill down into one or more large directories (`AppData\Local`, `AppData\Roaming`, `ProgramData`, user home) without burning time on slow `Get-ChildItem -Recurse` loops.

## Recommended Workflow

1. **Overview scan** (~1.5s, fits cleanly in context without truncation):
   ```powershell
   c-aver C:\ --collapse-os --budget 12000 --top-files 20
   ```
   For machine-readable output:
   ```powershell
   c-aver C:\ --format json-compact --min-mb 200 --depth 6 --top-files 25
   ```

2. **Multi-directory drill-down** in a single call (<200ms):
   ```powershell
   c-aver "$env:LOCALAPPDATA\SomeApp" "$env:APPDATA\OtherApp" --min-mb 20 --depth 4 --top-files 15
   ```

3. **Analyze & Propose**:
   - Use the objective signals (`mtime`, `>30d`/`>90d` staleness, top extensions, inline `top:` dominant file hints, WSL registry paths, sparse vs logical size, largest files) to distinguish rebuildable caches/archives/temp files from irreplaceable user data, sessions, saves, and OS files.
   - Present candidate cleanup items with exact paths and sizes, and always ask the user for confirmation before deleting anything.
   - **Windows long-path tip**: If PowerShell 5.1 `Remove-Item` fails with `DirectoryNotFoundException` on paths >260 chars, use `cmd /c rd /s /q "\\?\<FullPath>"`.
