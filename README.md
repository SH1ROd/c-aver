# c-aver

**面向大模型上下文输入的极速、客观 Windows 磁盘元数据采集器。**

`c-aver` **不写死脆弱的清理规则**，也**绝不删除你的任何文件**。它通过 Windows 原生 Win32 底层并发 API（`FindFirstFileExW` + `FIND_FIRST_EX_LARGE_FETCH` + 多核 work-stealing），在 **1–2 秒**内扫完整个盘，生成一份**按 Token 预算裁剪、纯客观、高信噪比**的 Markdown 或 JSON 磁盘快照，直接粘贴给任意大模型（ChatGPT / Claude / Gemini / DeepSeek）或接入 AI Agent（Codex / Claude Code / Antigravity），让模型在第一轮就能准确判断哪些能清、哪些绝对不能动。

- **单文件体积**：~960 KB 独立 `.exe`，零外部依赖
- **严格只读**：绝不修改或删除任何磁盘文件
- **不限盘符**：支持 C 盘、D 盘、移动硬盘及任意多目录并发扫描

---

## 为什么做这个工具？

1. **模型在持续变强，规则不该写死**：传统清理工具和写死的规则库很快就会过时（尤其是面对各种 AI 工具缓存、本地模型权重、WSL `.vhdx`、IDE 索引、包管理器缓存等）。把客观事实交给模型判断，比替模型写死提示词更准、更抗过时。
2. **告别慢吞吞的来回扫描**：以前让 AI 帮清 C 盘，AI 要来回跑十几条很慢的 PowerShell `Get-ChildItem -Recurse`，既耗时又吃上下文。`c-aver` 1.5 秒扫完 90 万个文件，一步到位。
3. **按 Token 预算自适应展开（`--budget`）**：使用 Best-First 优先队列按目录体积从大到小动态展开，确保输出永远不会撑爆大模型上下文或被截断；支持 `--collapse-os` 折叠 `Windows` / `Program Files` 细节，把预算全留给用户数据。
4. **精准处理 Windows 文件系统细节**：
   - 跳过软链接 / Junction（不重复统计）
   - 跳过 OneDrive 云端占位文件（不误报占用、不触发自动下载）
   - 对稀疏 / 压缩文件（如 WSL `.vhdx`）通过 `GetCompressedFileSizeW` 获取真实磁盘占用
   - 直接只读查询注册表获取已注册的 WSL 发行版路径（<1 ms，绝不唤醒虚拟机）

---

## 安装方式

### 方式一：直接下载单文件 `.exe`（推荐）
前往 [GitHub Releases](https://github.com/SH1ROd/c-aver/releases/latest) 下载 `c-aver-*-x86_64-pc-windows-msvc.exe`，零安装、零依赖，下载即可运行。

### 方式二：从源码编译
```powershell
git clone https://github.com/SH1ROd/c-aver.git
cd c-aver
cargo build --release
# 产物位于 .\target\release\c-aver.exe（约 960 KB）
```

---

## 快速上手

```powershell
# 扫描 C 盘：折叠系统目录、脱敏用户名、限制在 12,000 字符内，并一键复制到剪贴板
# 运行完直接 Ctrl+V 粘贴给 ChatGPT / Claude / Gemini / DeepSeek 即可
.\c-aver.exe C:\ --collapse-os --redact --clip

# 扫描 D 盘（或任意盘符）
.\c-aver.exe D:\ --budget 12000 --redact --clip

# 一次并发钻取多个大目录（共享同一份卷基线头）
.\c-aver.exe "$env:LOCALAPPDATA" "$env:APPDATA" --min-mb 100 --budget 12000

# 输出紧凑 JSON，供 AI Agent / MCP / 桌面前端程序消费
.\c-aver.exe C:\ --format json-compact --min-mb 200 --depth 6
```

---

## 输出示例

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

每个目录节点会自动附带客观决策信号：
- **真实磁盘占用与文件数**
- **新鲜度**：最近修改日期（`mtime`）及陈旧数据占比（`>30d %`、`>90d %`）
- **扩展名画像**：按体积排名前 3 的文件后缀（方便模型一眼推断未知目录内容）
- **主导文件内联提示**：当某个单文件占该目录 ≥30% 体积时，行尾直接标出 `top: 文件名 大小`，省去二次钻取

---

## 命令行参数

| 参数 | 默认值 | 说明 |
|---|---|---|
| `[PATHS]...` | `C:\` | 要扫描的一个或多个盘符 / 目录路径 |
| `-f, --format <FORMAT>` | `md` | 输出格式：`md`、`json`、`json-compact` |
| `--min-mb <N>` | `100` | 目录树中保留的最小目录体积（MiB） |
| `--depth <N>` | `6` | 扫描时保留的最大目录树深度 |
| `--budget <CHARS>` | `12000` | Markdown 输出的目标字符预算（`0` 表示不限制；按体积优先展开） |
| `--collapse-os` | `false` | 将 `Windows`、`Program Files*` 折叠为单行汇总，把预算留给用户目录 |
| `--top-files <N>` | `25` | 全局最大单文件列表条数 |
| `--top-children <N>` | `15` | 每个父目录下最多展示的子目录数 |
| `--redact` | `false` | 隐私脱敏：将当前用户名替换为 `C:\Users\<USER>` |
| `--clip` | `false` | 将结果直接复制到 Windows 剪贴板 |
| `-o, --output <FILE>` | 标准输出 | 将结果写入指定文件 |
| `-j, --threads <N>` | 全部逻辑核心 | 手动指定并发工作线程数 |

---

## 接入 AI Agent（Codex / Claude Code / Antigravity）

仓库根目录内置了 [SKILL.md](./SKILL.md)。将 `c-aver.exe` 加入 `PATH` 并把 `SKILL.md` 放到你的 Agent skills 目录中，Agent 在排查 Windows 磁盘占用时就会自动优先调用 `c-aver`，不再跑慢速 PowerShell 递归扫描。

---

## 开源协议

本项目基于 [MIT](./LICENSE) 协议开源。
