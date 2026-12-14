//! 本地已下载模型的管理：列表 / 空间统计 / 删除（含无引用 blob 清理）/
//! 一键导入本机 Ollama（拷贝 manifests + 缺失的 blobs）。
//!
//! ollama 模式按 `base/models/manifests/registry.ollama.ai/{ns}/{name}/{tag}` 扫描，
//! gguf 模式按 `base/gguf/*.gguf` 扫描。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::registry::Manifest;

/// 前端可见的本地模型条目
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalModel {
    pub namespace: String,
    pub name: String,
    pub tag: String,
    /// "ollama" | "gguf"
    pub mode: String,
    /// manifest 汇总大小（gguf 为文件大小）
    pub total_size: u64,
    /// ollama 模式：blobs 是否齐全（gguf 恒 true）
    pub blobs_present: bool,
    /// 文件修改时间（毫秒）
    pub updated_at: u64,
}

fn ms_from_mtime(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn manifests_root(base: &Path) -> PathBuf {
    base.join("models").join("manifests").join("registry.ollama.ai")
}

/// 扫描全部已下载模型（ollama 布局 + gguf 导出）
pub fn list_local_models(base: &Path) -> Vec<LocalModel> {
    let mut out = Vec::new();
    let blobs_dir = base.join("models").join("blobs");

    // ollama 布局：manifests/registry.ollama.ai/{ns}/{name}/{tag}
    let root = manifests_root(base);
    if let Ok(ns_iter) = std::fs::read_dir(&root) {
        for ns_entry in ns_iter.flatten() {
            let ns = ns_entry.file_name().to_string_lossy().to_string();
            let Ok(name_iter) = std::fs::read_dir(ns_entry.path()) else {
                continue;
            };
            for name_entry in name_iter.flatten() {
                let name = name_entry.file_name().to_string_lossy().to_string();
                let Ok(tag_iter) = std::fs::read_dir(name_entry.path()) else {
                    continue;
                };
                for tag_entry in tag_iter.flatten() {
                    let path = tag_entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let tag = tag_entry.file_name().to_string_lossy().to_string();
                    let Ok(raw) = std::fs::read_to_string(&path) else {
                        continue;
                    };
                    let Ok(manifest) = serde_json::from_str::<Manifest>(&raw) else {
                        continue;
                    };
                    // 校验 blobs 齐全：每个 digest 对应文件存在且大小一致
                    let mut present = true;
                    let mut digests = vec![&manifest.config];
                    digests.extend(manifest.layers.iter().collect::<Vec<_>>());
                    for layer in digests {
                        let blob = blobs_dir.join(crate::registry::digest_to_filename(
                            &layer.digest,
                        ));
                        if !matches!(
                            std::fs::metadata(&blob).map(|m| m.len() == layer.size),
                            Ok(true)
                        ) {
                            present = false;
                            break;
                        }
                    }
                    let meta = tag_entry.metadata().ok();
                    out.push(LocalModel {
                        namespace: ns.clone(),
                        name: name.clone(),
                        tag,
                        mode: "ollama".into(),
                        total_size: manifest.total_size(),
                        blobs_present: present,
                        updated_at: meta.as_ref().map(ms_from_mtime).unwrap_or(0),
                    });
                }
            }
        }
    }

    // gguf 导出：gguf/{name}_{tag}.gguf
    let gguf_dir = base.join("gguf");
    if let Ok(iter) = std::fs::read_dir(&gguf_dir) {
        for entry in iter.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("gguf") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            // 文件名 {name}_{tag}.gguf → 还原 name 与 tag
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let Some((name, tag)) = stem.split_once('_') else {
                continue;
            };
            out.push(LocalModel {
                namespace: "library".into(),
                name: name.to_string(),
                tag: tag.replace('_', ":"),
                mode: "gguf".into(),
                total_size: meta.len(),
                blobs_present: true,
                updated_at: ms_from_mtime(&meta),
            });
        }
    }

    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    out
}

/// 目标 manifest 的 blob 文件列表（config + layers 的文件名）
fn manifest_blob_files(manifest: &Manifest) -> Vec<String> {
    let mut v = vec![crate::registry::digest_to_filename(&manifest.config.digest)];
    for l in &manifest.layers {
        v.push(crate::registry::digest_to_filename(&l.digest));
    }
    v
}

/// 删除一个 ollama 模型：删 manifest 文件 + 仅被它引用的 blobs
/// （其他 manifest 仍引用的共享层保留）。
pub fn delete_local_model(
    base: &Path,
    namespace: &str,
    name: &str,
    tag: &str,
) -> Result<(), String> {
    let manifest_path = manifests_root(base)
        .join(namespace)
        .join(name)
        .join(tag);
    if !manifest_path.is_file() {
        return Err(format!("模型清单不存在: {namespace}/{name}:{tag}"));
    }
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("读取 manifest 失败: {e}"))?;
    let manifest: Manifest =
        serde_json::from_str(&raw).map_err(|e| format!("解析 manifest 失败: {e}"))?;
    let targets: HashSet<String> = manifest_blob_files(&manifest).into_iter().collect();

    // 其余 manifest 引用的 blob 集合（共享层不能删）
    let mut still_referenced: HashSet<String> = HashSet::new();
    if let Ok(ns_iter) = std::fs::read_dir(manifests_root(base)) {
        for ns_entry in ns_iter.flatten() {
            let Ok(name_iter) = std::fs::read_dir(ns_entry.path()) else {
                continue;
            };
            for name_entry in name_iter.flatten() {
                let Ok(tag_iter) = std::fs::read_dir(name_entry.path()) else {
                    continue;
                };
                for tag_entry in tag_iter.flatten() {
                    // 跳过即将删除的目标 manifest 自己
                    if tag_entry.path() == manifest_path {
                        continue;
                    }
                    if let Ok(other_raw) = std::fs::read_to_string(tag_entry.path()) {
                        if let Ok(m) = serde_json::from_str::<Manifest>(&other_raw) {
                            for f in manifest_blob_files(&m) {
                                still_referenced.insert(f);
                            }
                        }
                    }
                }
            }
        }
    }

    // 删 manifest 文件与空目录
    std::fs::remove_file(&manifest_path).map_err(|e| format!("删除 manifest 失败: {e}"))?;
    if let Some(parent) = manifest_path.parent() {
        // 逐级清理空目录（tag → name → ns）
        let mut dir = parent.to_path_buf();
        for _ in 0..3 {
            if std::fs::remove_dir(&dir).is_err() {
                break;
            }
            dir = dir.parent().map(Path::to_path_buf).unwrap_or(dir);
        }
    }

    // 删无引用的 blobs
    let blobs_dir = base.join("models").join("blobs");
    for blob in targets.difference(&still_referenced) {
        let _ = std::fs::remove_file(blobs_dir.join(blob));
    }
    Ok(())
}

pub fn delete_gguf_model(base: &Path, name: &str, tag: &str) -> Result<(), String> {
    let path = base
        .join("gguf")
        .join(format!("{}_{}.gguf", name, tag.replace(':', "_")));
    if !path.is_file() {
        return Err(format!("GGUF 文件不存在: {}", path.display()));
    }
    std::fs::remove_file(&path).map_err(|e| format!("删除失败: {e}"))
}

/// 导入结果统计
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    /// 导入的模型数量
    pub models: usize,
    /// 新拷贝的 blob 数
    pub copied_blobs: usize,
    /// 目标已存在而跳过的 blob 数
    pub skipped_blobs: usize,
    /// 实际拷贝的字节数
    pub copied_bytes: u64,
}

fn ollama_models_dir() -> Result<PathBuf, String> {
    let home = std::env::var("USERPROFILE").map_err(|_| "无法定位用户目录".to_string())?;
    let dir = Path::new(&home).join(".ollama").join("models");
    if !dir.is_dir() {
        return Err(format!(
            "未检测到本机 Ollama 模型目录（{} 不存在）",
            dir.display()
        ));
    }
    Ok(dir)
}

/// 把 ollama 模式模型导入本机 Ollama（manifest + 缺失 blobs 拷贝）。
/// `None` 参数表示导入全部。gguf 模式请手动在 Ollama 中 `ollama create`。
pub fn import_to_ollama(
    base: &Path,
    namespace: Option<&str>,
    name: Option<&str>,
    tag: Option<&str>,
) -> Result<ImportResult, String> {
    let dst_root = ollama_models_dir()?;
    let dst_blobs = dst_root.join("blobs");
    std::fs::create_dir_all(&dst_blobs).map_err(|e| format!("创建目录失败: {e}"))?;

    // 收集待导入的 manifest 路径
    let mut sources: Vec<PathBuf> = Vec::new();
    let root = manifests_root(base);
    if let (Some(ns), Some(nm), Some(tg)) = (namespace, name, tag) {
        let p = root.join(ns).join(nm).join(tg);
        if !p.is_file() {
            return Err(format!("模型清单不存在: {ns}/{nm}:{tg}"));
        }
        sources.push(p);
    } else {
        if let Ok(ns_iter) = std::fs::read_dir(&root) {
            for ns_entry in ns_iter.flatten() {
                let Ok(name_iter) = std::fs::read_dir(ns_entry.path()) else {
                    continue;
                };
                for name_entry in name_iter.flatten() {
                    let Ok(tag_iter) = std::fs::read_dir(name_entry.path()) else {
                        continue;
                    };
                    for tag_entry in tag_iter.flatten() {
                        if tag_entry.path().is_file() {
                            sources.push(tag_entry.path());
                        }
                    }
                }
            }
        }
    }

    let mut result = ImportResult {
        models: 0,
        copied_blobs: 0,
        skipped_blobs: 0,
        copied_bytes: 0,
    };
    let src_blobs = base.join("models").join("blobs");

    for src_manifest in &sources {
        let raw = std::fs::read_to_string(src_manifest)
            .map_err(|e| format!("读取 manifest 失败: {e}"))?;
        let manifest: Manifest =
            serde_json::from_str(&raw).map_err(|e| format!("解析 manifest 失败: {e}"))?;

        // 相对路径（manifests/registry.ollama.ai/{ns}/{name}/{tag}）
        let rel = src_manifest
            .strip_prefix(&root)
            .map_err(|e| format!("路径解析失败: {e}"))?;
        let dst_manifest = dst_root.join(rel);
        if let Some(parent) = dst_manifest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
        }

        // 拷贝缺失的 blobs
        for blob_file in manifest_blob_files(&manifest) {
            let dst_blob = dst_blobs.join(&blob_file);
            if dst_blob.is_file() {
                result.skipped_blobs += 1;
                continue;
            }
            let src_blob = src_blobs.join(&blob_file);
            let size = std::fs::copy(&src_blob, &dst_blob)
                .map_err(|e| format!("拷贝 blob 失败（{}）: {e}", blob_file))?;
            result.copied_blobs += 1;
            result.copied_bytes += size;
        }

        std::fs::write(&dst_manifest, raw).map_err(|e| format!("写入 manifest 失败: {e}"))?;
        result.models += 1;
    }

    if result.models == 0 {
        return Err("没有可导入的 Ollama 布局模型".into());
    }
    Ok(result)
}
