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
    pub genres: Vec<String>,
}

pub const GENRES: &[&str] = &[
    "Action",
    "Adventure",
    "Cars",
    "Comedy",
    "Dementia",
    "Demons",
    "Doujinshi",
    "Drama",
    "Ecchi",
    "Fantasy",
    "Game",
    "Gender Bender",
    "Harem",
    "Historical",
    "Horror",
    "Isekai",
    "Josei",
    "Kids",
    "Magic",
    "Martial Arts",
    "Mecha",
    "Military",
    "Music",
    "Mystery",
    "Parody",
    "Police",
    "Psychological",
    "Romance",
    "Samurai",
    "School",
    "Sci-Fi",
    "Seinen",
    "Shoujo",
    "Shoujo Ai",
    "Shounen",
    "Shounen Ai",
    "Slice of Life",
    "Space",
    "Sports",
    "Super Power",
    "Supernatural",
    "Thriller",
    "Tragedy",
    "Vampire",
    "Yaoi",
    "Yuri",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchRequest {
    pub query: String,
    pub genres: Vec<String>,
    pub status: String,
    pub manga_type: String,
    pub year_from: Option<u16>,
    pub year_to: Option<u16>,
    pub page: usize,
}

impl SearchRequest {
    pub fn url(&self) -> String {
        let mut url = format!(
            "https://mangapill.com/search?q={}",
            urlencoding::encode(&self.query)
        );
        for genre in &self.genres {
            url.push_str("&genre=");
            url.push_str(&urlencoding::encode(genre));
        }
        if !self.status.is_empty() {
            url.push_str("&status=");
            url.push_str(&urlencoding::encode(&self.status));
        }
        if !self.manga_type.is_empty() {
            url.push_str("&type=");
            url.push_str(&urlencoding::encode(&self.manga_type));
        }
        url.push_str(&format!("&page={}", self.page.max(1)));
        url
    }
}

#[derive(Debug, Clone)]
pub struct SearchPage {
    pub results: Vec<MangaData>,
    pub page: usize,
    pub has_next: bool,
    pub request: SearchRequest,
}

#[derive(Debug, Clone)]
pub struct ChapterData {
    pub id: String,
    pub title: String,
}

#[derive(Clone)]
pub struct MangapillClient {
    client: Client,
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
        Self { client }
    }

    pub async fn search_manga(
        &self,
        request: &SearchRequest,
    ) -> Result<SearchPage, Box<dyn Error + Send + Sync>> {
        let url = request.url();
        let html = self.client.get(&url).send().await?.text().await?;
        let document = Html::parse_document(&html);

        let card_sel = Selector::parse("div.my-3.grid > div").unwrap();
        let link_sel = Selector::parse("a").unwrap();
        let img_sel = Selector::parse("img").unwrap();
        let title_sel = Selector::parse("div.mt-3.font-black").unwrap();
        let badge_group_sel = Selector::parse("div.flex.flex-wrap.gap-1.mt-1").unwrap();
        let badge_sel = Selector::parse(":scope > div").unwrap();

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

                        let groups: Vec<Vec<String>> = card
                            .select(&badge_group_sel)
                            .map(|group| {
                                group
                                    .select(&badge_sel)
                                    .map(|badge| {
                                        badge.text().collect::<String>().trim().to_string()
                                    })
                                    .filter(|badge| !badge.is_empty())
                                    .collect()
                            })
                            .collect();
                        let metadata = groups.first();
                        let year = metadata
                            .and_then(|items| items.get(1))
                            .cloned()
                            .unwrap_or_default();
                        if let Ok(year_number) = year.parse::<u16>() {
                            if request.year_from.is_some_and(|from| year_number < from)
                                || request.year_to.is_some_and(|to| year_number > to)
                            {
                                continue;
                            }
                        } else if request.year_from.is_some() || request.year_to.is_some() {
                            continue;
                        }

                        results.push(MangaData {
                            id,
                            title,
                            cover_url,
                            description: "Loading...".to_string(),
                            status: metadata
                                .and_then(|items| items.get(2))
                                .cloned()
                                .unwrap_or_default(),
                            manga_type: metadata
                                .and_then(|items| items.first())
                                .cloned()
                                .unwrap_or_default(),
                            year,
                            genres: groups.get(1).cloned().unwrap_or_default(),
                        });
                    }
                }
            }
        }
        let has_next = document
            .select(&Selector::parse("a[href*='page=']").unwrap())
            .any(|link| link.text().collect::<String>().trim() == "Next");
        Ok(SearchPage {
            results,
            page: request.page.max(1),
            has_next,
            request: request.clone(),
        })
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
                genres: Vec::new(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_url_keeps_multiple_genres_and_page() {
        let request = SearchRequest {
            query: "one piece".into(),
            genres: vec!["Action".into(), "Slice of Life".into()],
            status: "publishing".into(),
            page: 3,
            ..Default::default()
        };
        assert_eq!(
            request.url(),
            "https://mangapill.com/search?q=one%20piece&genre=Action&genre=Slice%20of%20Life&status=publishing&page=3"
        );
    }

    #[test]
    fn search_metadata_selector_reads_direct_badges() {
        let html = Html::parse_fragment(
            "<div class='flex flex-wrap gap-1 mt-1'><div>Manga</div><div>2024</div><div>Publishing</div></div>",
        );
        let group = Selector::parse("div.flex.flex-wrap.gap-1.mt-1").unwrap();
        let badge = Selector::parse(":scope > div").unwrap();
        let labels: Vec<_> = html
            .select(&group)
            .next()
            .unwrap()
            .select(&badge)
            .map(|node| node.text().collect::<String>())
            .collect();
        assert_eq!(labels, ["Manga", "2024", "Publishing"]);
    }
}
