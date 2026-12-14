import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { LoaderCircle, Search, TriangleAlert, Wifi } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { ModelCard } from "@/components/model-card";
import { popularModels, searchModels } from "@/lib/api";

/** 每批挂载的卡片数（流式渲染） */
const PAGE_SIZE = 18;

export function SearchPage() {
  const [input, setInput] = useState("");
  const [keyword, setKeyword] = useState("");

  // 输入防抖 350ms 后触发真实搜索
  useEffect(() => {
    const t = setTimeout(() => setKeyword(input.trim()), 350);
    return () => clearTimeout(t);
  }, [input]);

  const { data, isPending, isError, error, refetch } = useQuery({
    queryKey: ["models", keyword],
    queryFn: () => (keyword ? searchModels(keyword) : popularModels()),
    staleTime: 5 * 60_000,
  });

  const models = data ?? [];
  const headerText = keyword ? `“${keyword}” 的搜索结果` : "热门模型";

  // 流式懒加载：首屏只挂载一批，滚动接近底部时追加下一批
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const sentinelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setVisibleCount(PAGE_SIZE);
  }, [keyword]);

  useEffect(() => {
    const el = sentinelRef.current;
    if (!el || visibleCount >= models.length) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries[0].isIntersecting) {
          setVisibleCount((c) => Math.min(c + PAGE_SIZE, models.length));
        }
      },
      { rootMargin: "600px 0px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [visibleCount, models.length]);

  const visible = models.slice(0, visibleCount);
  const hasMore = visibleCount < models.length;

  return (
    <div className="mx-auto max-w-5xl px-8">
      {/* Hero */}
      <div className="pb-12 pt-16 text-center">
        <div className="mx-auto mb-6 flex size-14 items-center justify-center rounded-2xl bg-gradient-to-br from-indigo-500 to-violet-600 text-xl font-bold text-white shadow-lg shadow-indigo-950/40">
          L
        </div>
        <h1 className="text-3xl font-semibold tracking-tight">LamaPull</h1>
        <p className="mt-2 text-sm text-muted-foreground">
          无需安装 Ollama，直接检索并下载 Ollama 模型
        </p>

        {/* 搜索框 */}
        <div className="relative mx-auto mt-8 max-w-xl">
          <Search className="pointer-events-none absolute left-4 top-1/2 size-[18px] -translate-y-1/2 text-muted-foreground" />
          <Input
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder="搜索模型，如 qwen3、deepseek-r1…"
            className="h-12 rounded-xl border-border/80 bg-card pl-11 text-[15px] shadow-sm"
          />
        </div>
      </div>

      {/* 结果区 */}
      <section className="pb-16">
        <h2 className="mb-4 text-sm font-medium text-muted-foreground">
          {headerText}
          {data && (
            <span className="ml-2 font-normal opacity-70">{data.length} 个</span>
          )}
        </h2>

        {isError && (
          <Card className="border-destructive/30 bg-destructive/5">
            <CardContent className="flex flex-col items-center gap-3 py-10 text-center">
              <TriangleAlert className="size-8 text-destructive/70" />
              <div>
                <p className="text-sm font-medium">检索失败</p>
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

        {isPending && (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
            {Array.from({ length: 6 }).map((_, i) => (
              <Card key={i} className="gap-4 p-5">
                <div className="flex items-center justify-between">
                  <Skeleton className="h-5 w-28" />
                  <Skeleton className="h-5 w-16 rounded-full" />
                </div>
                <div className="space-y-2">
                  <Skeleton className="h-4 w-full" />
                  <Skeleton className="h-4 w-2/3" />
                </div>
                <Skeleton className="h-4 w-24" />
              </Card>
            ))}
          </div>
        )}

        {data && (
          <>
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
              {visible.map((model, i) => (
                // 新挂载的卡片淡入上滑；批内依次错开形成"流入"节奏
                <div
                  key={`${model.namespace}/${model.name}`}
                  className="animate-in fade-in slide-in-from-bottom-2 fill-mode-backwards duration-300"
                  style={{ animationDelay: `${(i % PAGE_SIZE) * 25}ms` }}
                >
                  <ModelCard model={model} />
                </div>
              ))}
            </div>

            {/* 滚动哨兵 + 进度提示 */}
            {models.length > 0 && (
              <div
                ref={sentinelRef}
                className="flex items-center justify-center gap-2 py-6 text-xs text-muted-foreground/70"
              >
                {hasMore ? (
                  <>
                    <LoaderCircle className="size-3.5 animate-spin" />
                    继续下滑加载更多 · 已显示 {visible.length} / {models.length}
                  </>
                ) : (
                  models.length > PAGE_SIZE &&
                  `已加载全部 ${models.length} 个模型`
                )}
              </div>
            )}
          </>
        )}

        {data && models.length === 0 && (
          <div className="flex flex-col items-center gap-3 py-16 text-center text-sm text-muted-foreground">
            <Wifi className="size-8 text-muted-foreground/40" />
            没有匹配“{keyword}”的模型
          </div>
        )}
      </section>
    </div>
  );
}
