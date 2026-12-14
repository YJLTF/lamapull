import { useEffect, useState } from "react";
import { NavLink, useLocation } from "react-router";
import {
  ArrowDownToLine,
  Boxes,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Settings,
} from "lucide-react";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useActiveTaskCount } from "@/stores/downloads";

const navItems = [
  { to: "/", icon: Search, label: "搜索模型" },
  { to: "/downloads", icon: ArrowDownToLine, label: "下载队列" },
  { to: "/library", icon: Boxes, label: "我的模型" },
  { to: "/settings", icon: Settings, label: "设置" },
] as const;

const EXPANDED_KEY = "lamapull.sidebar-expanded";

/** Logo 方块（两种模式共用，保证视觉一致） */
function LogoMark() {
  return (
    <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-indigo-500 to-violet-600 text-sm font-bold text-white shadow-sm">
      L
    </span>
  );
}

/** 左侧导航栏：纯图标 / 图标+文字两种模式，切换记忆在 localStorage */
export function AppSidebar() {
  const activeCount = useActiveTaskCount();
  const { pathname } = useLocation();
  const [expanded, setExpanded] = useState(
    () => localStorage.getItem(EXPANDED_KEY) === "1",
  );

  useEffect(() => {
    localStorage.setItem(EXPANDED_KEY, expanded ? "1" : "0");
  }, [expanded]);

  return (
    <TooltipProvider delayDuration={200}>
      <aside
        className={`flex shrink-0 flex-col overflow-hidden border-r border-border/60 bg-card/40 transition-[width] duration-200 ease-out ${
          expanded ? "w-[180px] px-3" : "w-[60px] items-center"
        }`}
      >
        {/* Logo：收起时套 size-10 外壳与导航按钮中心线对齐；展开时与导航图标左对齐 */}
        {expanded ? (
          <NavLink
            to="/"
            className="mt-4 flex h-10 shrink-0 items-center gap-5 px-2.5"
          >
            <LogoMark />
            <span className="shrink-0 whitespace-nowrap text-sm font-semibold tracking-tight">
              LamaPull
            </span>
          </NavLink>
        ) : (
          <NavLink
            to="/"
            className="mt-4 flex size-10 shrink-0 items-center justify-center"
          >
            <LogoMark />
          </NavLink>
        )}

        {/* 导航 */}
        <nav
          className={`mt-5 flex flex-1 flex-col gap-1.5 ${
            expanded ? "" : "items-center"
          }`}
        >
          {navItems.map(({ to, icon: Icon, label }) => {
            // 注意：不能用 NavLink 的函数 className——外层 TooltipTrigger 的
            // Radix Slot 合并 props 时会把函数 toString 成字符串，导致类名失效
            const isActive =
              to === "/" ? pathname === "/" : pathname.startsWith(to);
            return (
              <Tooltip key={to} open={expanded ? false : undefined}>
                <TooltipTrigger asChild>
                  <NavLink
                    to={to}
                    end={to === "/"}
                    className={`relative flex h-10 shrink-0 items-center overflow-hidden rounded-lg transition-colors ${
                      expanded ? "gap-5 px-2.5" : "w-10 justify-center"
                    } ${
                      isActive
                        ? "bg-accent text-foreground"
                        : "text-muted-foreground hover:bg-accent/50 hover:text-foreground"
                    }`}
                  >
                    <Icon className="size-[18px] shrink-0" />
                    {expanded && (
                      <span className="shrink-0 whitespace-nowrap text-sm">
                        {label}
                      </span>
                    )}
                    {to === "/downloads" && activeCount > 0 && (
                      expanded ? (
                        <span className="ml-auto shrink-0 whitespace-nowrap rounded-full bg-indigo-400/15 px-1.5 py-0.5 text-[10px] font-medium leading-none tabular-nums text-indigo-300">
                          {activeCount}
                        </span>
                      ) : (
                        <span className="absolute right-1.5 top-1.5 size-1.5 rounded-full bg-indigo-400" />
                      )
                    )}
                  </NavLink>
                </TooltipTrigger>
                <TooltipContent side="right">
                  {label}
                  {to === "/downloads" &&
                    activeCount > 0 &&
                    ` · ${activeCount} 个活跃任务`}
                </TooltipContent>
              </Tooltip>
            );
          })}
        </nav>

        {/* 底部：模式切换 + 版本号 */}
        <div
          className={`flex shrink-0 flex-col gap-1 pb-3 ${
            expanded ? "" : "items-center"
          }`}
        >
          <button
            type="button"
            onClick={() => setExpanded((v) => !v)}
            title={expanded ? "收起侧栏" : "展开侧栏"}
            className={`flex h-9 items-center overflow-hidden rounded-lg text-muted-foreground transition-colors hover:bg-accent/50 hover:text-foreground ${
              expanded ? "gap-5 px-2.5" : "w-10 justify-center"
            }`}
          >
            {expanded ? (
              <PanelLeftClose className="size-[18px] shrink-0" />
            ) : (
              <PanelLeftOpen className="size-[18px] shrink-0" />
            )}
            {expanded && (
              <span className="shrink-0 whitespace-nowrap text-sm">
                收起侧栏
              </span>
            )}
          </button>
          <div
            className={`text-[10px] text-muted-foreground/50 ${
              expanded ? "px-2.5" : ""
            }`}
          >
            {expanded ? "LamaPull v0.2.0" : "v0.2.0"}
          </div>
        </div>
      </aside>
    </TooltipProvider>
  );
}
