# LamaPull

无需安装 Ollama，直接检索并下载 Ollama 模型的轻量桌面工具。

![技术栈](https://img.shields.io/badge/Tauri%202-React%2019-24C8DB) ![体积](https://img.shields.io/badge/安装包-约%208MB-green)

## 功能

- 🔍 **检索**：搜索 ollama.com 全站模型（关键词、能力标签、拉取量、参数量变体）
- 🏷️ **详情**：查看模型的全部 tag / 量化版本 / 上下文窗口与体积
- ⬇️ **下载**：多连接分块并行（6 段）、断点续传、sha256 边下边校验、网络中断自动重试
- 📦 **双模式落盘**：
  - **Ollama 兼容布局**（`blobs/` + `manifests/`）——拷入 `~/.ollama/models` 即可被 Ollama 识别
  - **裸 GGUF 导出**——直接给 LM Studio / llama.cpp 使用
- 💾 **任务持久化**：重启应用自动恢复未完成任务，从断点继续
- 🖥️ **界面**：暗色极简主题；侧栏支持图标 / 图标+文字双模式（记忆选择）；首页热门模型流式懒加载（分批渲染 + 滚动追加）
- ⚙️ **设置**：数据目录、并发数（1~5）、网络代理

## 技术栈

- **桌面框架**：Tauri 2（系统 WebView2，安装包约 8MB）
- **前端**：React 19 + TypeScript + Tailwind CSS 4 + shadcn/ui（暗色主题）
- **后端**：Rust（reqwest 分块下载引擎、scraper 页面解析、sha2 校验）

## 数据存放

默认数据目录为 `%USERPROFILE%\.lamapull`（可在设置中修改），应用数据（任务记录、设置）均在此目录，卸载不丢失：

```
.lamapull/
├─ models/
│  ├─ blobs/      # sha256 命名的模型层（Ollama 兼容）
│  └─ manifests/  # registry.ollama.ai 清单
├─ gguf/          # 裸 GGUF 导出
├─ tasks.json     # 任务记录（跨会话恢复）
└─ settings.json  # 应用设置
```

## 开发

```bash
pnpm install
pnpm tauri dev    # 开发模式（首次 Rust 编译较慢，建议配置 rsproxy 镜像）
pnpm tauri build  # 构建 NSIS 安装包
```

Rust 依赖下载慢可在 `~/.cargo/config.toml` 配置镜像：

```toml
[source.crates-io]
replace-with = 'rsproxy-sparse'
[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"
```

## 路线图

- [x] M1 项目骨架（暗色布局、路由、页面框架）
- [x] M2 检索接入（ollama.com 搜索/详情解析）
- [x] M3 下载引擎（分块并行、断点续传、校验、双模式落盘）
- [x] M4 打磨发布（任务持久化、设置系统、系统通知、安装包）
- [ ] 后续想法：HuggingFace GGUF 源、下载限速、镜像源加速

## 说明

- 仅云端运行的模型（tag 形如 `:cloud`）没有本地权重，无法下载，应用会明确提示
- 本工具与 Ollama 官方无关联；模型下载自官方 registry（registry.ollama.ai）
