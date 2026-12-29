---
name: c-aver
description: 极速、纯只读的 Windows 磁盘元数据采集工具，可在 1–2 秒内生成按 Token 预算裁剪的客观磁盘快照，供大模型直接决策。排查 Windows C 盘/D 盘空间不足（ENOSPC）或磁盘占用时优先调用，替代慢速 PowerShell 递归扫描。
---

# c-aver — Windows 极速磁盘快照 Skill

`c-aver` 是一个严格**只读**的 Windows 原生 CLI 工具，能在 1–2 秒内完成整盘扫描，输出客观磁盘事实（卷基线、WSL 发行版注册表信息、按体积优先展开的自适应目录树、新鲜度/扩展名画像/主导文件内联提示，以及全局 Top-N 最大单文件）。

## 适用场景

- 用户遇到 C 盘/D 盘空间不足（`ENOSPC`）或想排查磁盘空间被什么占用。
- 需要快速细分 `AppData\Local`、`AppData\Roaming`、`ProgramData` 或用户目录，避免耗时的 `Get-ChildItem -Recurse` 扫描。

## 推荐工作流

1. **全盘概览扫描**（约 1.5 秒，自动控长不截断）：
   ```powershell
   c-aver C:\ --collapse-os --budget 12000 --top-files 20
   ```
   如需结构化 JSON：
   ```powershell
   c-aver C:\ --format json-compact --min-mb 200 --depth 6 --top-files 25
   ```

2. **多目录单次并发钻取**（通常 <200 ms）：
   ```powershell
   c-aver "$env:LOCALAPPDATA\SomeApp" "$env:APPDATA\OtherApp" --min-mb 20 --depth 4 --top-files 15
   ```

3. **分析与安全建议**：
   - 结合快照中的客观信号（`mtime`、`>30d`/`>90d` 陈旧占比、Top 扩展名、行尾 `top:` 主导文件、WSL 注册表路径、稀疏文件真实占用、Top-N 大文件），区分可重建缓存/安装包/日志与不可恢复的会话、存档、源码和系统文件。
   - 先列出候选清理项及精确大小，**必须经用户确认后再执行删除**。
   - **Windows 长路径删除提示**：如果 PowerShell 5.1 的 `Remove-Item` 因路径超过 260 字符报 `DirectoryNotFoundException`，改用 `cmd /c rd /s /q "\\?\<完整路径>"`。
