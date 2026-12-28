import { invoke } from "@tauri-apps/api/core";
import type {
  DownloadTask,
  ImportResult,
  LocalModel,
  ModelDetail,
  ModelSummary,
  Settings,
} from "./types";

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

export const getSettings = () => invoke<Settings>("get_settings");

// ── 本地模型管理 ──────────────────────────────────────────────

export const listLocalModels = () => invoke<LocalModel[]>("list_local_models");

/** 删除本地模型（ollama 布局含无引用 blobs 清理） */
export const deleteLocalModel = (
  namespace: string,
  name: string,
  tag: string,
  mode: string,
) =>
  invoke<void>("delete_local_model", {
    namespace,
    name,
    tag,
    mode,
  });

/** 导入到本机 Ollama；不传参数则导入全部 ollama 布局模型 */
export const importToOllama = (model?: {
  namespace: string;
  name: string;
  tag: string;
}) =>
  invoke<ImportResult>("import_to_ollama", {
    namespace: model?.namespace ?? null,
    name: model?.name ?? null,
    tag: model?.tag ?? null,
  });

/** 用系统文件管理器打开数据目录 */
export const openDataDir = () => invoke<void>("open_data_dir");

/** 显示并聚焦主窗口 */
export const showMainWindow = () => invoke<void>("show_main_window");
