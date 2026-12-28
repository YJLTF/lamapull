# LamaPull

无需安装 Ollama，直接检索并下载 Ollama 模型的轻量桌面工具。

![技术栈](https://img.shields.io/badge/Tauri%202-React%2019-24C8DB) ![体积](https://img.shields.io/badge/安装包-约8MB-green)

## 功能

- 🔍 **检索**：搜索 ollama.com 全站模型；能力标签筛选（思考 / 工具 / 视觉 / 向量）与按拉取量、更新时间排序
- 🏷️ **详情**：查看模型的全部 tag / 量化版本 / 上下文窗口与体积
- ⬇️ **下载**：多连接分块并行（6 段）、断点续传、分段合成与 sha256 校验分阶段展示进度、网络中断自动重试、磁盘空间预检、全局限速（不限 / 1 / 5 / 20 MB/s）
- 📦 **双模式落盘**：
  - **Ollama 兼容布局**（`blobs/` + `manifests/`）——拷入 `~/.ollama/models` 即可被 Ollama 识别
  - **裸 GGUF 导出**——直接给 LM Studio / llama.cpp 使用
- 🗂️ **我的模型**：已下载列表、磁盘占用统计、删除清理（共享层自动保留）、一键导入本机 Ollama
- 💾 **任务持久化**：重启应用自动恢复未完成任务，从断点继续
- 🖥️ **界面**：暗色极简主题；侧栏图标 / 图标+文字双模式（记忆选择）；首页流式懒加载
- 🔗 **系统托盘**：关闭最小化到托盘、后台继续下载、托盘菜单与进度提示、开机自启（可选）
- 🔔 **通知**：下载完成 / 失败 / 全部完成的系统通知（可关闭）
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
- [x] v0.1.0 体验打磨（侧栏双模式与切换动画、首页流式懒加载、卡片直达下载）

### v0.2.0 · 从「能下载」到「常驻好用的工具」

- [x] 首页标签分类筛选（能力徽章点击筛选，与搜索组合；按拉取量 / 更新时间排序）
- [x] 系统托盘常驻（关闭最小化到托盘、后台继续下载、托盘菜单显示任务进度）
- [x] 通知增强（后台完成/失败通知、全部完成汇总、设置开关）
- [x] 本地模型管理页（已下载列表、磁盘占用统计、删除清理、一键导入本机 Ollama）
- [x] 下载前磁盘空间预检
- [x] 全局下载限速（不限 / 1 / 5 / 20 MB/s 档位）
- [x] 开机自启（可选，默认关闭）

### v0.2.2 · 下载收尾体验优化

- [x] 下载完成后细分「合成中 / 校验中」两个阶段，并实时展示阶段进度，不再停在 100% 的下载中状态
- [x] 修复任务完成后托盘进度提示不刷新的问题（终态一定更新）
- [x] 修复重启后历史已完成 / 失败任务被错误显示为「排队中」的问题
- [x] 修复下载页与「我的模型」页「打开目录」无效的问题

### v0.3 候选

- [ ] HuggingFace GGUF 源（搜索 + 直接下载单文件）
- [ ] registry 镜像源加速
- [ ] 浅色主题
- [ ] 键盘快捷键（Ctrl+K 聚焦搜索等）

## 说明

- 仅云端运行的模型（tag 形如 `:cloud`）没有本地权重，无法下载，应用会明确提示
- 本工具与 Ollama 官方无关联；模型下载自官方 registry（registry.ollama.ai）
