import { useEffect } from "react";
import { Link } from "react-router";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  CheckCircle2,
  Clock,
  FolderOpen,
  Loader2,
  PackageOpen,
  Pause,
  Play,
  Search,
  ShieldCheck,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import { toast } from "sonner";
import { invoke } from "@tauri-apps/api/core";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { Separator } from "@/components/ui/separator";
import { pauseDownload, removeDownload, resumeDownload } from "@/lib/api";
import { formatBytes, formatEta, formatSpeed } from "@/lib/format";
import type { DownloadTask } from "@/lib/types";
import { useDownloadStore } from "@/stores/downloads";

/** 打开数据目录（设置里的自定义目录或默认 ~/.lamapull） */
async function openDataDir() {
  const base = await invoke<string>("get_data_dir");
  await openPath(base);
}

const statusLabel: Record<string, string> = {
  queued: "排队中",
  downloading: "下载中",
  merging: "合成中",
  verifying: "校验中",
  paused: "已暂停",
  completed: "已完成",
  failed: "失败",
};

function TaskCard({ task }: { task: DownloadTask }) {
  const percent =
    task.total > 0 ? Math.min((task.downloaded / task.total) * 100, 100) : 0;
  const remaining = task.total - task.downloaded;
  const isDone = task.status === "completed";
  const isFailed = task.status === "failed";
  const isMerging = task.status === "merging";
  const isVerifying = task.status === "verifying";
  const isFinishing = isMerging || isVerifying;
  const stagePercent =
    task.stageTotal > 0
      ? Math.min((task.stageDone / task.stageTotal) * 100, 100)
      : 0;

  return (
    <div className="rounded-xl border border-border/70 bg-card/60 p-4">
      <div className="flex items-center gap-2">
        <span className="font-mono text-sm font-medium">
          {task.namespace === "library"
            ? task.name
            : `${task.namespace}/${task.name}`}
          <span className="text-muted-foreground">:{task.tag}</span>
        </span>
        <Badge
          variant="outline"
          className={`rounded-full px-2 text-[11px] font-normal ${
            task.mode === "gguf"
              ? "border-emerald-400/25 bg-emerald-400/10 text-emerald-300"
              : "border-sky-400/25 bg-sky-400/10 text-sky-300"
          }`}
        >
          {task.mode === "gguf" ? "GGUF" : "Ollama 布局"}
        </Badge>
        <div className="ml-auto flex items-center gap-1">
          {(task.status === "downloading" || task.status === "queued") && (
            <Button
              variant="ghost"
              size="icon"
              className="size-8"
              onClick={async () => {
                await pauseDownload(task.id);
              }}
            >
              <Pause className="size-4" />
            </Button>
          )}
          {(task.status === "paused" || task.status === "failed") && (
            <Button
              variant="ghost"
              size="icon"
              className="size-8"
              onClick={async () => {
                await resumeDownload(task.id);
                toast.info("已恢复下载");
              }}
            >
              <Play className="size-4" />
            </Button>
          )}
          <Button
            variant="ghost"
            size="icon"
            className="size-8 text-muted-foreground hover:text-destructive"
            onClick={async () => {
              await removeDownload(task.id);
              useDownloadStore.getState().remove(task.id);
            }}
          >
            <Trash2 className="size-4" />
          </Button>
        </div>
      </div>

      {/* 进度 */}
      <div className="mt-3 flex items-center gap-3">
        <Progress
          value={percent}
          className={`h-1.5 ${isFailed ? "[&>div]:bg-destructive" : ""}`}
        />
        <span className="w-12 shrink-0 text-right text-xs tabular-nums text-muted-foreground">
          {percent.toFixed(0)}%
        </span>
      </div>

      <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
        <span className="flex items-center gap-1">
          {task.status === "queued" && <Clock className="size-3.5" />}
          {isMerging && <Loader2 className="size-3.5 animate-spin" />}
          {isVerifying && <ShieldCheck className="size-3.5 text-sky-400" />}
          {isDone && <CheckCircle2 className="size-3.5 text-emerald-400" />}
          {isFailed && <TriangleAlert className="size-3.5 text-destructive" />}
          {statusLabel[task.status]}
        </span>
        <span className="tabular-nums">
          {formatBytes(task.downloaded)} / {formatBytes(task.total)}
        </span>
        {isFinishing && task.stageTotal > 0 && (
          <span className="tabular-nums">
            {formatBytes(task.stageDone)} / {formatBytes(task.stageTotal)} ·{" "}
            {stagePercent.toFixed(0)}%
          </span>
        )}
        {task.status === "downloading" && (
          <>
            <span className="tabular-nums">{formatSpeed(task.speed)}</span>
            <span>剩余 {formatEta(remaining, task.speed) || "—"}</span>
          </>
        )}
        {isFailed && task.error && (
          <span className="text-destructive/90" title={task.error}>
            {task.error.length > 60 ? `${task.error.slice(0, 60)}…` : task.error}
          </span>
        )}
        {isDone && (
          <Button
            variant="ghost"
            size="sm"
            className="h-6 gap-1 px-2 text-xs"
            onClick={() => void openDataDir()}
          >
            <FolderOpen className="size-3" />
            打开目录
          </Button>
        )}
      </div>
    </div>
  );
}

export function DownloadsPage() {
  const tasks = useDownloadStore((s) => s.tasks);
  const loaded = useDownloadStore((s) => s.loaded);
  const load = useDownloadStore((s) => s.load);

  useEffect(() => {
    if (!loaded) void load();
  }, [loaded, load]);

  const list = Object.values(tasks).sort(
    (a, b) => b.createdAt - a.createdAt,
  );
  const active = list.filter((t) => !["completed", "failed"].includes(t.status));
  const done = list.filter((t) => ["completed", "failed"].includes(t.status));

  return (
    <div className="mx-auto max-w-4xl px-8 py-8">
      <h1 className="text-xl font-semibold tracking-tight">下载队列</h1>
      <p className="mt-1 text-sm text-muted-foreground">
        支持多任务并发、断点续传与 sha256 校验，最多同时下载 3 个任务
      </p>

      {list.length === 0 && (
        <div className="flex flex-col items-center gap-4 py-28 text-center">
          <div className="flex size-16 items-center justify-center rounded-2xl bg-muted/50">
            <PackageOpen className="size-8 text-muted-foreground/50" />
          </div>
          <div>
            <p className="font-medium">暂无下载任务</p>
            <p className="mt-1 text-sm text-muted-foreground">
              去搜索页找一个模型，开始你的第一次拉取
            </p>
          </div>
          <Button asChild size="sm" className="mt-1">
            <Link to="/">
              <Search className="size-4" />
              去搜索模型
            </Link>
          </Button>
        </div>
      )}

      {active.length > 0 && (
        <section className="mt-6">
          <h2 className="mb-3 text-sm font-medium text-muted-foreground">
            进行中 · {active.length}
          </h2>
          <div className="flex flex-col gap-3">
            {active.map((t) => (
              <TaskCard key={t.id} task={t} />
            ))}
          </div>
        </section>
      )}

      {done.length > 0 && (
        <section className="mt-8">
          <Separator className="mb-6" />
          <h2 className="mb-3 text-sm font-medium text-muted-foreground">
            已结束 · {done.length}
          </h2>
          <div className="flex flex-col gap-3">
            {done.map((t) => (
              <TaskCard key={t.id} task={t} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
