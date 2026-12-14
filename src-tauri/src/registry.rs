//! Ollama registry（OCI/Docker v2 协议）客户端。
//!
//! registry.ollama.ai 遵循标准 OCI Distribution Spec：
//! - `GET /v2/{ns}/{model}/manifests/{tag}` 拉清单（需 Accept 头）
//! - `GET /v2/{ns}/{model}/blobs/{digest}` 下载层，服务端 307 跳 Cloudflare R2，
//!   Range 请求实测返回 206，支持断点续传。

use serde::{Deserialize, Serialize};

pub const REGISTRY_URL: &str = "https://registry.ollama.ai";
pub const ACCEPT_MANIFEST: &str = "application/vnd.docker.distribution.manifest.v2+json";

/// manifest 中的单个条目（config 或 layer）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    #[serde(rename = "mediaType")]
    pub media_type: String,
    /// 形如 "sha256:3e4cb1..."，奇数长度 hex
    pub digest: String,
    pub size: u64,
}

/// OCI manifest。cloud-only 模型的 layers 为空数组。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub config: Layer,
    pub layers: Vec<Layer>,
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
}

impl Manifest {
    /// 全部内容的字节总数（含 config）
    pub fn total_size(&self) -> u64 {
        self.layers.iter().map(|l| l.size).sum::<u64>() + self.config.size
    }

    /// layers 为空说明是仅云端运行的模型，没有可下载的本地权重
    pub fn is_cloud_only(&self) -> bool {
        self.layers.is_empty()
    }

    /// GGUF 权重层
    pub fn model_layer(&self) -> Option<&Layer> {
        self.layers
            .iter()
            .find(|l| l.media_type.ends_with("image.model"))
    }
}

fn client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let c = CLIENT.get_or_init(|| {
        let mut builder = reqwest::Client::builder()
            // blob 会 307 跳 R2，跟随重定向；reqwest 跨主机跳转保留 Range 头
            .redirect(reqwest::redirect::Policy::limited(10))
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(30))
            .user_agent(crate::scraper::USER_AGENT);
        if let Some(proxy) = crate::settings::load().proxy {
            builder = builder.proxy(reqwest::Proxy::all(&proxy).expect("代理地址无效"));
        }
        builder.build().expect("HTTP 客户端构建不应失败")
    });
    Ok(c)
}

pub fn manifest_url(namespace: &str, name: &str, tag: &str) -> String {
    format!("{REGISTRY_URL}/v2/{namespace}/{name}/manifests/{tag}")
}

pub fn blob_url(namespace: &str, name: &str, digest: &str) -> String {
    format!("{REGISTRY_URL}/v2/{namespace}/{name}/blobs/{digest}")
}

/// 拉取 manifest（返回解析结果与原始 JSON，原始串用于落盘 ollama 布局）
pub async fn fetch_manifest(
    namespace: &str,
    name: &str,
    tag: &str,
) -> Result<(Manifest, String), String> {
    let resp = client()?
        .get(manifest_url(namespace, name, tag))
        .header(reqwest::header::ACCEPT, ACCEPT_MANIFEST)
        .send()
        .await
        .map_err(|e| format!("请求 manifest 失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("manifest 请求返回 HTTP {}", resp.status()));
    }
    let raw = resp
        .text()
        .await
        .map_err(|e| format!("读取 manifest 响应失败: {e}"))?;
    let manifest: Manifest =
        serde_json::from_str(&raw).map_err(|e| format!("解析 manifest 失败: {e}"))?;
    Ok((manifest, raw))
}

/// digest "sha256:hex" → ollama blob 文件名 "sha256-hex"
pub fn digest_to_filename(digest: &str) -> String {
    digest.replace(':', "-")
}
