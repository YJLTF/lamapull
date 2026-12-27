import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { toast } from "sonner";
import { getSettings, listDownloads } from "@/lib/api";
import type { DownloadTask } from "@/lib/types";

interface DownloadStore {
  tasks: Record<string, DownloadTask>;
  /** 是否已完成初始加载 */
  loaded: boolean;
  upsert: (task: DownloadTask) => void;
  remove: (id: string) => void;
  load: () => Promise<void>;
}

/** 系统通知开关（应用启动时读一次，修改后重启生效） */
let notifyEnabled = true;
void getSettings().then((s) => {
  notifyEnabled = s.notifyEnabled;
});

async function sendSystemNotification(title: string, body: string) {
  if (!notifyEnabled) return;
  let granted = await isPermissionGranted();
  if (!granted) {
    granted = (await requestPermission()) === "granted";
  }
  if (granted) {
    sendNotification({ title, body });
  }
}

function displayName(task: DownloadTask) {
  return task.namespace === "library"
    ? task.name
    : `${task.namespace}/${task.name}`;
}

export const useDownloadStore = create<DownloadStore>((set, get) => ({
  tasks: {},
  loaded: false,

  upsert: (task) => {
    const prev = get().tasks[task.id];
    set((s) => ({ tasks: { ...s.tasks, [task.id]: task } }));

    if (task.status === "completed" && prev && prev.status !== "completed") {
      void sendSystemNotification("下载完成", `${displayName(task)}:${task.tag}`);
      toast.success(`下载完成：${task.name}:${task.tag}`);

      // 全部任务完成 → 汇总通知
      const rest = Object.values(get().tasks);
      if (
        rest.length > 1 &&
        rest.every((t) => t.status === "completed" || t.status === "failed")
      ) {
        const failed = rest.filter((t) => t.status === "failed").length;
        if (failed === 0) {
          void sendSystemNotification(
            "全部任务完成",
            `${rest.length} 个模型均已下载`,
          );
        }
      }
    }

    if (task.status === "failed" && prev && prev.status !== "failed") {
      void sendSystemNotification(
        "下载失败",
        `${displayName(task)}:${task.tag}${task.error ? ` · ${task.error}` : ""}`,
      );
      toast.error(`下载失败：${task.name}:${task.tag}`, {
        description: task.error ?? undefined,
      });
    }
  },

  remove: (id) =>
    set((s) => {
      const tasks = { ...s.tasks };
      delete tasks[id];
      return { tasks };
    }),

  load: async () => {
    const tasks = await listDownloads();
    set({
      tasks: Object.fromEntries(tasks.map((t) => [t.id, t])),
      loaded: true,
    });
  },
}));

/** 全局注册一次：把 Rust 端 dl-state 事件灌入 store */
export async function bindDownloadEvents(): Promise<() => void> {
  const unlisten = await listen<DownloadTask>("dl-state", (e) => {
    useDownloadStore.getState().upsert(e.payload);
  });
  await useDownloadStore.getState().load();
  return unlisten;
}

/** 活跃任务数（侧栏徽标用） */
export function useActiveTaskCount(): number {
  return useDownloadStore((s) =>
    Object.values(s.tasks).filter((t) =>
      ["queued", "downloading", "merging", "verifying", "paused"].includes(
        t.status,
      ),
    ).length,
  );
}
