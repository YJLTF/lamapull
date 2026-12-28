//! 下载引擎：任务队列、断点续传、sha256 校验、双模式落盘。
//!
//! - `ollama` 模式：按 `~/.lamapull/models` 下的 Ollama 兼容布局落盘
//!   （`blobs/sha256-*` + `manifests/registry.ollama.ai/{ns}/{name}/{tag}`），
//!   以后安装 Ollama 时把 models 目录内容拷入 `~/.ollama/models` 即可识别。
//! - `gguf` 模式：仅下载 GGUF 权重层，导出为 `{name}_{tag}.gguf`（Windows 文件名
//!   不允许冒号，tag 用下划线连接），可直接给 LM Studio / llama.cpp 使用。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tauri::Emitter;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Mutex as AsyncMutex, Notify, Semaphore};

use crate::registry;

/// 任务控制标志
const CTRL_RUN: u8 = 0;
const CTRL_PAUSE: u8 = 1;
const CTRL_CANCEL: u8 = 2;

pub const MODE_OLLAMA: &str = "ollama";
pub const MODE_GGUF: &str = "gguf";

/// 进度事件的发射间隔
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// 前端可见的任务状态
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskState {
    pub id: String,
    pub namespace: String,
    pub name: String,
    pub tag: String,
    /// queued | downloading | merging | verifying | paused | completed | failed
    pub status: String,
    pub downloaded: u64,
    pub total: u64,
    /// 字节/秒（指数平滑后的瞬时值）
    pub speed: u64,
    /// 合成/校验阶段的阶段进度（字节），非该阶段为 0
    #[serde(default)]
    pub stage_done: u64,
    #[serde(default)]
    pub stage_total: u64,
    pub mode: String,
    pub error: Option<String>,
    pub created_at: u64,
}

/// 任务失败重启所需的上下文（manifest 在任务线程退出后仍可用于恢复）
#[derive(Clone)]
struct JobSpec {
    manifest: registry::Manifest,
    raw_manifest: String,
    model_layer: registry::Layer,
}

struct TaskInner {
    state: Mutex<TaskState>,
    ctrl: AtomicU8,
    /// 暂停后等待恢复的唤醒器
    notify: Notify,
    /// 串行化同一任务的临时文件操作
    io_lock: AsyncMutex<()>,
    /// 失败后 resume 需要据此重新拉起任务线程
    job: Mutex<Option<JobSpec>>,
    /// 分块模式下当前挂起（等待恢复）的段数量
    pause_holds: AtomicUsize,
}

pub struct DownloadManager {
    app: tauri::AppHandle,
    tasks: Arc<Mutex<HashMap<String, Arc<TaskInner>>>>,
    /// 并发下载许可
    permits: Arc<Semaphore>,
    base_dir: PathBuf,
}

/// 待持久化的任务记录：状态 + manifest 原文（恢复时重建下载上下文）
#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedTask {
    #[serde(flatten)]
    state: TaskState,
    manifest: String,
}

/// 任务状态变化后全量落盘（tasks.json，量小可接受高频写）
fn persist_tasks(tasks: &Mutex<HashMap<String, Arc<TaskInner>>>, base_dir: &Path) {
    let arr: Vec<PersistedTask> = tasks
        .lock()
        .unwrap()
        .values()
        .map(|inner| {
            let state = inner.state.lock().unwrap().clone();
            let manifest = inner
                .job
                .lock()
                .unwrap()
                .as_ref()
                .map(|j| j.raw_manifest.clone())
                .unwrap_or_default();
            PersistedTask { state, manifest }
        })
        .collect();
    if let Ok(json) = serde_json::to_string_pretty(&serde_json::json!({ "tasks": arr })) {
        let _ = std::fs::write(base_dir.join("tasks.json"), json);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// 全局下载限速（字节/秒），0 = 不限。由 save_settings 实时写入。
static SPEED_LIMIT_BPS: AtomicU64 = AtomicU64::new(0);
/// 限速滑动窗口（1s）：窗口起点与已消耗字节
static LIMIT_WINDOW_START: AtomicU64 = AtomicU64::new(0);
static LIMIT_WINDOW_CONSUMED: AtomicU64 = AtomicU64::new(0);

/// 设置全局限速（KB/s），save_settings 时调用
pub fn set_speed_limit_kb(kb: u32) {
    SPEED_LIMIT_BPS.store(kb as u64 * 1024, Ordering::Relaxed);
}

/// 分块写入后调用：超出当前 1s 窗口额度时返回需要等待的时长。
/// 全部任务与分块共享同一额度（多任务并发下的窗口重置允许微小误差）。
fn throttle(bytes: u64) -> Option<Duration> {
    let limit = SPEED_LIMIT_BPS.load(Ordering::Relaxed);
    if limit == 0 {
        return None;
    }
    let now = now_ms();
    let start = LIMIT_WINDOW_START.load(Ordering::Relaxed);
    if start == 0 || now.saturating_sub(start) >= 1000 {
        LIMIT_WINDOW_START.store(now, Ordering::Relaxed);
        LIMIT_WINDOW_CONSUMED.store(0, Ordering::Relaxed);
    }
    let consumed = LIMIT_WINDOW_CONSUMED.fetch_add(bytes, Ordering::Relaxed) + bytes;
    if consumed > limit {
        let waited = now.saturating_sub(start).min(1000);
        Some(Duration::from_millis(1000 - waited + 10))
    } else {
        None
    }
}

/// 托盘 tooltip 进度提示：仅在文案变化时更新（保证完成/失败等终态一定刷新）
fn update_tray_tooltip(app: &tauri::AppHandle, tasks: &Mutex<HashMap<String, Arc<TaskInner>>>) {
    static LAST_TEXT: Mutex<String> = Mutex::new(String::new());

    let (active, done, total) = {
        let map = tasks.lock().unwrap();
        let mut active = 0usize;
        let mut done = 0u64;
        let mut total = 0u64;
        for t in map.values() {
            let st = t.state.lock().unwrap();
            if matches!(
                st.status.as_str(),
                "queued" | "downloading" | "merging" | "verifying" | "paused"
            ) {
                active += 1;
                done += st.downloaded;
                total += st.total;
            }
        }
        (active, done, total)
    };
    let text = if active > 0 && total > 0 {
        format!(
            "LamaPull · {active} 个任务进行中 · {}%",
            (done * 100 / total.max(1)).min(100)
        )
    } else {
        "LamaPull".to_string()
    };
    let mut last = LAST_TEXT.lock().unwrap();
    if *last == text {
        return;
    }
    *last = text.clone();
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(text));
    }
}

/// 数据根目录：%USERPROFILE%\.lamapull
pub fn default_base_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    Path::new(&home).join(".lamapull")
}

impl DownloadManager {
    pub fn new(app: tauri::AppHandle) -> Self {
        let settings = crate::settings::load();
        let base_dir = settings
            .download_dir
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(default_base_dir);
        Self {
            app,
            tasks: Arc::new(Mutex::new(HashMap::new())),
            permits: Arc::new(Semaphore::new(settings.concurrency.max(1) as usize)),
            base_dir,
        }
    }

    /// 启动时从 tasks.json 恢复任务：进行中的任务自动继续下载，
    /// completed 仅展示，failed 保留状态等待用户手动恢复。
    pub fn restore(&self) {
        let path = self.base_dir.join("tasks.json");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return;
        };
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return;
        };
        let Some(list) = parsed["tasks"].as_array() else {
            return;
        };
        for t in list {
            let Ok(mut state) = serde_json::from_value::<TaskState>(t.clone()) else {
                continue;
            };
            let Some(raw_manifest) = t["manifest"].as_str().map(str::to_string) else {
                continue;
            };
            let Ok(manifest) = serde_json::from_str::<registry::Manifest>(&raw_manifest) else {
                continue;
            };
            let Some(model_layer) = manifest.model_layer().cloned() else {
                continue;
            };
            // 未完成任务（含暂停）恢复为排队态重新调度（.part / .seg 文件保证续传）；
            // completed / failed 保留原状态，仅展示或等待用户手动恢复
            let status = state.status.clone();
            let resumable = matches!(
                status.as_str(),
                "queued" | "downloading" | "merging" | "verifying" | "paused"
            );
            if resumable {
                state.status = "queued".into();
                state.speed = 0;
                state.stage_done = 0;
                state.stage_total = 0;
            }
            let inner = Arc::new(TaskInner {
                state: Mutex::new(state),
                ctrl: AtomicU8::new(CTRL_RUN),
                notify: Notify::new(),
                io_lock: AsyncMutex::new(()),
                pause_holds: AtomicUsize::new(0),
                job: Mutex::new(Some(JobSpec {
                    manifest: manifest.clone(),
                    raw_manifest: raw_manifest.clone(),
                    model_layer,
                })),
            });
            let id = {
                let st = inner.state.lock().unwrap();
                st.id.clone()
            };
            self.tasks.lock().unwrap().insert(id, inner.clone());
            if resumable {
                let job = inner
                    .job
                    .lock()
                    .unwrap()
                    .clone()
                    .expect("恢复的任务应含 JobSpec");
                self.spawn_task(inner, job.manifest, job.raw_manifest, job.model_layer);
            }
        }
    }

    /// 当前数据目录（设置的自定义目录或默认值）
    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub fn list(&self) -> Vec<TaskState> {
        self.tasks
            .lock()
            .unwrap()
            .values()
            .map(|t| t.state.lock().unwrap().clone())
            .collect()
    }

    /// 创建并启动下载任务。返回任务状态或业务错误（如 cloud-only）。
    pub async fn start(
        &self,
        namespace: String,
        name: String,
        tag: String,
        mode: String,
    ) -> Result<TaskState, String> {
        let (manifest, raw_manifest) = registry::fetch_manifest(&namespace, &name, &tag).await?;
        if manifest.is_cloud_only() {
            return Err("该模型仅提供云端版本（cloud），没有可下载的本地权重".into());
        }

        let model_layer = manifest
            .model_layer()
            .ok_or("manifest 中缺少 GGUF 权重层")?
            .clone();
        // gguf 模式只下载权重层
        let total = if mode == MODE_GGUF {
            model_layer.size
        } else {
            manifest.total_size()
        };

        // 磁盘空间预检：目标盘剩余空间需 ≥ 任务总量 + 200MB 余量
        const SPACE_MARGIN: u64 = 200 * 1024 * 1024;
        let need = total + SPACE_MARGIN;
        let available = fs4::available_space(&self.base_dir)
            .map_err(|e| format!("检查磁盘空间失败: {e}"))?;
        if available < need {
            return Err(format!(
                "磁盘空间不足：约需 {}，当前仅剩 {}",
                crate::settings::human_bytes(need),
                crate::settings::human_bytes(available)
            ));
        }

        // Windows 文件名不允许冒号，id 会拼进 .part 临时文件名，保持无冒号
        let id = format!("{}-{}-{}", name, tag.replace(':', "_"), now_ms());
        let state = TaskState {
            id: id.clone(),
            namespace: namespace.clone(),
            name,
            tag: tag.clone(),
            status: "queued".into(),
            downloaded: 0,
            total,
            speed: 0,
            stage_done: 0,
            stage_total: 0,
            mode,
            error: None,
            created_at: now_ms(),
        };

        let inner = Arc::new(TaskInner {
            state: Mutex::new(state.clone()),
            ctrl: AtomicU8::new(CTRL_RUN),
            notify: Notify::new(),
            io_lock: AsyncMutex::new(()),
            pause_holds: AtomicUsize::new(0),
            job: Mutex::new(Some(JobSpec {
                manifest: manifest.clone(),
                raw_manifest: raw_manifest.clone(),
                model_layer: model_layer.clone(),
            })),
        });
        self.tasks.lock().unwrap().insert(id, inner.clone());

        self.spawn_task(inner, manifest, raw_manifest, model_layer);

        Ok(state)
    }

    /// 拉起任务线程
    fn spawn_task(
        &self,
        inner: Arc<TaskInner>,
        manifest: registry::Manifest,
        raw_manifest: String,
        model_layer: registry::Layer,
    ) {
        let shared = SharedCtx {
            app: self.app.clone(),
            permits: self.permits.clone(),
            base_dir: self.base_dir.clone(),
            tasks: self.tasks.clone(),
        };
        tauri::async_runtime::spawn(run_task(shared, inner, manifest, raw_manifest, model_layer));
    }

    pub fn pause(&self, id: &str) -> Result<(), String> {
        let inner = self.get_inner(id)?;
        inner.ctrl.store(CTRL_PAUSE, Ordering::SeqCst);
        inner.notify.notify_one();
        Ok(())
    }

    pub fn resume(&self, id: &str) -> Result<(), String> {
        let inner = self.get_inner(id)?;
        let (restart, state) = {
            let mut st = inner.state.lock().unwrap();
            if st.status != "paused" && st.status != "failed" {
                return Ok(());
            }
            // failed 的任务线程已退出，需要重新拉起；paused 只是挂起，唤醒即可
            let restart = st.status == "failed";
            st.status = "queued".into();
            st.error = None;
            (restart, st.clone())
        };
        inner.ctrl.store(CTRL_RUN, Ordering::SeqCst);
        inner.notify.notify_one();
        self.emit_state(state);

        if restart {
            let job = inner.job.lock().unwrap().clone();
            let Some(JobSpec {
                manifest,
                raw_manifest,
                model_layer,
            }) = job
            else {
                return Err("任务上下文丢失，无法恢复".into());
            };
            self.spawn_task(inner, manifest, raw_manifest, model_layer);
        }
        Ok(())
    }

    /// 取消任务：停止下载、清理临时文件、从列表移除
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let inner = self.get_inner(id)?;
        inner.ctrl.store(CTRL_CANCEL, Ordering::SeqCst);
        inner.notify.notify_one();
        // 从列表移除（运行中的任务线程随后自行退出，不再 emit）
        self.tasks.lock().unwrap().remove(id);
        persist_tasks(&self.tasks, &self.base_dir);
        Ok(())
    }

    fn get_inner(&self, id: &str) -> Result<Arc<TaskInner>, String> {
        self.tasks
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| format!("任务不存在: {id}"))
    }

    fn emit_state(&self, state: TaskState) {
        let _ = self.app.emit("dl-state", &state);
        persist_tasks(&self.tasks, &self.base_dir);
        update_tray_tooltip(&self.app, &self.tasks);
    }
}

/// 任务线程共享的不可变上下文
#[derive(Clone)]
struct SharedCtx {
    app: tauri::AppHandle,
    permits: Arc<Semaphore>,
    base_dir: PathBuf,
    tasks: Arc<Mutex<HashMap<String, Arc<TaskInner>>>>,
}

impl SharedCtx {
    fn snapshot(&self, inner: &TaskInner) -> TaskState {
        inner.state.lock().unwrap().clone()
    }

    fn patch(&self, inner: &TaskInner, f: impl FnOnce(&mut TaskState)) {
        let state = {
            let mut st = inner.state.lock().unwrap();
            f(&mut st);
            st.clone()
        };
        let _ = self.app.emit("dl-state", &state);
        persist_tasks(&self.tasks, &self.base_dir);
        update_tray_tooltip(&self.app, &self.tasks);
    }
}

/// 任务主循环：排队 → 逐层下载 → 完成/失败/清理
async fn run_task(
    ctx: SharedCtx,
    inner: Arc<TaskInner>,
    manifest: registry::Manifest,
    raw_manifest: String,
    model_layer: registry::Layer,
) {
    // 排队等待并发许可
    let _permit = ctx.permits.acquire().await;
    if inner.ctrl.load(Ordering::SeqCst) == CTRL_CANCEL {
        return;
    }
    ctx.patch(&inner, |s| s.status = "downloading".into());

    let result = download_all_layers(&ctx, &inner, &manifest, &raw_manifest, &model_layer).await;

    match result {
        Ok(()) => ctx.patch(&inner, |s| {
            s.status = "completed".into();
            s.downloaded = s.total;
            s.speed = 0;
        }),
        Err(e) if e == "CANCELED" => { /* 已从列表移除，无需收尾 */ }
        Err(e) if e == "PAUSED" => ctx.patch(&inner, |s| {
            s.status = "paused".into();
            s.speed = 0;
        }),
        Err(e) => ctx.patch(&inner, |s| {
            s.status = "failed".into();
            s.speed = 0;
            s.error = Some(e.trim_start_matches("RETRY:").to_string());
        }),
    }
}

/// 暂停/取消检查点。返回 Err 表示任务应终止：
/// "PAUSED"（层边界处被暂停）或 "CANCELED"。
async fn check_control(inner: &TaskInner) -> Result<(), String> {
    match inner.ctrl.load(Ordering::SeqCst) {
        CTRL_RUN => Ok(()),
        CTRL_PAUSE => Err("PAUSED".into()),
        _ => Err("CANCELED".into()),
    }
}

/// 等待恢复：暂停期间挂起，直到 resume/cancel
async fn wait_while_paused(inner: &TaskInner) -> Result<(), String> {
    loop {
        match inner.ctrl.load(Ordering::SeqCst) {
            CTRL_RUN => return Ok(()),
            CTRL_PAUSE => inner.notify.notified().await,
            _ => return Err("CANCELED".into()),
        }
    }
}

/// 按顺序下载全部层
async fn download_all_layers(
    ctx: &SharedCtx,
    inner: &Arc<TaskInner>,
    manifest: &registry::Manifest,
    raw_manifest: &str,
    _model_layer: &registry::Layer,
) -> Result<(), String> {
    let task = ctx.snapshot(inner);
    let gguf_mode = task.mode == MODE_GGUF;
    let ns = task.namespace.clone();
    let name = task.name.clone();

    // 下载清单：(digest, size, 媒体类型)；ollama 模式含 config，gguf 模式仅权重层
    let mut items: Vec<(String, u64, String)> = vec![(
        manifest.config.digest.clone(),
        manifest.config.size,
        manifest.config.media_type.clone(),
    )];
    for l in &manifest.layers {
        items.push((l.digest.clone(), l.size, l.media_type.clone()));
    }
    if gguf_mode {
        items.retain(|(_, _, mt)| mt.ends_with("image.model"));
    }

    let blobs_dir = ctx.base_dir.join("models").join("blobs");
    let gguf_dir = ctx.base_dir.join("gguf");
    let gguf_dest = gguf_dir.join(format!("{}_{}.gguf", name, task.tag.replace(':', "_")));

    // 层间已累计进度：下载 blob 内的进度 = base + 本层 offset
    let mut base_downloaded = ctx.snapshot(inner).downloaded;

    for (digest, size, _media) in &items {
        check_control(inner).await?;

        let dest = if gguf_mode {
            gguf_dest.clone()
        } else {
            blobs_dir.join(registry::digest_to_filename(digest))
        };

        // 目标已存在且大小一致 → 跳过（与 ollama 拉取行为一致）
        if matches!(
            tokio::fs::metadata(&dest).await.map(|m| m.len() == *size),
            Ok(true)
        ) {
            base_downloaded += size;
            ctx.patch(inner, |s| s.downloaded = base_downloaded);
            continue;
        }

        // .part 临时文件带任务 id，避免同名 blob 的并发任务互相覆盖
        let file_name = dest
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "blob".into());
        let part = dest.with_file_name(format!("{file_name}.{}.part", task.id));
        let url = registry::blob_url(&ns, &name, digest);

        // 网络类失败自动重试（指数退避）；.part 已保留，重试即续传
        let mut attempt = 0u32;
        loop {
            match download_one_blob(
                ctx,
                inner,
                &url,
                &part,
                &dest,
                digest,
                *size,
                base_downloaded,
            )
            .await
            {
                Ok(()) => break,
                Err(e) if e.starts_with("RETRY:") && attempt < 3 => {
                    attempt += 1;
                    let wait = 3u64 * (1 << attempt); // 6s / 12s / 24s
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                    check_control(inner).await?;
                }
                Err(e) => return Err(e),
            }
        }
        base_downloaded += size;
        ctx.patch(inner, |s| s.downloaded = base_downloaded);
    }

    // ollama 布局写入 manifest 文件（registry 原始 JSON）
    if !gguf_mode {
        let manifest_path = ctx
            .base_dir
            .join("models")
            .join("manifests")
            .join("registry.ollama.ai")
            .join(&ns)
            .join(&name)
            .join(&task.tag);
        if let Some(parent) = manifest_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("创建目录失败: {e}"))?;
        }
        tokio::fs::write(manifest_path, raw_manifest)
            .await
            .map_err(|e| format!("写入 manifest 失败: {e}"))?;
    }

    Ok(())
}

/// 单 blob 分块并行下载：
/// - 大于 `SEG_MIN` 的 blob 切成最多 `SEGMENTS` 段并行 Range 拉取（突破单流限速）
/// - 每段独立的 `.seg{i}` 临时文件，段内断点续传
/// - 全部段完成后按序合并（边合并边计算 sha256），校验通过后落盘
/// `base` 为之前层累计的已下载字节，进度 = base + 各段 offset 之和。
async fn download_one_blob(
    ctx: &SharedCtx,
    inner: &Arc<TaskInner>,
    url: &str,
    part: &Path,
    dest: &Path,
    digest: &str,
    expected_size: u64,
    base: u64,
) -> Result<(), String> {
    let _io = inner.io_lock.lock().await;

    tokio::fs::create_dir_all(part.parent().ok_or("路径缺少父目录")?)
        .await
        .map_err(|e| format!("创建目录失败: {e}"))?;

    // 段划分：约每 24MB 一段，最少 1 段、最多 6 段
    const SEG_MIN: u64 = 24 * 1024 * 1024;
    const SEGMENTS_MAX: u64 = 6;
    let segments = expected_size
        .div_ceil(SEG_MIN)
        .clamp(1, SEGMENTS_MAX.min(expected_size.max(1)));
    let seg_size = expected_size.div_ceil(segments);

    // 段文件与每段已有进度（段文件长度即 offset）
    let seg_name = |i: u64| {
        let fname = part
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "blob".into());
        part.with_file_name(format!("{fname}.seg{i}"))
    };
    let mut seg_paths = Vec::new();
    let mut seg_offsets: Vec<Arc<AtomicU64>> = Vec::new();
    let mut seg_ranges: Vec<(u64, u64)> = Vec::new();
    for i in 0..segments {
        let start = i * seg_size;
        let end = expected_size.min(start + seg_size) - 1; // 闭区间
        let path = seg_name(i);
        let existing = tokio::fs::metadata(&path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        let seg_len = end - start + 1;
        // 段文件异常超长 → 截断为 0 重新下载该段
        let existing = if existing > seg_len { 0 } else { existing };
        seg_paths.push(path);
        seg_offsets.push(Arc::new(AtomicU64::new(existing)));
        seg_ranges.push((start, end));
    }

    // 提交段任务（全局段并发由 SEGMENT_PERMITS 限制），完成后经 mpsc 汇报
    static SEGMENT_PERMITS: std::sync::OnceLock<Arc<Semaphore>> = std::sync::OnceLock::new();
    let permits = SEGMENT_PERMITS.get_or_init(|| Arc::new(Semaphore::new(10)));
    let (tx, mut rx) = tokio::sync::mpsc::channel::<(usize, Result<(), String>)>(segments as usize);
    for i in 0..segments as usize {
        let inner2 = inner.clone();
        let url2 = url.to_string();
        let path2 = seg_paths[i].clone();
        let counter = seg_offsets[i].clone();
        let permits2 = permits.clone();
        let (start, end) = seg_ranges[i];
        let tx2 = tx.clone();
        tauri::async_runtime::spawn(async move {
            let r = download_segment(inner2, url2, path2, counter, permits2, start, end).await;
            let _ = tx2.send((i, r)).await;
        });
    }
    drop(tx);

    // 进度轮询：各段 offset 求和（EMA 平滑速度），100ms 节流 emit
    let mut last_emit = Instant::now();
    let mut speed = 0u64;
    let mut last_sum = 0u64;
    let mut results: Vec<Option<Result<(), String>>> =
        (0..segments as usize).map(|_| None).collect();
    loop {
        // 收段完成结果
        while let Ok((i, r)) = rx.try_recv() {
            results[i] = Some(r);
        }
        if results.iter().all(|r| r.is_some()) {
            break;
        }
        tokio::time::sleep(PROGRESS_INTERVAL).await;
        while let Ok((i, r)) = rx.try_recv() {
            results[i] = Some(r);
        }

        // 取消：中止段任务并清理段文件
        if inner.ctrl.load(Ordering::SeqCst) == CTRL_CANCEL {
            for p in &seg_paths {
                let _ = tokio::fs::remove_file(p).await;
            }
            let _ = tokio::fs::remove_file(part).await;
            return Err("CANCELED".into());
        }

        let done: u64 = seg_offsets
            .iter()
            .map(|o| o.load(Ordering::Relaxed))
            .sum::<u64>()
            .min(expected_size);
        let now = Instant::now();
        let elapsed = now.duration_since(last_emit);
        if elapsed >= PROGRESS_INTERVAL {
            let instant = ((done.saturating_sub(last_sum)) as f64 / elapsed.as_secs_f64()) as u64;
            speed = if speed == 0 {
                instant
            } else {
                (speed * 3 + instant) / 4
            };
            last_emit = now;
            last_sum = done;
            let spd = speed;
            // 全部段都挂起 → 整体已暂停；否则处于下载中
            let holds = inner.pause_holds.load(Ordering::SeqCst);
            let status = if holds >= segments as usize {
                "paused"
            } else {
                "downloading"
            };
            ctx.patch(inner, |s| {
                s.downloaded = base + done;
                s.speed = spd;
                s.status = status.into();
            });
        }
    }

    // 收集段结果：任一段最终失败（RETRY 耗尽）→ 整体报可重试错误，段文件保留
    for r in results.into_iter().flatten() {
        match r {
            Ok(()) => {}
            Err(e) if e == "CANCELED" => return Err("CANCELED".into()),
            Err(e) => {
                return Err(if e.starts_with("RETRY:") {
                    e
                } else {
                    format!("RETRY:{e}")
                });
            }
        }
    }

    // 阶段一：按序拼接各段为 .part 文件，并上报合成进度
    ctx.patch(inner, |s| {
        s.status = "merging".into();
        s.speed = 0;
        s.downloaded = base + expected_size;
        s.stage_done = 0;
        s.stage_total = expected_size;
    });

    let mut out = tokio::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(part)
        .await
        .map_err(|e| format!("创建临时文件失败: {e}"))?;
    let mut merged: u64 = 0;
    let mut last_stage_emit = Instant::now();
    let mut canceled = false;
    for p in &seg_paths {
        let mut f = tokio::fs::File::open(p)
            .await
            .map_err(|e| format!("读取分段失败: {e}"))?;
        let mut buf = vec![0u8; 1024 * 512];
        loop {
            if inner.ctrl.load(Ordering::SeqCst) == CTRL_CANCEL {
                canceled = true;
                break;
            }
            let n = f
                .read(&mut buf)
                .await
                .map_err(|e| format!("读取分段失败: {e}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])
                .await
                .map_err(|e| format!("合并分段失败: {e}"))?;
            merged += n as u64;
            if last_stage_emit.elapsed() >= PROGRESS_INTERVAL {
                last_stage_emit = Instant::now();
                ctx.patch(inner, |s| {
                    s.stage_done = merged.min(expected_size);
                    s.stage_total = expected_size;
                });
            }
        }
        if canceled {
            break;
        }
    }
    out.flush().await.ok();
    drop(out);
    if canceled {
        for p in &seg_paths {
            let _ = tokio::fs::remove_file(p).await;
        }
        let _ = tokio::fs::remove_file(part).await;
        return Err("CANCELED".into());
    }
    for p in &seg_paths {
        let _ = tokio::fs::remove_file(p).await;
    }
    if merged != expected_size {
        let _ = tokio::fs::remove_file(part).await;
        return Err(format!(
            "RETRY:大小不匹配：期望 {expected_size} 字节，合并 {merged} 字节"
        ));
    }

    // 阶段二：独立校验合并后文件的 sha256，并上报校验进度
    ctx.patch(inner, |s| {
        s.status = "verifying".into();
        s.speed = 0;
        s.stage_done = 0;
        s.stage_total = expected_size;
    });
    let mut hasher = Sha256::new();
    let mut file = tokio::fs::File::open(part)
        .await
        .map_err(|e| format!("读取临时文件失败: {e}"))?;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut hashed: u64 = 0;
    let mut last_stage_emit = Instant::now();
    loop {
        if inner.ctrl.load(Ordering::SeqCst) == CTRL_CANCEL {
            drop(file);
            let _ = tokio::fs::remove_file(part).await;
            return Err("CANCELED".into());
        }
        let n = file
            .read(&mut buf)
            .await
            .map_err(|e| format!("校验读取失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        hashed += n as u64;
        if last_stage_emit.elapsed() >= PROGRESS_INTERVAL {
            last_stage_emit = Instant::now();
            ctx.patch(inner, |s| {
                s.stage_done = hashed.min(expected_size);
                s.stage_total = expected_size;
            });
        }
    }
    drop(file);
    if hashed != expected_size {
        let _ = tokio::fs::remove_file(part).await;
        return Err(format!(
            "RETRY:大小不匹配：期望 {expected_size} 字节，校验读取 {hashed} 字节"
        ));
    }
    let actual = format!("sha256:{:x}", hasher.finalize());
    if actual != digest {
        // 数据损坏：删除临时文件，不可自动重试
        let _ = tokio::fs::remove_file(part).await;
        return Err(format!("sha256 校验失败：期望 {digest}，实际 {actual}"));
    }

    // 落盘：若最终文件已被并发任务先写入则丢弃临时，否则重命名
    if tokio::fs::metadata(dest).await.is_ok() {
        let _ = tokio::fs::remove_file(part).await;
    } else {
        tokio::fs::rename(part, dest)
            .await
            .map_err(|e| format!("落盘失败: {e}"))?;
    }
    ctx.patch(inner, |s| {
        s.stage_done = 0;
        s.stage_total = 0;
    });
    Ok(())
}

/// 下载单个分段（段内独立续传 + 最多 2 次重试）
async fn download_segment(
    inner: Arc<TaskInner>,
    url: String,
    seg_path: PathBuf,
    counter: Arc<AtomicU64>,
    permits: Arc<Semaphore>,
    start: u64,
    end: u64,
) -> Result<(), String> {
    let _permit = permits.acquire().await;
    let seg_len = end - start + 1;

    let mut attempt = 0u32;
    loop {
        match download_segment_once(&inner, &url, &seg_path, &counter, start, end, seg_len).await {
            Ok(()) => return Ok(()),
            Err(e) if e.starts_with("RETRY:") && attempt < 2 => {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2u64 << attempt)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

/// 分段的单次下载尝试
async fn download_segment_once(
    inner: &TaskInner,
    url: &str,
    seg_path: &Path,
    counter: &AtomicU64,
    start: u64,
    end: u64,
    seg_len: u64,
) -> Result<(), String> {
    let existing = tokio::fs::metadata(seg_path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    if existing >= seg_len {
        counter.store(seg_len, Ordering::Relaxed);
        return Ok(());
    }
    counter.store(existing, Ordering::Relaxed);

    let file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(seg_path)
        .await
        .map_err(|e| format!("创建分段临时文件失败: {e}"))?;
    let mut file = file;

    let client = blob_client()?;
    let range = format!("bytes={}-{}", start + existing, end);
    let resp = client
        .get(url)
        .header(reqwest::header::RANGE, range)
        .send()
        .await
        .map_err(|e| format!("RETRY:分段请求失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("RETRY:分段下载返回 HTTP {}", resp.status()));
    }
    // 服务器不支持 Range（返回 200 全量）：仅首段可用，否则报错重试
    if resp.status().as_u16() == 200 && (existing > 0 || start > 0) {
        return Err("RETRY:分段请求未返回期望范围".into());
    }

    let mut stream = resp.bytes_stream();
    let mut seg_off = existing;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("RETRY:分段下载中断: {e}"))?;

        // 暂停时挂起等待恢复；挂起计数供主循环判定整体状态
        while inner.ctrl.load(Ordering::SeqCst) == CTRL_PAUSE {
            file.flush().await.ok();
            inner.pause_holds.fetch_add(1, Ordering::SeqCst);
            let r = wait_while_paused(inner).await;
            inner.pause_holds.fetch_sub(1, Ordering::SeqCst);
            r?;
        }
        if inner.ctrl.load(Ordering::SeqCst) == CTRL_CANCEL {
            file.flush().await.ok();
            drop(file);
            let _ = tokio::fs::remove_file(seg_path).await;
            return Err("CANCELED".into());
        }

        file.write_all(&chunk)
            .await
            .map_err(|e| format!("写入分段临时文件失败: {e}"))?;
        seg_off += chunk.len() as u64;
        counter.store(seg_off.min(seg_len), Ordering::Relaxed);

        // 全局限速：超出本秒额度时等待（最长约 1s，暂停/取消响应略延迟可接受）
        if let Some(wait) = throttle(chunk.len() as u64) {
            tokio::time::sleep(wait).await;
        }
    }
    file.flush().await.ok();
    drop(file);

    let final_len = tokio::fs::metadata(seg_path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    if final_len != seg_len {
        return Err(format!(
            "RETRY:分段大小不匹配：期望 {seg_len}，实际 {final_len}"
        ));
    }
    Ok(())
}

/// blob 下载专用客户端：大文件不能设总超时，只限制读空闲
fn blob_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let c = CLIENT.get_or_init(|| {
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::limited(10))
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .user_agent(crate::scraper::USER_AGENT);
        if let Some(proxy) = crate::settings::load().proxy {
            builder = builder.proxy(reqwest::Proxy::all(&proxy).expect("代理地址无效"));
        }
        builder.build().expect("HTTP 客户端构建不应失败")
    });
    Ok(c)
}
