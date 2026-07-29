use reqwest::Client;
use scraper::{Html, Selector};
use std::error::Error;

#[derive(Debug, Clone)]
pub struct MangaData {
    pub id: String,
    pub title: String,
    pub cover_url: String,
    pub description: String,
    pub status: String,
    pub manga_type: String,
    pub year: String,
}

#[derive(Debug, Clone)]
pub struct ChapterData {
    pub id: String,
    pub title: String,
}

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct MangapillClient {
    client: Client,
    cache: Arc<RwLock<HashMap<String, String>>>,
}

impl MangapillClient {
    pub fn new() -> Self {
        let config = crate::config::KomicalConfig::load();
        let timeout = std::time::Duration::from_secs(config.network_timeout_secs);
        let client = Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
            .connect_timeout(timeout)
            .timeout(timeout)
            .gzip(true)
            .brotli(true)
            .pool_idle_timeout(None)
            .pool_max_idle_per_host(50)
            .tcp_keepalive(std::time::Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    async fn get_cached_html(&self, url: &str) -> Result<String, Box<dyn Error + Send + Sync>> {
        {
            let cache = self.cache.read().await;
            if let Some(cached) = cache.get(url) {
                return Ok(cached.clone());
            }
        }
        let html = self.client.get(url).send().await?.text().await?;
        let mut cache = self.cache.write().await;
        cache.insert(url.to_string(), html.clone());
        Ok(html)
    }

    pub async fn search_manga(
        &self,
        query: &str,
        filter: &str,
    ) -> Result<Vec<MangaData>, Box<dyn Error + Send + Sync>> {
        let genre_param = if !filter.starts_with("Any") {
            format!("&genre={}", filter.to_lowercase())
        } else {
            "".to_string()
        };
        let url = format!(
            "https://mangapill.com/search?q={}{}",
            urlencoding::encode(query),
            genre_param
        );
        let html = self.get_cached_html(&url).await?;
        let document = Html::parse_document(&html);

        let card_sel = Selector::parse("div.my-3.grid > div").unwrap();
        let link_sel = Selector::parse("a").unwrap();
        let img_sel = Selector::parse("img").unwrap();
        let title_sel = Selector::parse("div.mt-3.font-black").unwrap();

        let mut results = Vec::new();

        for card in document.select(&card_sel) {
            if let Some(link) = card.select(&link_sel).next() {
                if let Some(href) = link.value().attr("href") {
                    if href.starts_with("/manga/") {
                        let id = href.replace("/manga/", "");

                        let cover_url = card
                            .select(&img_sel)
                            .next()
                            .and_then(|img| img.value().attr("data-src"))
                            .unwrap_or("")
                            .to_string();

                        let title = card
                            .select(&title_sel)
                            .next()
                            .map(|t| t.text().collect::<String>())
                            .unwrap_or_else(|| "Unknown".to_string());

                        results.push(MangaData {
                            id,
                            title,
                            cover_url,
                            description: "Loading...".to_string(),
                            status: "Unknown".to_string(),
                            manga_type: "Unknown".to_string(),
                            year: "Unknown".to_string(),
                        });
                    }
                }
            }
        }
        Ok(results)
    }

    pub async fn get_latest_manga(&self) -> Result<Vec<MangaData>, Box<dyn Error + Send + Sync>> {
        let url = "https://mangapill.com/";
        let html = self.get_cached_html(url).await?;
        let document = Html::parse_document(&html);

        let card_sel = Selector::parse("div.rounded").unwrap();
        let manga_link_sel = Selector::parse("a[href^=\"/manga/\"]").unwrap();
        let img_sel = Selector::parse("img").unwrap();

        let mut results = Vec::new();

        for card in document.select(&card_sel) {
            if let Some(link) = card.select(&manga_link_sel).next() {
                if let Some(href) = link.value().attr("href") {
                    let id = href.replace("/manga/", "");
                    let title = link.text().collect::<String>().trim().to_string();
                    let cover_url = card
                        .select(&img_sel)
                        .next()
                        .and_then(|img| img.value().attr("data-src"))
                        .unwrap_or("")
                        .to_string();

                    if !id.is_empty() && !title.is_empty() {
                        results.push(MangaData {
                            id,
                            title,
                            cover_url,
                            description: "Latest Update".to_string(),
                            status: "Unknown".to_string(),
                            manga_type: "Unknown".to_string(),
                            year: "Unknown".to_string(),
                        });
                    }
                }
            }
        }
        Ok(results)
    }

    pub async fn get_manga(
        &self,
        manga_id: &str,
    ) -> Result<(MangaData, Vec<ChapterData>), Box<dyn Error + Send + Sync>> {
        let url = format!("https://mangapill.com/manga/{}", manga_id);
        let html = self.client.get(&url).send().await?.text().await?;
        let document = Html::parse_document(&html);

        let title_sel = Selector::parse("h1").unwrap();
        let title = document
            .select(&title_sel)
            .next()
            .map(|t| t.text().collect::<String>())
            .unwrap_or_else(|| "Unknown".to_string());

        let img_sel = Selector::parse("img.object-cover").unwrap();
        let cover_url = document
            .select(&img_sel)
            .next()
            .and_then(|img| img.value().attr("data-src"))
            .unwrap_or("")
            .to_string();

        let desc_sel = Selector::parse("meta[name=\"description\"]").unwrap();
        let description = document
            .select(&desc_sel)
            .next()
            .and_then(|m| m.value().attr("content"))
            .unwrap_or("No description available.")
            .to_string();

        let mut status = "Unknown".to_string();
        let mut manga_type = "Unknown".to_string();
        let mut year = "Unknown".to_string();

        if let Some(status_idx) = html.find(">Status</label>") {
            if let Some(div_start) = html[status_idx..].find("<div>") {
                if let Some(div_end) = html[status_idx + div_start..].find("</div>") {
                    status = html[status_idx + div_start + 5..status_idx + div_start + div_end]
                        .trim()
                        .to_string();
                }
            }
        }

        if let Some(type_idx) = html.find(">Type</label>") {
            if let Some(div_start) = html[type_idx..].find("<div>") {
                if let Some(div_end) = html[type_idx + div_start..].find("</div>") {
                    manga_type = html[type_idx + div_start + 5..type_idx + div_start + div_end]
                        .trim()
                        .to_string();
                }
            }
        }

        if let Some(year_idx) = html.find(">Year</label>") {
            if let Some(div_start) = html[year_idx..].find("<div>") {
                if let Some(div_end) = html[year_idx + div_start..].find("</div>") {
                    year = html[year_idx + div_start + 5..year_idx + div_start + div_end]
                        .trim()
                        .to_string();
                }
            }
        }

        let list_sel = Selector::parse("div[data-filter-list] > a").unwrap();
        let mut results = Vec::new();
        for a in document.select(&list_sel) {
            if let Some(href) = a.value().attr("href") {
                if href.starts_with("/chapters/") {
                    let id = href.replace("/chapters/", "");
                    let chapter_title = a.text().collect::<String>().trim().to_string();
                    results.push(ChapterData {
                        id,
                        title: chapter_title,
                    });
                }
            }
        }

        Ok((
            MangaData {
                id: manga_id.to_string(),
                title,
                cover_url,
                description,
                status,
                manga_type,
                year,
            },
            results,
        ))
    }

    #[allow(dead_code)]
    pub async fn get_chapters(
        &self,
        manga_id: &str,
    ) -> Result<Vec<ChapterData>, Box<dyn Error + Send + Sync>> {
        let url = format!("https://mangapill.com/manga/{}", manga_id);
        let html = self.client.get(&url).send().await?.text().await?;
        let document = Html::parse_document(&html);

        let list_sel = Selector::parse("div[data-filter-list] > a").unwrap();

        let mut results = Vec::new();
        for a in document.select(&list_sel) {
            if let Some(href) = a.value().attr("href") {
                if href.starts_with("/chapters/") {
                    let id = href.replace("/chapters/", "");
                    let title = a.text().collect::<String>().trim().to_string();
                    results.push(ChapterData { id, title });
                }
            }
        }
        Ok(results)
    }

    pub async fn download_cover(
        &self,
        cover_url: &str,
    ) -> Result<Vec<u8>, Box<dyn Error + Send + Sync>> {
        let mut delay = 500u64;
        for _attempt in 0..3 {
            if let Ok(res) = self
                .client
                .get(cover_url)
                .header("Referer", "https://mangapill.com/")
                .send()
                .await
            {
                if let Ok(bytes) = res.bytes().await {
                    return Ok(bytes.to_vec());
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
            delay *= 2; // exponential backoff: 500 → 1000 → 2000
        }
        Err("Failed to download cover after 3 retries".into())
    }

    pub async fn get_chapter_pages(
        &self,
        chapter_id: &str,
    ) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        let url = format!("https://mangapill.com/chapters/{}", chapter_id);
        let html = self.client.get(&url).send().await?.text().await?;
        let document = Html::parse_document(&html);

        let img_sel = Selector::parse("img.js-page").unwrap();

        let mut urls = Vec::new();
        for img in document.select(&img_sel) {
            if let Some(src) = img.value().attr("data-src") {
                urls.push(src.to_string());
            }
        }
        Ok(urls)
    }

    pub async fn download_page(&self, url: &str) -> Result<Vec<u8>, Box<dyn Error + Send + Sync>> {
        let mut delay = 500u64;
        for _attempt in 0..3 {
            if let Ok(res) = self
                .client
                .get(url)
                .header("Referer", "https://mangapill.com/")
                .send()
                .await
            {
                if let Ok(bytes) = res.bytes().await {
                    return Ok(bytes.to_vec());
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
            delay *= 2; // exponential backoff: 500 → 1000 → 2000
        }
        Err("Failed to download page after 3 retries".into())
    }
}
