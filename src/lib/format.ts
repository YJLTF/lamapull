/** 字节数人性化：1.4GB / 523MB / 12KB */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log2(bytes) / 10), units.length - 1);
  const v = bytes / 1024 ** i;
  return `${v >= 100 ? v.toFixed(0) : v.toFixed(1)}${units[i]}`;
}

/** 速度人性化：12.5MB/s */
export function formatSpeed(bytesPerSec: number): string {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return "";
  return `${formatBytes(bytesPerSec)}/s`;
}

/** 预计剩余时间：3分20秒 / 1小时5分 */
export function formatEta(remaining: number, speed: number): string {
  if (!Number.isFinite(speed) || speed <= 0) return "";
  const secs = Math.round(remaining / speed);
  if (secs < 60) return `${secs}秒`;
  if (secs < 3600) return `${Math.floor(secs / 60)}分${secs % 60}秒`;
  const h = Math.floor(secs / 3600);
  return `${h}小时${Math.floor((secs % 3600) / 60)}分`;
}
