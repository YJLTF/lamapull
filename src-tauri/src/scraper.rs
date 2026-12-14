//! ollama.com 页面抓取与解析（模型列表 / 搜索 / 详情 / tags）。
//!
//! ollama.com 没有公开的搜索 JSON API，但页面是服务端渲染的 HTML，
//! 结构规整可解析。若站点改版，只需调整本模块中的选择器。

use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde::Serialize;

const BASE_URL: &str = "https://ollama.com";
pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) LamaPull/0.1";
const TIMEOUT: Duration = Duration::from_secs(30);

/// 搜索结果 / 官方模型列表中的模型摘要
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSummary {
    /// 命名空间：官方模型为 library，社区模型为作者名
    pub namespace: String,
    /// 模型名，如 qwen3
    pub name: String,
    pub description: String,
    /// 拉取量展示串，如 "8.9M"
    pub pulls: Option<String>,
    /// 可用 tag 数量
    pub tags: Option<u32>,
    /// 能力标签：tools / thinking / vision / embedding ...
    pub capabilities: Vec<String>,
    /// 参数量变体：0.6b / 4b / 27b ...
    pub variants: Vec<String>,
    /// 更新时间相对串，如 "1w"
    pub updated_ago: Option<String>,
}

/// 模型的单个 tag（版本）
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    /// 完整 tag 名，如 qwen3:latest
    pub tag: String,
    /// 体积展示串，如 "5.2GB"
    pub size: String,
    /// 上下文窗口，如 "40K"
    pub context: Option<String>,
    /// 输入类型，如 "Text"
    pub input: Option<String>,
    pub updated_ago: Option<String>,
}

/// 模型详情（含全部 tag）
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDetail {
    pub namespace: String,
    pub name: String,
    pub description: String,
    pub capabilities: Vec<String>,
    pub variants: Vec<String>,
    pub tags: Vec<TagInfo>,
}

fn client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    // 构建参数为常量，失败只可能是平台级问题，直接 panic 由上层兜底
    let c = CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(15))
            .timeout(TIMEOUT)
            .build()
            .expect("HTTP 客户端构建不应失败")
    });
    Ok(c)
}

async fn fetch(url: &str) -> Result<String, String> {
    let resp = client()?
        .get(url)
        .send()
        .await
        .map_err(|e| format!("请求 {url} 失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("请求 {url} 返回 HTTP {}", resp.status()));
    }
    resp.text().await.map_err(|e| format!("读取响应失败: {e}"))
}

fn sel(expr: &str) -> Selector {
    Selector::parse(expr).expect("内置选择器语法正确")
}

fn text_of(el: ElementRef) -> String {
    el.text().collect::<String>().trim().to_string()
}

/// 解析搜索页 / library 页共用的模型列表。
/// 两种页面卡片样式略有差异，但都是 `ul[role=list] > li` + `a.group` 结构。
/// 拉取量 / 更新时间从卡片全文提取（`&nbsp;Pulls` 前的数值 span、
/// `Updated&nbsp;` 后的时间 span，无 title 属性，结构见正则）。
fn parse_model_list(html: &str) -> Vec<ModelSummary> {
    static PULLS_RE: OnceLock<Regex> = OnceLock::new();
    static UPDATED_RE: OnceLock<Regex> = OnceLock::new();
    static TAGS_RE: OnceLock<Regex> = OnceLock::new();
    let pulls_re = PULLS_RE.get_or_init(|| Regex::new(r"([\d.]+[KMB]?)\s*Pulls").unwrap());
    let updated_re = UPDATED_RE.get_or_init(|| {
        Regex::new(r"Updated\s*(\d+\s+\w+\s+ago)").unwrap()
    });
    let tags_re = TAGS_RE.get_or_init(|| Regex::new(r"(?i)(\d+)\s+tags").unwrap());

    let doc = Html::parse_document(html);
    let li_sel = sel("ul[role=list] > li");
    let link_sel = sel("a.group");
    let desc_sel = sel("p.line-clamp-2, p.max-w-lg");
    let cap_sel = sel("span[class*='bg-indigo-50']");
    let variant_sel = sel("span[class*='ddf4ff']");

    let mut models = Vec::new();
    for li in doc.select(&li_sel) {
        // 主链接的 href 即模型路径：/library/qwen3 或 /{作者}/{模型}
        let Some(link) = li.select(&link_sel).next() else {
            continue;
        };
        let Some(href) = link.value().attr("href") else {
            continue;
        };
        let path = href.trim_start_matches('/');
        let Some((namespace, name)) = path.split_once('/') else {
            continue;
        };
        if name.is_empty() {
            continue;
        }

        let description = li.select(&desc_sel).next().map(text_of).unwrap_or_default();
        let capabilities = li.select(&cap_sel).map(text_of).collect();
        let variants = li.select(&variant_sel).map(text_of).collect();

        // 卡片全文（&nbsp; 解码为 NBSP，\s 可匹配）
        let full_text = li.text().collect::<String>();
        let pulls = pulls_re
            .captures(&full_text)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());
        let updated_ago = updated_re
            .captures(&full_text)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());
        let tag_count = tags_re
            .captures(&full_text)
            .and_then(|c| c[1].parse::<u32>().ok());

        models.push(ModelSummary {
            namespace: namespace.to_string(),
            name: name.to_string(),
            description,
            pulls,
            tags: tag_count,
            capabilities,
            variants,
            updated_ago,
        });
    }
    models
}

/// 官方模型列表（用于首页"热门模型"）
pub async fn popular_models() -> Result<Vec<ModelSummary>, String> {
    let html = fetch(&format!("{BASE_URL}/library")).await?;
    let models = parse_model_list(&html);
    if models.is_empty() {
        return Err("页面解析结果为空，ollama.com 结构可能已改版".into());
    }
    Ok(models)
}

/// 关键词搜索
pub async fn search_models(query: &str) -> Result<Vec<ModelSummary>, String> {
    let url = reqwest::Url::parse_with_params(&format!("{BASE_URL}/search"), &[("q", query)])
        .map_err(|e| e.to_string())?;
    let html = fetch(url.as_str()).await?;
    Ok(parse_model_list(&html))
}

/// 解析 tags 页面的版本表格
fn parse_tag_list(html: &str) -> Vec<TagInfo> {
    static AGO_RE: OnceLock<Regex> = OnceLock::new();
    let ago_re = AGO_RE.get_or_init(|| {
        Regex::new(r"(\d+\s+(?:year|month|week|day|hour|minute|second)s?\s+ago)").unwrap()
    });

    let doc = Html::parse_document(html);
    let row_sel = sel("div.group.px-4.py-3");
    // 桌面版 tag 链接的文本干净；移动版 <a> 聚合了整行内容，仅作兜底
    let link_sel = sel("a[class*='group-hover:underline']");
    let fallback_sel = sel("a[href*=':']");
    let col_sel = sel("p.col-span-2");

    let mut tags = Vec::new();
    for row in doc.select(&row_sel) {
        let tag = row.select(&link_sel).next().map(text_of).or_else(|| {
            row.select(&fallback_sel).next().map(|a| {
                a.text()
                    .map(str::trim)
                    .find(|s| !s.is_empty())
                    .unwrap_or("")
                    .to_string()
            })
        });
        let Some(tag) = tag.filter(|t| !t.is_empty()) else {
            continue;
        };
        // 桌面版三列依次为：Size / Context / Input
        let cols: Vec<String> = row.select(&col_sel).map(text_of).collect();
        let size = cols.first().cloned().unwrap_or_default();
        let context = cols.get(1).filter(|s| !s.is_empty()).cloned();
        let input = cols.get(2).filter(|s| !s.is_empty()).cloned();
        let full_text = row.text().collect::<String>();
        let updated_ago = ago_re
            .captures(&full_text)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());

        tags.push(TagInfo {
            tag,
            size,
            context,
            input,
            updated_ago,
        });
    }
    tags
}

/// 解析详情页主体（描述 / 能力 / 变体）。纯同步函数：
/// `scraper::Html` 非 Send，不能跨 await 持有，须在所有网络请求完成后调用。
fn parse_detail_page(html: &str) -> (String, Vec<String>, Vec<String>) {
    let doc = Html::parse_document(html);
    let desc_sel = sel("meta[name='description']");
    let description = doc
        .select(&desc_sel)
        .next()
        .and_then(|e| e.value().attr("content"))
        .unwrap_or_default()
        .to_string();
    let capabilities = doc
        .select(&sel("span[class*='bg-indigo-50']"))
        .map(text_of)
        .collect();
    let variants = doc
        .select(&sel("span[class*='ddf4ff']"))
        .map(text_of)
        .collect();
    (description, capabilities, variants)
}

/// 模型详情（描述 + 能力 + 变体 + 全部 tag）
pub async fn model_detail(namespace: &str, name: &str) -> Result<ModelDetail, String> {
    let base = if namespace == "library" {
        format!("{BASE_URL}/library/{name}")
    } else {
        format!("{BASE_URL}/{namespace}/{name}")
    };

    // 先完成全部网络请求，再进行 HTML 解析（Html 非 Send）
    let html = fetch(&base).await?;
    let tags_html = fetch(&format!("{base}/tags")).await?;

    let (description, capabilities, variants) = parse_detail_page(&html);
    let tags = parse_tag_list(&tags_html);
    if tags.is_empty() {
        return Err("tag 列表解析结果为空，ollama.com 结构可能已改版".into());
    }

    Ok(ModelDetail {
        namespace: namespace.to_string(),
        name: name.to_string(),
        description,
        capabilities,
        variants,
        tags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_qwen3() {
        let models = tauri::async_runtime::block_on(search_models("qwen3")).expect("搜索请求失败");
        assert!(!models.is_empty(), "搜索结果为空");
        assert!(
            models.iter().any(|m| m.name.contains("qwen3")),
            "结果中应包含 qwen3 相关模型"
        );
    }

    /// 排序功能依赖 pulls / updated_ago，热门列表页必须能解析出来
    /// （搜索结果页不含这两项，为站点固有设计）
    #[test]
    fn test_popular_models_fields() {
        let models = tauri::async_runtime::block_on(popular_models()).expect("热门列表请求失败");
        assert!(!models.is_empty(), "热门列表为空");
        let with_pulls = models.iter().filter(|m| m.pulls.is_some()).count();
        let with_updated = models.iter().filter(|m| m.updated_ago.is_some()).count();
        assert!(
            with_pulls > models.len() / 2,
            "大部分热门模型应有拉取量（实际 {with_pulls}/{}）",
            models.len()
        );
        assert!(
            with_updated > models.len() / 2,
            "大部分热门模型应有更新时间（实际 {with_updated}/{}）",
            models.len()
        );
    }

    #[test]
    fn test_detail_qwen3() {
        let detail =
            tauri::async_runtime::block_on(model_detail("library", "qwen3")).expect("详情请求失败");
        assert!(!detail.tags.is_empty(), "qwen3 应有多个 tag");
        eprintln!(
            "解析到 {} 个 tag，前 5 个: {:?}",
            detail.tags.len(),
            detail
                .tags
                .iter()
                .take(5)
                .map(|t| (&t.tag, &t.size))
                .collect::<Vec<_>>()
        );
        assert!(detail.tags.iter().any(|t| t.tag.starts_with("qwen3:")));
        assert!(
            detail.tags.iter().all(|t| !t.size.is_empty()),
            "tag 应有体积"
        );
    }
}
