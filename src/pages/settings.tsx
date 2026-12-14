import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, Globe, ListOrdered, Save } from "lucide-react";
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
import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "@/lib/types";

interface SettingsForm {
  downloadDir: string;
  concurrency: number;
  proxy: string;
}

export function SettingsPage() {
  const [settings, setSettings] = useState<SettingsForm>({
    downloadDir: "",
    concurrency: 3,
    proxy: "",
  });
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    void invoke<Settings>("get_settings").then((s) =>
      setSettings({
        downloadDir: s.downloadDir ?? "",
        concurrency: s.concurrency ?? 3,
        proxy: s.proxy ?? "",
      }),
    );
  }, []);

  async function pickDir() {
    const picked = await open({ directory: true, multiple: false });
    if (typeof picked === "string") {
      setSettings((s) => ({ ...s, downloadDir: picked }));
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
        },
      });
      toast.success("设置已保存，重启应用后生效");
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
            修改保存后需重启应用生效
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
          LamaPull v0.1.0 · 独立模型拉取工具，与 Ollama 官方无关联
        </p>
      </div>
    </div>
  );
}
