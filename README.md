# c-aver

**C 盘又红了，但不敢乱删？1.5 秒拍张“硬盘体检单”，直接发给 AI 帮你挑出哪些能安全清理。**

![c-aver 原理图](./assets/hero.jpg)

---

## 为什么放心用？

![四大核心特点](./assets/features.jpg)

- **只看不删**：没有任何删除代码，绝不误删照片、文档或系统文件
- **1.5 秒极速**：不到 1 MB 的绿色小工具，不用安装、零广告
- **自动护隐私**：自动隐藏你的用户名，绝不读取文件内容
- **全盘通用**：C 盘、D 盘都能扫，支持豆包 / DeepSeek / ChatGPT / Claude / Gemini

---

## 三步就能用

![三步上手图解](./assets/steps.jpg)

1. **下载**：👉 **[点此下载 c-aver.exe](https://github.com/SH1ROd/c-aver/releases/latest)**（单文件，不到 1 MB）
2. **拍照**：在程序所在文件夹打开终端，复制运行下面这行（1.5 秒自动复制到剪贴板）：
   ```powershell
   .\c-aver.exe C:\ --collapse-os --redact --clip
   ```
   *(扫 D 盘把 `C:\` 换成 `D:\` 即可)*
3. **问 AI**：打开任意 AI，按 **`Ctrl + V`** 粘贴并说：**“帮我看看哪些可以安全清理，千万别误删重要文件”**。

---

<details>
<summary><b>👨‍💻 开发者 / AI Agent 进阶用法（点此展开）</b></summary>

### 接入 AI 编程 Agent（Codex / Claude Code / Antigravity）
将 `c-aver.exe` 加入 `PATH`，并把本仓库的 [SKILL.md](./SKILL.md) 放进 Agent 的 skills 目录，Agent 排查磁盘时会自动调用它，替代慢速 PowerShell 扫描。

### 进阶命令
```powershell
# 多目录一次并发钻取
.\c-aver.exe "$env:LOCALAPPDATA" "$env:APPDATA" --min-mb 100 --budget 12000

# 输出紧凑 JSON，供 Agent / MCP / 桌面端消费
.\c-aver.exe C:\ --format json-compact --min-mb 200 --depth 6
```

### 参数一览
| 参数 | 默认值 | 说明 |
|---|---|---|
| `[PATHS]...` | `C:\` | 要扫描的一个或多个盘符 / 目录 |
| `-f, --format <FORMAT>` | `md` | 输出格式：`md`、`json`、`json-compact` |
| `--min-mb <N>` | `100` | 最小展开目录体积（MiB） |
| `--depth <N>` | `6` | 最大目录树深度 |
| `--budget <CHARS>` | `12000` | Markdown 字符预算（`0` 不限制；按体积优先展开） |
| `--collapse-os` | `false` | 折叠 `Windows` / `Program Files*`，把预算留给用户目录 |
| `--top-files <N>` | `25` | 全局最大单文件条数 |
| `--top-children <N>` | `15` | 每个父目录最多展示子目录数 |
| `--redact` | `false` | 将用户名脱敏为 `C:\Users\<USER>` |
| `--clip` | `false` | 直接复制到 Windows 剪贴板 |
| `-o, --output <FILE>` | 标准输出 | 写入指定文件 |
| `-j, --threads <N>` | 全部核心 | 指定并发线程数 |

### 源码编译
```powershell
git clone https://github.com/SH1ROd/c-aver.git
cd c-aver
cargo build --release
```

</details>

---

[MIT License](./LICENSE)
