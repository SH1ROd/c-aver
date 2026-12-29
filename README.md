# c-aver — 给电脑硬盘拍一张「1.5 秒体检单」，交给 AI 帮你安全清理

![c-aver 产品原理图](./assets/hero.jpg)

> **C 盘又红了，满屏英文文件夹不敢乱删？**
> 不用装流氓清理软件，也不用懂电脑——用 `c-aver` 花 **1.5 秒** 拍一张清晰的“硬盘体检单”，直接发给 **豆包 / DeepSeek / ChatGPT / Claude / Gemini**，让 AI 像懂电脑的朋友一样，清清楚楚告诉你**哪些能放心删、哪些千万别碰**。

---

## 它是干什么的？（说人话版）

去医院看病前，医生一般会让你先**拍个片子**；给电脑清空间也是一样：

- ❌ **传统清理软件**：动不动弹广告、塞全家桶，还经常误删重要文件，对微信/各种新软件的缓存也经常清不干净。
- ❌ **直接问 AI**：AI 看不见你电脑里到底装了啥，只能给一堆“打开设置→清理临时文件”的万金油废话。
- ✅ **用 `c-aver` 配合 AI**：
  1. **只看不删，绝对安全**：`c-aver` 只负责扫描统计，**一行删除代码都没有**，绝不会误删你的照片、文档或系统文件。
  2. **快到离谱**：不到 1 MB 的绿色小工具，双击/运行 **1.5 秒**就能扫完整个 200GB C 盘（近百万个文件）。
  3. **自动保护隐私**：开启脱敏后会自动把你的电脑用户名隐藏成 `<USER>`，只统计文件夹名字、大小和多久没动过，**绝不读取你的文件内容**，放心发给任何 AI。
  4. **C 盘、D 盘都能用**：不只是 C 盘，D 盘、E 盘、移动硬盘都能一秒拍出体检单。

---

## 三步上手（零基础也能用）

### 第 1 步：下载小工具
点这里下载最新版单文件程序（不到 1 MB，不用安装，不留垃圾）：
👉 **[下载 c-aver.exe（GitHub Releases）](https://github.com/SH1ROd/c-aver/releases/latest)**

### 第 2 步：1.5 秒拍“体检单”
在存放 `c-aver.exe` 的文件夹空白处右键 → **在终端中打开**，粘贴下面这行命令并回车：

```powershell
# 扫 C 盘，自动隐藏用户名，并直接把结果复制到剪贴板
.\c-aver.exe C:\ --collapse-os --redact --clip
```

*(想扫 D 盘就把 `C:\` 换成 `D:\`：`.\c-aver.exe D:\ --redact --clip`)*

看到提示 `copied snapshot to clipboard` 就说明拍好了！

### 第 3 步：粘贴给任意 AI
打开你平时常用的 AI（DeepSeek、豆包、ChatGPT、Claude、Gemini 等），按下 **`Ctrl + V`** 粘贴，再附上一句话：

> **“这是我电脑的磁盘体检单，请帮我按风险分级列出哪些可以安全清理、各能省出多少空间，千万别让我误删重要文件和存档。”**

接下来，你就可以像聊天一样问 AI：“这个文件夹是干嘛的？”“删了影响我用微信/打游戏吗？”，确认没问题再删，清得明明白白！

---

## 为什么不直接做成“一键清理软件”？

因为 **AI 模型每个月都在变得更聪明**。
传统工具把清理规则写死在代码里，软件一更新就过时；而 `c-aver` 把最脏最累的“高速扫描 + 整理成省字数的清单”做到极致，把“判断什么能删”交给不断进化的 AI——这样无论未来冒出什么新软件，它永远不会过时。

---

<details>
<summary><b>👨‍💻 开发者 / AI Agent 进阶用法（点此展开）</b></summary>

### 1. 接入 AI 编程 Agent（Codex / Claude Code / Antigravity）
仓库内置了 [SKILL.md](./SKILL.md)。把 `c-aver.exe` 放进系统 `PATH`，再将 `SKILL.md` 放到 Agent 的 skills 目录中，Agent 在排查磁盘问题时就会自动调用 `c-aver`，彻底告别慢吞吞的 PowerShell `Get-ChildItem -Recurse`。

### 2. 常用进阶命令
```powershell
# 同时并发钻取多个大目录（共享同一份卷基线头）
.\c-aver.exe "$env:LOCALAPPDATA" "$env:APPDATA" --min-mb 100 --budget 12000

# 输出紧凑 JSON，供 Agent / MCP / 桌面端程序直接消费
.\c-aver.exe C:\ --format json-compact --min-mb 200 --depth 6
```

### 3. 完整参数说明
| 参数 | 默认值 | 说明 |
|---|---|---|
| `[PATHS]...` | `C:\` | 要扫描的一个或多个盘符 / 目录路径 |
| `-f, --format <FORMAT>` | `md` | 输出格式：`md`、`json`、`json-compact` |
| `--min-mb <N>` | `100` | 目录树中保留的最小目录体积（MiB） |
| `--depth <N>` | `6` | 扫描时保留的最大目录树深度 |
| `--budget <CHARS>` | `12000` | Markdown 输出字符预算（`0` 不限制；Best-First 按体积优先展开） |
| `--collapse-os` | `false` | 折叠 `Windows` / `Program Files*` 内部细节，把预算留给用户目录 |
| `--top-files <N>` | `25` | 全局最大单文件条数 |
| `--top-children <N>` | `15` | 每个父目录下最多展示的子目录数 |
| `--redact` | `false` | 隐私脱敏：将用户名替换为 `C:\Users\<USER>` |
| `--clip` | `false` | 直接复制到 Windows 剪贴板 |
| `-o, --output <FILE>` | 标准输出 | 写入指定文件 |
| `-j, --threads <N>` | 全部核心 | 指定并发工作线程数 |

### 4. 从源码编译
```powershell
git clone https://github.com/SH1ROd/c-aver.git
cd c-aver
cargo build --release
# 产物位于 .\target\release\c-aver.exe（约 960 KB）
```

### 5. 技术亮点
- 原生 Win32 `FindFirstFileExW`（`FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH` + `\\?\` 长路径）配合 `rayon` 无锁并发遍历
- 自动跳过 Reparse Point / Junction 与 OneDrive 云占位文件，通过 `GetCompressedFileSizeW` 获取稀疏/压缩文件（如 WSL `.vhdx`）真实占用
- 只读查询注册表获取已注册的 WSL 发行版路径（<1 ms，不唤醒虚拟机）
- 每个目录附带新鲜度（`>30d` / `>90d`）、Top 3 扩展名与主导文件内联提示（`top:`）

</details>

---

## 开源协议

本项目基于 [MIT](./LICENSE) 协议开源，欢迎 Star、提 Issue 或分享给被红条 C 盘折磨的朋友！
