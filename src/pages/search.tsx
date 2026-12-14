import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowDownWideNarrow,
  LoaderCircle,
  Search,
  TriangleAlert,
  Wifi,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { ModelCard } from "@/components/model-card";
import { popularModels, searchModels } from "@/lib/api";

/** 每批挂载的卡片数（流式渲染） */
const PAGE_SIZE = 18;

type SortKey = "default" | "pulls" | "updated";

/** "8.9M" / "45.2K" → 数值（用于排序） */
function parsePulls(s: string): number {
  const m = s.match(/([\d.]+)\s*([KMB])?/i);
  if (!m) return 0;
  const n = Number.parseFloat(m[1]);
  const unit = m[2]?.toUpperCase() ?? "";
  const mult = unit === "K" ? 1e3 : unit === "M" ? 1e6 : unit === "B" ? 1e9 : 1;
  return n * mult;
}

/** "1w" / "3d" / "2 years ago" / "3 months ago" → 天数（越小越新） */
function parseAgoDays(s: string): number {
  const m = s.match(
    /(\d+)\s*(minutes?|hours?|days?|weeks?|months?|years?)/i,
  );
  if (!m) return Number.POSITIVE_INFINITY;
  const n = Number.parseInt(m[1], 10);
  const unit = m[2].toLowerCase();
  const days: Record<string, number> = {
    minute: 1 / 1440,
    hour: 1 / 24,
    day: 1,
    week: 7,
    month: 30,
    year: 365,
  };
  return n * (days[unit] ?? Number.POSITIVE_INFINITY);
}

const sortOptions: { key: SortKey; label: string }[] = [
  { key: "default", label: "默认" },
  { key: "pulls", label: "拉取量" },
  { key: "updated", label: "更新时间" },
];

const capabilityLabels: Record<string, string> = {
  thinking: "思考",
  tools: "工具",
  vision: "视觉",
  embedding: "向量",
  reasoning: "推理",
};

export function SearchPage() {
  const [input, setInput] = useState("");
  const [keyword, setKeyword] = useState("");
  // 筛选：能力标签多选（AND）+ 排序
  const [activeCaps, setActiveCaps] = useState<string[]>([]);
  const [sortKey, setSortKey] = useState<SortKey>("default");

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

  const models = useMemo(() => data ?? [], [data]);
  const headerText = keyword ? `“${keyword}” 的搜索结果` : "热门模型";

  // 当前结果中出现过的能力标签（动态生成筛选选项）
  const allCaps = useMemo(() => {
    const set = new Set<string>();
    for (const m of models) for (const c of m.capabilities) set.add(c);
    return [...set];
  }, [models]);

  // 过滤（多选 AND）+ 排序
  const filtered = useMemo(() => {
    const list = models.filter((m) =>
      activeCaps.every((c) => m.capabilities.includes(c)),
    );
    if (sortKey === "pulls") {
      return [...list].sort(
        (a, b) => parsePulls(b.pulls ?? "") - parsePulls(a.pulls ?? ""),
      );
    }
    if (sortKey === "updated") {
      return [...list].sort(
        (a, b) =>
          parseAgoDays(a.updatedAgo ?? "") - parseAgoDays(b.updatedAgo ?? ""),
      );
    }
    return list;
  }, [models, activeCaps, sortKey]);

  const toggleCap = (cap: string) =>
    setActiveCaps((caps) =>
      caps.includes(cap) ? caps.filter((c) => c !== cap) : [...caps, cap],
    );

  // 流式懒加载：首屏只挂载一批，滚动接近底部时追加下一批
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const sentinelRef = useRef<HTMLDivElement>(null);

  // 数据 / 筛选 / 排序变化 → 回到首批
  useEffect(() => {
    setVisibleCount(PAGE_SIZE);
  }, [keyword, activeCaps, sortKey]);

  useEffect(() => {
    const el = sentinelRef.current;
    if (!el || visibleCount >= filtered.length) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries[0].isIntersecting) {
          setVisibleCount((c) => Math.min(c + PAGE_SIZE, filtered.length));
        }
      },
      { rootMargin: "600px 0px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [visibleCount, filtered.length]);

  const visible = filtered.slice(0, visibleCount);
  const hasMore = visibleCount < filtered.length;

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
        <div className="mb-3 flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <h2 className="text-sm font-medium text-muted-foreground">
            {headerText}
            {data && (
              <span className="ml-2 font-normal opacity-70">
                {filtered.length === models.length
                  ? `${models.length} 个`
                  : `${filtered.length} / ${models.length} 个`}
              </span>
            )}
          </h2>

          {/* 排序 */}
          <div className="flex items-center gap-1">
            <ArrowDownWideNarrow className="size-3.5 text-muted-foreground/70" />
            {sortOptions.map(({ key, label }) => (
              <button
                key={key}
                type="button"
                onClick={() => setSortKey(key)}
                className={`rounded-md px-2 py-1 text-xs transition-colors ${
                  sortKey === key
                    ? "bg-accent text-foreground"
                    : "text-muted-foreground hover:bg-accent/50 hover:text-foreground"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {/* 能力筛选 */}
        {allCaps.length > 0 && (
          <div className="mb-4 flex flex-wrap items-center gap-1.5">
            {allCaps.map((cap) => {
              const active = activeCaps.includes(cap);
              return (
                <button
                  key={cap}
                  type="button"
                  onClick={() => toggleCap(cap)}
                  title={`筛选 ${capabilityLabels[cap] ?? cap} 模型`}
                  className={`rounded-full border px-2.5 py-0.5 text-[11px] transition-colors ${
                    active
                      ? "border-indigo-400/40 bg-indigo-400/15 text-indigo-300"
                      : "border-border/70 bg-card/60 text-muted-foreground hover:border-foreground/25 hover:text-foreground"
                  }`}
                >
                  {capabilityLabels[cap] ?? cap}
                  <span className="ml-1 font-mono text-[10px] opacity-60">
                    {cap}
                  </span>
                </button>
              );
            })}
            {activeCaps.length > 0 && (
              <button
                type="button"
                onClick={() => setActiveCaps([])}
                className="ml-1 text-xs text-muted-foreground hover:text-foreground"
              >
                清除筛选
              </button>
            )}
          </div>
        )}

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
            {filtered.length > 0 && (
              <div
                ref={sentinelRef}
                className="flex items-center justify-center gap-2 py-6 text-xs text-muted-foreground/70"
              >
                {hasMore ? (
                  <>
                    <LoaderCircle className="size-3.5 animate-spin" />
                    继续下滑加载更多 · 已显示 {visible.length} /{" "}
                    {filtered.length}
                  </>
                ) : (
                  filtered.length > PAGE_SIZE &&
                  `已加载全部 ${filtered.length} 个模型`
                )}
              </div>
            )}
          </>
        )}

        {data && filtered.length === 0 && (
          <div className="flex flex-col items-center gap-3 py-16 text-center text-sm text-muted-foreground">
            <Wifi className="size-8 text-muted-foreground/40" />
            {models.length === 0
              ? `没有匹配“${keyword}”的模型`
              : "当前筛选条件下没有模型，试试清除筛选"}
          </div>
        )}
      </section>
    </div>
  );
}
