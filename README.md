<p align="center">
  <img src="icons/locmd-banner.png" alt="loCMD" width="720">
</p>

<p align="center">
  <b>在自己电脑上跑大模型、画图、生成视频和 Agent 的本地工作台</b><br>
  Rust + Tauri 2 · Windows x64 / Linux x86_64 · 引擎只来自官方 GitHub Release 并逐个校验 SHA-256
</p>

<p align="center">
  <a href="https://github.com/sincalaway/locm/releases">下载</a> ·
  <a href="CHANGELOG.md">更新记录</a> ·
  <a href="docs/DEPLOYMENT.md">部署手册</a> ·
  <a href="docs/ARCHITECTURE.md">架构说明</a>
</p>

---

loCMD（原名 LocM）是一个独立的开源桌面应用。它把 [llama.cpp](https://github.com/ggml-org/llama.cpp)（对话）和 [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp)（画图与视频）两套官方引擎装进一个界面里：一键安装引擎、下载模型、启动本地 API、聊天、出图、出视频、让 Agent 在工作区里干活，全部在本机完成。

功能范围参考了 LocModel 3.8.5 的公开行为，代码全部独立实现，不包含 LocModel 的源码、品牌资源、激活或付费功能。

## 功能

**引擎**
- 对话引擎 llama.cpp 与媒体引擎 stable-diffusion.cpp 分开安装、更新，旧版本保留不覆盖。
- 硬件版本可选 **CPU / Vulkan（AMD·Intel·NVIDIA 通用）/ CUDA（NVIDIA）**，按检测到的显卡给出建议；CUDA 版会一并安装官方 cudart 运行库。
- 只从官方 GitHub Release 下载，按 GitHub 提供的 SHA-256 校验，安全解包（拒绝路径穿越、链接和特殊文件）。
- 也可复用自己已有的 `llama-server`。

**模型**
- 导入本地 GGUF；搜索 Hugging Face 并下载 GGUF 或画图/视频权重，校验大小与 SHA-256。
- 下载源可选官方 huggingface.co、**hf-mirror.com 镜像**或自定义 HTTPS 镜像。
- 只读扫描 ComfyUI 模型文件夹，直接复用已有权重。

**运行与对话**
- 一键启动/停止本地 OpenAI 兼容 API（默认 `127.0.0.1:8666`），可选只绑定私有 IPv4 的局域网访问。
- **显卡层数**（自动 / 仅 CPU / 全部 / 自定义）、上下文长度、Flash Attention、Q8 KV 缓存、崩溃自动重启、**额外启动参数**（只允许当前 `llama-server --help` 列出的选项）。
- 启动失败时附上 llama-server 最近日志，并提示显存不足、架构不支持、驱动问题等常见原因；大模型加载最长等待 10 分钟。
- 流式多轮聊天，支持文本附件、编辑重答、调整回答。

**画图与视频**
- 文生图（sd-cli）与 Wan 文生视频（`-M vid_gen`），作品保存到自选目录，PNG 应用内预览。

**Agent**
- 使用本地模型在指定工作区内读、搜、写文件和执行命令；覆盖、删除、命令执行都需要系统原生确认。

**定时任务与推送**
- 一次 / 每小时 / 每天 / 每周 / 自定义间隔的提示词任务；结果可推送到 Telegram、Server 酱、PushPlus、钉钉、飞书、Bark 或 Webhook。

**其他**
- 硬件检测与 CPU/内存监测、浅色/深色外观、中英文界面（英文为部分覆盖）、应用更新检查。

## 与 LocModel 3.8.5 的功能对照

依据用户提供的 `LocModel.exe`（版本信息 3.8.5）中可见的模块与界面文字逐项核对。“已具备”表示 loCMD 有对应的独立实现，不代表行为与 LocModel 完全一致。

| 功能 | LocModel 3.8.5 | loCMD v0.3.0 |
| --- | --- | --- |
| 本地对话（llama.cpp）与聊天管理 | 有 | 已具备 |
| 引擎安装与更新 | 有 | 已具备（官方 Release + SHA-256） |
| CPU / Vulkan / CUDA 引擎与显存提示 | 有 | 已具备（v0.3.0 新增） |
| 上下文长度、量化 KV 缓存、启动参数 | 有 | 已具备 |
| Hugging Face 镜像 / HF_ENDPOINT | 有 | 已具备（v0.3.0 新增） |
| 文生图 | 有 | 已具备 |
| Wan 文生视频 | 有 | 已具备 |
| ComfyUI 模型复用 | 有 | 部分：只读扫描并复用权重，不调用 ComfyUI 工作流 |
| Agent（读写文件、列目录、执行命令） | 有 | 已具备 |
| Agent 网页搜索 / 抓取 | 有 | 部分：可选的公开网页搜索与读取 |
| Agent 电脑操作 | 有 | 未实现 |
| 定时任务 | 有 | 已具备，另有多渠道推送 |
| 硬件监测 | 有 | 已具备 |
| 外观主题、多语言 | 有 | 已具备（英文为部分覆盖） |
| 应用更新检查 | 有 | 已具备（只检查，不自动安装） |
| 本地 API 与局域网访问 | 有 | 已具备（仅私有 IPv4） |
| 知识库 | 有 | 未实现 |
| 预设 | 有 | 未实现 |
| 技能（SKILL.md） | 有 | 未实现 |
| MCP | 有 | 未实现 |
| 远程访问 | 有 | 未实现（只有局域网） |
| 对口型 / 图生视频 | 有 | 未实现 |
| 模型格式转换与量化 | 有 | 未实现 |
| Markdown / 公式渲染、代码高亮 | 有 | 未实现（聊天按纯文本显示） |
| 简繁转换 | 有 | 未实现 |
| 激活、会员 | 有 | 不做 |

## 下载安装

在 [Releases](https://github.com/sincalaway/locm/releases) 下载：

| 平台 | 文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | `loCMD_<版本>_x64-setup.exe` | NSIS 安装器；缺少 WebView2 时会联网安装 |
| Linux x86_64 | `loCMD_<版本>_amd64.deb` / `.AppImage` | 需要 WebKitGTK 4.1 |

安装包不含推理引擎和模型权重。首次打开后，在“概览”页按三步走：检测硬件 → 安装引擎（选择 CPU / Vulkan / CUDA）→ 准备模型。

> 安装包未做代码签名，Windows 可能弹出 SmartScreen 提示。

## 数据位置

| 内容 | Windows | Linux |
| --- | --- | --- |
| 设置、对话、模型（默认） | `%APPDATA%\com.locmd.app` | `~/.local/share/com.locmd.app` |
| 引擎 | `%LOCALAPPDATA%\loCMD\engines` | `~/.local/share/locmd/engines` |
| llama-server 日志 | `%TEMP%\loCMD\llama-server.log` | `/tmp/loCMD/llama-server.log` |

模型目录和作品目录可在“设置”里改。v0.3.0 按全新应用安装，不会自动读取 LocM 旧版的数据。

## 命令行

`locmd-cli` 提供不依赖界面的引擎管理：

```sh
locmd-cli engine status                       # 查看两套引擎状态（不联网）
locmd-cli engine latest chat --variant cuda   # 查询官方最新版本（不下载）
locmd-cli engine install media --variant vulkan
locmd-cli engine install chat --allow-prerelease
locmd-cli engine update chat
locmd-cli ./engine.json                       # 按 JSON 配置直接启动 llama-server
```

`install` / `update` 必须指定 `chat` 或 `media`；`--dir PATH` 可改引擎根目录（请用只有当前用户可写的位置）。

## 从源码构建

依赖：Rust stable；Linux 还需要 `libwebkit2gtk-4.1-dev libgtk-3-dev libssl-dev`。

```sh
cargo run --features desktop --bin locmd          # 开发运行桌面版
cargo test --locked --features desktop            # 全部测试
node --test ui/*.test.js                          # 前端测试
npx @tauri-apps/cli@2 build --features desktop -- --no-default-features  # 打包（Windows: nsis；Linux: --bundles deb,appimage）
```

推送 `v*` 标签时，GitHub Actions（`.github/workflows/release.yml`）会在 Windows 和 Linux 上分别测试、打包，并把安装包上传到同名 Release。Linux 上交叉构建 Windows 安装器的方法见 `scripts/build-windows-nsis.sh` 与 `scripts/build-windows-gnu.sh`。

## 安全说明

- 引擎只从官方仓库的 Release 下载，地址、大小、SHA-256 任一不符即停止，不解包。
- 模型下载跳转只允许 Hugging Face 官方主机和你选定的镜像。
- API 默认只监听 `127.0.0.1`；开启局域网后也只绑定一个私有 IPv4 地址，且接口没有认证，请只在可信网络开启。
- Agent 的命令以当前用户权限运行，可能访问工作区外的文件或网络；工作区不是系统级沙箱。
- 推送凭据只保存在本次运行的内存中。

## 已知限制

- Vulkan / CUDA 引擎尚未在真实 Windows 电脑和显卡上实测；CUDA 版需要较新的 NVIDIA 驱动，下载约 0.6–1 GB。
- 未用真实模型权重做端到端的画图、视频生成验证。
- 定时任务只在应用打开且模型运行时执行，错过的周期不补跑；推送渠道未做真实送达验证。
- 上表“未实现”的 LocModel 功能尚未提供。

## 许可证

[MIT](LICENSE)
