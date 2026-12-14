import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  enable,
  disable,
  isEnabled,
} from "@tauri-apps/plugin-autostart";
import { FolderOpen, Gauge, Globe, ListOrdered, Save, BellRing, PanelRightClose, MonitorUp } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "@/lib/types";

interface SettingsForm {
  downloadDir: string;
  concurrency: number;
  proxy: string;
  closeToTray: boolean;
  notifyEnabled: boolean;
  speedLimitKb: number;
}

/** 限速档位（KB/s，0 = 不限） */
const speedOptions = [
  { value: 0, label: "不限" },
  { value: 1024, label: "1 MB/s" },
  { value: 5120, label: "5 MB/s" },
  { value: 20480, label: "20 MB/s" },
];

export function SettingsPage() {
  const [settings, setSettings] = useState<SettingsForm>({
    downloadDir: "",
    concurrency: 3,
    proxy: "",
    closeToTray: true,
    notifyEnabled: true,
    speedLimitKb: 0,
  });
  const [autostart, setAutostart] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    void invoke<Settings>("get_settings").then((s) =>
      setSettings({
        downloadDir: s.downloadDir ?? "",
        concurrency: s.concurrency ?? 3,
        proxy: s.proxy ?? "",
        closeToTray: s.closeToTray ?? true,
        notifyEnabled: s.notifyEnabled ?? true,
        speedLimitKb: s.speedLimitKb ?? 0,
      }),
    );
    void isEnabled().then(setAutostart).catch(() => {});
  }, []);

  async function pickDir() {
    const picked = await open({ directory: true, multiple: false });
    if (typeof picked === "string") {
      setSettings((s) => ({ ...s, downloadDir: picked }));
    }
  }

  async function toggleAutostart(on: boolean) {
    try {
      if (on) {
        await enable();
      } else {
        await disable();
      }
      setAutostart(on);
      toast.success(on ? "已开启开机自启" : "已关闭开机自启");
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    }
  }

  async function save() {
    setSaving(true);
    try {
      await invoke("save_settings", {
        newSettings: {
          downloadDir: settings.downloadDir || null,
          concurrency: settings.concurrency,
          proxy: settings.proxy || null,
          closeToTray: settings.closeToTray,
          notifyEnabled: settings.notifyEnabled,
          speedLimitKb: settings.speedLimitKb,
        },
      });
      toast.success("设置已保存（关闭行为与限速立即生效，其余重启后生效）");
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="mx-auto max-w-2xl px-8 py-8">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">设置</h1>
          <p className="mt-1 text-sm text-muted-foreground">
            关闭行为与限速保存后立即生效，其余需重启应用
          </p>
        </div>
        <Button onClick={save} disabled={saving} size="sm" className="gap-1.5">
          <Save className="size-4" />
          保存
        </Button>
      </div>

      <div className="mt-6 flex flex-col gap-4">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <FolderOpen className="size-4 text-muted-foreground" />
              数据目录
            </CardTitle>
            <CardDescription>
              模型存放位置：Ollama 兼容布局保存至
              <code className="mx-1 rounded bg-muted px-1">data/models</code>
              ，GGUF 导出至
              <code className="mx-1 rounded bg-muted px-1">data/gguf</code>
              。任务记录也保存在此目录。
            </CardDescription>
          </CardHeader>
          <CardContent className="flex gap-2">
            <Input
              value={settings.downloadDir}
              onChange={(e) =>
                setSettings((s) => ({ ...s, downloadDir: e.target.value }))
              }
              placeholder="默认：%USERPROFILE%\.lamapull"
              className="font-mono text-xs"
            />
            <Button
              variant="secondary"
              onClick={() => void pickDir()}
              className="shrink-0"
            >
              选择目录
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <ListOrdered className="size-4 text-muted-foreground" />
              并发下载数
            </CardTitle>
            <CardDescription>同时下载的任务数量，过高可能挤占带宽</CardDescription>
          </CardHeader>
          <CardContent>
            <div className="flex gap-1.5">
              {[1, 2, 3, 4, 5].map((n) => (
                <Button
                  key={n}
                  variant={settings.concurrency === n ? "default" : "secondary"}
                  size="icon"
                  className="size-9"
                  onClick={() => setSettings((s) => ({ ...s, concurrency: n }))}
                >
                  {n}
                </Button>
              ))}
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <Gauge className="size-4 text-muted-foreground" />
              下载限速
            </CardTitle>
            <CardDescription>
              全局速度上限（所有任务共享），保存后立即生效
            </CardDescription>
          </CardHeader>
          <CardContent>
            <div className="flex gap-1.5">
              {speedOptions.map(({ value, label }) => (
                <Button
                  key={value}
                  variant={settings.speedLimitKb === value ? "default" : "secondary"}
                  size="sm"
                  onClick={() => setSettings((s) => ({ ...s, speedLimitKb: value }))}
                >
                  {label}
                </Button>
              ))}
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <PanelRightClose className="size-4 text-muted-foreground" />
              关闭窗口时最小化到托盘
            </CardTitle>
            <CardDescription>
              点击关闭隐藏到系统托盘，下载继续；保存后立即生效。在托盘右键菜单中才真正退出
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Switch
              checked={settings.closeToTray}
              onCheckedChange={(v) =>
                setSettings((s) => ({ ...s, closeToTray: v }))
              }
            />
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <BellRing className="size-4 text-muted-foreground" />
              下载系统通知
            </CardTitle>
            <CardDescription>
              下载完成 / 失败时发送系统通知（最小化到托盘时尤为有用）
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Switch
              checked={settings.notifyEnabled}
              onCheckedChange={(v) =>
                setSettings((s) => ({ ...s, notifyEnabled: v }))
              }
            />
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <MonitorUp className="size-4 text-muted-foreground" />
              开机自启
            </CardTitle>
            <CardDescription>登录 Windows 后自动启动 LamaPull</CardDescription>
          </CardHeader>
          <CardContent>
            <Switch
              checked={autostart}
              onCheckedChange={(v) => void toggleAutostart(v)}
            />
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <Globe className="size-4 text-muted-foreground" />
              网络代理
            </CardTitle>
            <CardDescription>
              走代理访问 registry.ollama.ai，国内网络环境建议配置
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Input
              value={settings.proxy}
              onChange={(e) =>
                setSettings((s) => ({ ...s, proxy: e.target.value }))
              }
              placeholder="http://127.0.0.1:7890（留空则直连）"
              className="font-mono text-xs"
            />
          </CardContent>
        </Card>

        <Separator className="my-2" />
        <p className="text-xs text-muted-foreground/70">
          LamaPull v0.2.0 · 独立模型拉取工具，与 Ollama 官方无关联
        </p>
      </div>
    </div>
  );
}
