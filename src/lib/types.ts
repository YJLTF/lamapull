/** 模型能力标签（对应 ollama.com 上的徽章） */
export type ModelCapability = string;

/** 搜索结果 / 热门列表中的模型摘要（Rust scraper.rs 同构） */
export interface ModelSummary {
  /** 命名空间：官方模型为 library，社区模型为作者名 */
  namespace: string;
  /** 模型名，如 qwen3 */
  name: string;
  description: string;
  /** 拉取量展示串，如 "8.9M" */
  pulls: string | null;
  /** 可用 tag 数量 */
  tags: number | null;
  capabilities: ModelCapability[];
  /** 参数量变体，如 ["0.6b","4b","27b"] */
  variants: string[];
  /** 更新时间相对串，如 "1w" */
  updatedAgo: string | null;
}

/** 模型的单个 tag（版本） */
export interface ModelTag {
  /** 完整 tag 名，如 qwen3:latest */
  tag: string;
  /** 体积展示串，如 "5.2GB" */
  size: string;
  /** 上下文窗口，如 "40K" */
  context: string | null;
  /** 输入类型，如 "Text" */
  input: string | null;
  updatedAgo: string | null;
}

/** 模型详情 */
export interface ModelDetail {
  namespace: string;
  name: string;
  description: string;
  capabilities: ModelCapability[];
  variants: string[];
  tags: ModelTag[];
}

/** 下载任务状态（Rust downloader.rs TaskState 同构） */
export type TaskStatus =
  | "queued"
  | "downloading"
  | "paused"
  | "completed"
  | "failed";

export interface DownloadTask {
  id: string;
  namespace: string;
  name: string;
  tag: string;
  status: TaskStatus;
  downloaded: number;
  total: number;
  /** 字节/秒 */
  speed: number;
  /** "ollama" | "gguf" */
  mode: string;
  error: string | null;
  createdAt: number;
}

/** 应用设置（Rust settings.rs 同构） */
export interface Settings {
  /** 自定义数据目录，空为默认 */
  downloadDir: string | null;
  /** 同时下载任务数（1~5） */
  concurrency: number;
  /** HTTP 代理，空为直连 */
  proxy: string | null;
}
