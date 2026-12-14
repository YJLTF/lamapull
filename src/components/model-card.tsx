import { Link, useNavigate } from "react-router";
import { ArrowDownToLine, CloudDownload } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
} from "@/components/ui/card";
import type { ModelCapability, ModelSummary } from "@/lib/types";

/** 能力标签的配色（暗色下的淡彩） */
const capabilityStyles: Record<string, string> = {
  thinking: "border-violet-400/25 bg-violet-400/10 text-violet-300",
  tools: "border-sky-400/25 bg-sky-400/10 text-sky-300",
  vision: "border-emerald-400/25 bg-emerald-400/10 text-emerald-300",
  embedding: "border-amber-400/25 bg-amber-400/10 text-amber-300",
  reasoning: "border-rose-400/25 bg-rose-400/10 text-rose-300",
  cloud: "border-zinc-400/25 bg-zinc-400/10 text-zinc-300",
};

function CapabilityBadge({ cap }: { cap: ModelCapability }) {
  const style = capabilityStyles[cap] ?? capabilityStyles.cloud;
  return (
    <Badge variant="outline" className={`rounded-full px-2 font-normal ${style}`}>
      {cap}
    </Badge>
  );
}

interface ModelCardProps {
  model: ModelSummary;
}

export function ModelCard({ model }: ModelCardProps) {
  const navigate = useNavigate();
  const { namespace, name } = model;
  const href = `/model/${namespace}/${name}`;

  return (
    <Card className="gap-4 p-5 transition-colors hover:border-foreground/20">
      <CardHeader className="flex flex-row items-start justify-between gap-2 p-0">
        <Link
          to={href}
          className="truncate text-[15px] font-medium hover:underline underline-offset-4"
        >
          {namespace === "library" ? name : `${namespace}/${name}`}
        </Link>
        <div className="flex flex-wrap justify-end gap-1">
          {model.capabilities.slice(0, 3).map((cap) => (
            <CapabilityBadge key={cap} cap={cap} />
          ))}
        </div>
      </CardHeader>

      <CardContent className="p-0">
        <p className="line-clamp-2 text-sm leading-relaxed text-muted-foreground">
          {model.description || "暂无描述"}
        </p>
      </CardContent>

      <CardFooter className="p-0">
        <div className="flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-1 text-xs text-muted-foreground">
          {model.pulls && (
            <>
              <CloudDownload className="size-3.5" />
              <span>{model.pulls}</span>
            </>
          )}
          {model.tags != null && (
            <>
              <span className="opacity-50">·</span>
              <span>{model.tags} 个版本</span>
            </>
          )}
          {model.updatedAgo && (
            <>
              <span className="opacity-50">·</span>
              <span title="最近更新">{model.updatedAgo}</span>
            </>
          )}
          {model.variants.slice(0, 3).map((v) => (
            <span
              key={v}
              className="rounded-md border border-border/60 px-1.5 py-px font-mono text-[10px] text-muted-foreground"
            >
              {v}
            </span>
          ))}
        </div>
        <Button
          variant="ghost"
          size="icon"
          className="ml-auto size-8 shrink-0 text-muted-foreground hover:text-foreground"
          title="选择版本下载"
          onClick={() => navigate(href)}
        >
          <ArrowDownToLine className="size-4" />
        </Button>
      </CardFooter>
    </Card>
  );
}
