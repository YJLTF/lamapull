import { invoke } from "@tauri-apps/api/core";
import type { DownloadTask, ModelDetail, ModelSummary } from "./types";

/** 官方模型列表（首页热门） */
export const popularModels = () =>
  invoke<ModelSummary[]>("popular_models");

/** 关键词搜索 */
export const searchModels = (query: string) =>
  invoke<ModelSummary[]>("search_models", { query });

/** 模型详情（含 tag 列表） */
export const modelDetail = (namespace: string, name: string) =>
  invoke<ModelDetail>("model_detail", { namespace, name });

/** 启动下载任务，mode: "ollama"（兼容布局）| "gguf"（裸 GGUF） */
export const startDownload = (
  namespace: string,
  name: string,
  tag: string,
  mode: "ollama" | "gguf" = "ollama",
) =>
  invoke<DownloadTask>("start_download", { namespace, name, tag, mode });

export const pauseDownload = (id: string) =>
  invoke<void>("pause_download", { id });

export const resumeDownload = (id: string) =>
  invoke<void>("resume_download", { id });

export const removeDownload = (id: string) =>
  invoke<void>("remove_download", { id });

export const listDownloads = () => invoke<DownloadTask[]>("list_downloads");
