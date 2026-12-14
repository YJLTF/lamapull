import { useCallback, useEffect, useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  ArrowRightFromLine,
  Boxes,
  CheckCircle2,
  FolderOpen,
  PackageOpen,
  RefreshCw,
  TriangleAlert,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Badge } from "@/components/ui/badge";
import { deleteLocalModel, importToOllama, listLocalModels } from "@/lib/api";
import { formatBytes } from "@/lib/format";
import type { LocalModel } from "@/lib/types";

function displayName(m: LocalModel) {
  return m.namespace === "library" ? m.name : `${m.namespace}/${m.name}`;
}

export function LibraryPage() {
  const [models, setModels] = useState<LocalModel[]>([]);
  const [loading, setLoading] = useState(true);
  // 待确认删除的模型（Dialog）
  const [pendingDelete, setPendingDelete] = useState<LocalModel | null>(null);
  // 正在导入的模型 key（null = 无；"" = 全部导入）
  const [importing, setImporting] = useState<string | null>(null);

  const reload = useCallback(async () => {
    setLoading(true);
    try {
      setModels(await listLocalModels());
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  async function openDataDir() {
    const base = await invoke<string>("get_data_dir");
    await openPath(base);
  }

  async function confirmDelete() {
    if (!pendingDelete) return;
    const m = pendingDelete;
    setPendingDelete(null);
    try {
      await deleteLocalModel(m.namespace, m.name, m.tag, m.mode);
      toast.success(`已删除 ${displayName(m)}:${m.tag}`);
      void reload();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    }
  }

  async function doImport(m: LocalModel | null) {
    setImporting(m ? `${m.namespace}/${m.name}` : "");
    try {
      const r = await importToOllama(
        m ? { namespace: m.namespace, name: m.name, tag: m.tag } : undefined,
      );
      toast.success(
        `已导入 ${r.models} 个模型到 Ollama：拷贝 ${r.copiedBlobs} 个 blob（${formatBytes(r.copiedBytes)}），复用已有 ${r.skippedBlobs} 个`,
      );
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setImporting(null);
    }
  }

  const ollamaModels = models.filter((m) => m.mode === "ollama");
  const hasOllamaModels = ollamaModels.length > 0;

  return (
    <div className="mx-auto max-w-4xl px-8 py-8">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">我的模型</h1>
          <p className="mt-1 text-sm text-muted-foreground">
            已下载模型的本地管理：查看占用、删除清理、导入到本机 Ollama
          </p>
        </div>
        <div className="flex gap-2">
          {hasOllamaModels && (
            <Button
              size="sm"
              variant="secondary"
              className="gap-1.5"
              disabled={importing !== null}
              onClick={() => void doImport(null)}
            >
              <ArrowRightFromLine className="size-4" />
              全部导入 Ollama
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            className="gap-1.5"
            onClick={() => void reload()}
          >
            <RefreshCw className="size-4" />
            刷新
          </Button>
        </div>
      </div>

      {loading ? (
        <div className="space-y-3 pt-8">
          {Array.from({ length: 3 }).map((_, i) => (
            <div key={i} className="h-20 animate-pulse rounded-xl bg-muted/40" />
          ))}
        </div>
      ) : models.length === 0 ? (
        <div className="flex flex-col items-center gap-4 py-28 text-center">
          <div className="flex size-16 items-center justify-center rounded-2xl bg-muted/50">
            <PackageOpen className="size-8 text-muted-foreground/50" />
          </div>
          <div>
            <p className="font-medium">还没有已下载的模型</p>
            <p className="mt-1 text-sm text-muted-foreground">
              去搜索页下载一个模型，完成后会出现在这里
            </p>
          </div>
        </div>
      ) : (
        <div className="mt-6 flex flex-col gap-3">
          {models.map((m) => (
            <div
              key={`${m.namespace}/${m.name}/${m.tag}/${m.mode}`}
              className="flex items-center gap-3 rounded-xl border border-border/70 bg-card/60 p-4"
            >
              <div className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted/60">
                <Boxes className="size-4.5 text-muted-foreground" />
              </div>

              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="truncate font-mono text-sm font-medium">
                    {displayName(m)}
                    <span className="text-muted-foreground">:{m.tag}</span>
                  </span>
                  <Badge
                    variant="outline"
                    className={`rounded-full px-2 text-[11px] font-normal ${
                      m.mode === "gguf"
                        ? "border-emerald-400/25 bg-emerald-400/10 text-emerald-300"
                        : "border-sky-400/25 bg-sky-400/10 text-sky-300"
                    }`}
                  >
                    {m.mode === "gguf" ? "GGUF" : "Ollama 布局"}
                  </Badge>
                  {!m.blobsPresent && (
                    <Badge
                      variant="outline"
                      className="gap-1 rounded-full border-amber-400/25 bg-amber-400/10 px-2 text-[11px] font-normal text-amber-300"
                    >
                      <TriangleAlert className="size-3" />
                      文件缺失
                    </Badge>
                  )}
                </div>
                <div className="mt-1 flex items-center gap-3 text-xs text-muted-foreground">
                  <span className="tabular-nums">{formatBytes(m.totalSize)}</span>
                  {m.updatedAt > 0 && (
                    <span className="tabular-nums">
                      {new Date(m.updatedAt).toLocaleString("zh-CN", {
                        dateStyle: "short",
                        timeStyle: "short",
                      })}
                    </span>
                  )}
                  {m.blobsPresent && (
                    <span className="flex items-center gap-1">
                      <CheckCircle2 className="size-3 text-emerald-400/80" />
                      完整
                    </span>
                  )}
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-1">
                {m.mode === "ollama" && (
                  <Button
                    variant="ghost"
                    size="sm"
                    className="h-8 gap-1.5 px-2.5 text-xs"
                    disabled={importing !== null}
                    onClick={() => void doImport(m)}
                  >
                    <ArrowRightFromLine className="size-3.5" />
                    导入 Ollama
                  </Button>
                )}
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-8 text-muted-foreground"
                  title="打开所在目录"
                  onClick={() => void openDataDir()}
                >
                  <FolderOpen className="size-4" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-8 text-muted-foreground hover:text-destructive"
                  title="删除"
                  onClick={() => setPendingDelete(m)}
                >
                  <Trash2 className="size-4" />
                </Button>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* 删除确认 */}
      <Dialog
        open={pendingDelete !== null}
        onOpenChange={(v) => !v && setPendingDelete(null)}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>确认删除模型？</DialogTitle>
            <DialogDescription>
              将删除{" "}
              <span className="font-mono text-foreground">
                {pendingDelete && `${displayName(pendingDelete)}:${pendingDelete.tag}`}
              </span>{" "}
              的全部文件（约 {pendingDelete ? formatBytes(pendingDelete.totalSize) : ""}）。
              被其他模型共享的层会自动保留。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="secondary" onClick={() => setPendingDelete(null)}>
              取消
            </Button>
            <Button variant="destructive" onClick={() => void confirmDelete()}>
              删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
