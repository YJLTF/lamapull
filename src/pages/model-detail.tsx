import { Link, useNavigate, useParams } from "react-router";
import { useQuery } from "@tanstack/react-query";
import { ArrowDownToLine, ArrowLeft, Package, TriangleAlert } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Skeleton } from "@/components/ui/skeleton";
import { modelDetail, startDownload } from "@/lib/api";
import type { ModelTag } from "@/lib/types";

const capabilityStyles: Record<string, string> = {
  thinking: "border-violet-400/25 bg-violet-400/10 text-violet-300",
  tools: "border-sky-400/25 bg-sky-400/10 text-sky-300",
  vision: "border-emerald-400/25 bg-emerald-400/10 text-emerald-300",
  embedding: "border-amber-400/25 bg-amber-400/10 text-amber-300",
  reasoning: "border-rose-400/25 bg-rose-400/10 text-rose-300",
  cloud: "border-zinc-400/25 bg-zinc-400/10 text-zinc-300",
};

export function ModelDetailPage() {
  const { namespace = "library", name = "" } = useParams();
  const navigate = useNavigate();
  const { data, isPending, isError, error, refetch } = useQuery({
    queryKey: ["detail", namespace, name],
    queryFn: () => modelDetail(namespace, name),
    staleTime: 5 * 60_000,
  });

  /** "qwen3:0.6b" → (name, tag) */
  function splitTag(fullTag: string): [string, string] {
    const i = fullTag.indexOf(":");
    return i >= 0 ? [fullTag.slice(0, i), fullTag.slice(i + 1)] : [fullTag, "latest"];
  }

  async function handleDownload(t: ModelTag, mode: "ollama" | "gguf") {
    const [modelName, tag] = splitTag(t.tag);
    try {
      await startDownload(namespace, modelName, tag, mode);
      toast.success(`已加入下载队列：${t.tag}（${mode === "gguf" ? "GGUF 导出" : "Ollama 布局"}）`);
      navigate("/downloads");
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    }
  }

  return (
    <div className="mx-auto max-w-4xl px-8 py-8">
      <Button variant="ghost" size="sm" asChild className="-ml-2 mb-6">
        <Link to="/">
          <ArrowLeft className="size-4" />
          返回搜索
        </Link>
      </Button>

      {isPending && (
        <div className="space-y-4">
          <Skeleton className="h-8 w-48" />
          <Skeleton className="h-4 w-full max-w-xl" />
          <Skeleton className="h-64 w-full rounded-xl" />
        </div>
      )}

      {isError && (
        <Card className="border-destructive/30 bg-destructive/5">
          <CardContent className="flex flex-col items-center gap-3 py-10 text-center">
            <TriangleAlert className="size-8 text-destructive/70" />
            <div>
              <p className="text-sm font-medium">加载详情失败</p>
              <p className="mt-1 text-xs text-muted-foreground">
                {error instanceof Error ? error.message : String(error)}
              </p>
            </div>
            <Button variant="outline" size="sm" onClick={() => refetch()}>
              重试
            </Button>
          </CardContent>
        </Card>
      )}

      {data && (
        <>
          {/* 头部 */}
          <div className="flex flex-wrap items-center gap-3">
            <h1 className="text-2xl font-semibold tracking-tight">
              {data.namespace === "library" ? data.name : `${data.namespace}/${data.name}`}
            </h1>
            {data.capabilities.map((cap) => (
              <Badge
                key={cap}
                variant="outline"
                className={`rounded-full px-2.5 font-normal ${
                  capabilityStyles[cap] ?? capabilityStyles.cloud
                }`}
              >
                {cap}
              </Badge>
            ))}
          </div>

          <p className="mt-3 max-w-3xl text-sm leading-relaxed text-muted-foreground">
            {data.description}
          </p>

          {/* 参数量变体 */}
          {data.variants.length > 0 && (
            <div className="mt-4 flex flex-wrap items-center gap-1.5">
              <span className="mr-1 text-xs text-muted-foreground">参数量变体</span>
              {data.variants.map((v) => (
                <span
                  key={v}
                  className="rounded-md border border-border/60 bg-card px-2 py-0.5 font-mono text-xs text-foreground/80"
                >
                  {v}
                </span>
              ))}
            </div>
          )}

          {/* Tags 表格 */}
          <div className="mt-8 overflow-hidden rounded-xl border border-border/70">
            <div className="grid grid-cols-[1fr_90px_90px_80px_90px_44px] items-center gap-2 border-b border-border/70 bg-card/60 px-4 py-2.5 text-xs font-medium text-muted-foreground">
              <span>版本</span>
              <span>体积</span>
              <span>上下文</span>
              <span>输入</span>
              <span>更新</span>
              <span />
            </div>
            {data.tags.map((t, i) => (
              <div
                key={t.tag}
                className={`grid grid-cols-[1fr_90px_90px_80px_90px_44px] items-center gap-2 px-4 py-2.5 text-sm ${
                  i % 2 === 1 ? "bg-card/40" : ""
                } transition-colors hover:bg-accent/40`}
              >
                <span className="truncate font-mono text-[13px]" title={t.tag}>
                  {t.tag}
                </span>
                <span
                  className="truncate tabular-nums text-foreground/90"
                  title={t.size || undefined}
                >
                  {t.size || "—"}
                </span>
                <span className="text-muted-foreground">{t.context ?? "—"}</span>
                <span className="text-muted-foreground">{t.input ?? "—"}</span>
                <span className="text-muted-foreground">{t.updatedAgo ?? "—"}</span>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon"
                      className="size-7 text-muted-foreground hover:text-foreground"
                    >
                      <ArrowDownToLine className="size-3.5" />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-52">
                    <DropdownMenuItem onClick={() => void handleDownload(t, "ollama")}>
                      <Package className="size-4" />
                      下载（Ollama 兼容布局）
                    </DropdownMenuItem>
                    <DropdownMenuItem onClick={() => void handleDownload(t, "gguf")}>
                      <ArrowDownToLine className="size-4" />
                      导出裸 GGUF
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              </div>
            ))}
          </div>

          <p className="mt-4 text-xs text-muted-foreground/70">
            共 {data.tags.length} 个版本 · 体积来自 ollama.com 页面，精确字节数将在下载时通过 registry manifest 确认
          </p>
        </>
      )}
    </div>
  );
}
