use crate::api::{ChapterData, GENRES, MangaData, SearchPage, SearchRequest};
use crate::config::KomicalConfig;
use crate::db::{Bookmark, MangaProfile, ReadingPosition};
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use tokio::sync::mpsc;

use ratatui::widgets::ListState;
use std::collections::HashMap;
use std::collections::HashSet;

pub const TAB_LATEST: usize = 0;
pub const TAB_LIBRARY: usize = 1;
pub const TAB_HISTORY: usize = 2;
pub const TAB_DISCOVER: usize = 3;
pub const TAB_SETTINGS: usize = 4;
pub const STATUSES: &[&str] = &[
    "Any",
    "publishing",
    "finished",
    "on hiatus",
    "discontinued",
    "not yet published",
];
pub const TYPES: &[&str] = &[
    "Any",
    "manga",
    "novel",
    "one-shot",
    "doujinshi",
    "manhua",
    "oel",
];
pub const YEAR_RANGES: &[(u16, u16)] = &[
    (2020, 2030),
    (2010, 2019),
    (2000, 2009),
    (1990, 1999),
    (0, 1989),
];

#[derive(Debug, Clone)]
pub struct LatestChapter {
    pub manga_id: String,
    pub manga_title: String,
    pub chapter_id: String,
    pub chapter_title: String,
    pub unread_count: usize,
    pub is_new: bool,
}

#[derive(Debug, Clone)]
pub struct LibrarySummary {
    pub manga_id: String,
    pub cover_url: String,
    pub unread_count: usize,
    pub latest_chapter_id: Option<String>,
    pub new_update: bool,
    pub year: String,
    pub status: String,
}

#[derive(PartialEq)]
pub enum CurrentScreen {
    Main,
    MangaDetails,
    Reader,
    Exiting,
}

#[derive(PartialEq)]
pub enum InputMode {
    Normal,
    Editing,
    MusicPath,
    Command,
    LocalSearch,
}

pub enum Action {
    Search(SearchRequest),
    RefreshBookmarkedChapters,
    RecordLatestSeen(Vec<(String, String)>),
    SavePosition(ReadingPosition),
    LoadPosition(String),
    ClearPosition(String),
    LoadPositions,
    SaveProfile(MangaProfile),
    LoadProfile(String),
    FetchLibraryCover(String, String),
    ExportLibrary,
    ImportLibrary,
    CleanupCache,
    ExportDiagnostics,
    FetchCover(String),             // cover_url
    ToggleBookmark(String, String), // id, title
    LoadBookmarks,
    LoadHistory,
    ToggleChapterRead(String, String, String, bool), // manga_id, manga_title, chapter_id, read_state
    ToggleChaptersRead(String, String, Vec<String>, bool), // manga_id, manga_title, chapter_ids, read_state
    LoadReadHistory(String),                               // manga_id
    PreloadNextChapter(String),                            // chapter_id
    PreloadNextChapterFull(String, String, String), // manga_title, chapter_title, chapter_id — downloads pages + images to cache
    DownloadChapter(String, String, String),        // manga_title, chapter_num, chapter_id
    LoadReader(String, String, String),             // manga_title, chapter_title, chapter_id
    InjectCachedReader(String, Vec<String>),        // chapter_id, urls
    PreloadPages(
        u64,
        Vec<(usize, String)>,
        std::sync::Arc<std::sync::atomic::AtomicBool>,
    ), // index, urls to download to temp files
    LoadMangaDetails(String),                       // manga_id from library
    DeleteDownload(String, String),                 // manga_title, chapter_title
    LoadDownloads,                                  // Scan local downloads folder
}

pub enum AudioCommand {
    Play(String),
    Toggle,
    Stop,
}

pub enum AppEvent {
    SearchResults(SearchPage),
    LatestChaptersLoaded(Vec<LatestChapter>),
    LatestRefreshFailed(String),
    LibrarySummariesLoaded(Vec<LibrarySummary>),
    PositionLoaded(String, Option<ReadingPosition>),
    PositionsLoaded(Vec<ReadingPosition>),
    SearchFailed(SearchRequest, String),
    ProfileLoaded(MangaProfile),
    LibraryCoverLoaded(String, Vec<u8>),
    CacheUsage(u64),
    ConfigLoaded(KomicalConfig),
    CoverDownloaded(Vec<u8>),
    BookmarksLoaded(Vec<Bookmark>),
    HistoryLoaded(Vec<Bookmark>),
    ChaptersLoaded(String, Vec<ChapterData>),
    ReadHistoryLoaded(String, HashSet<String>),
    ReadStateChanged,
    DownloadProgress(usize, usize),   // completed, total
    DownloadComplete(String, String), // manga_title, chapter_title
    DownloadError(String),
    PopupMessage(String),
    ReaderPagesLoaded(String, Vec<String>), // chapter_id, urls
    DownloadsLoaded(Vec<String>),           // list of downloaded paths
    PagePreloaded(u64, usize, String, String), // generation, index, remote url, local path
    PageImageLoaded(u64, usize, image::DynamicImage),
    PageFailed(u64, usize, String),
    MangaDetailsLoaded(MangaData),
    MangaDetailsFailed(String, String),
    NextChapterPreloaded(String, Vec<String>), // chapter_id, urls
    NextChapterFullyPreloaded(
        String,
        String,
        Vec<String>,
        Vec<Option<image::DynamicImage>>,
    ), // chapter_id, chapter_title, local_paths, decoded images
    Tick,
}

pub struct App {
    pub current_screen: CurrentScreen,
    pub input_mode: InputMode,
    pub search_query: String,
    pub active_pane: u8,
    pub search_results: Vec<MangaData>,
    pub search_request: SearchRequest,
    pub search_has_next: bool,
    pub last_loaded_search_page: usize,
    pub latest_chapters: Vec<LatestChapter>,
    pub latest_list_state: ListState,
    pub latest_refreshing: bool,
    pub library_covers: HashMap<String, StatefulProtocol>,
    pub library_grid: bool,
    pub library_sort: usize,
    pub library_profiles: HashMap<String, MangaProfile>,
    pub library_summaries: HashMap<String, LibrarySummary>,
    pub current_profile: MangaProfile,
    pub profile_edit_field: Option<String>,
    pub profile_edit_value: String,
    pub pending_position: Option<ReadingPosition>,
    pub continue_positions: Vec<ReadingPosition>,
    pub pending_chapter_id: Option<String>,
    pub auto_open_manga_id: Option<String>,
    pub resume_after_load: Option<ReadingPosition>,
    pub cache_usage_bytes: u64,
    pub last_input_tick: u64,
    pub thumbnail_open: bool,
    pub chapter_end_open: bool,
    pub local_search: String,
    pub only_unread: bool,
    pub only_downloaded: bool,
    pub bookmarks: Vec<Bookmark>,
    pub is_searching: bool,
    pub search_started_tick: u64,
    pub action_tx: mpsc::Sender<Action>,
    pub image_state: Option<StatefulProtocol>,
    pub cover_width: Option<u32>,
    pub cover_height: Option<u32>,
    pub picker: Picker,
    pub search_list_state: ListState,
    pub library_list_state: ListState,

    // Manga Details state
    pub selected_manga: Option<MangaData>,
    pub chapters: Vec<ChapterData>,
    pub chapter_list_state: ListState,
    pub read_chapters: HashSet<String>,
    pub downloaded_chapters: HashSet<String>,
    pub download_status: Option<String>,
    pub visual_selection_start: Option<usize>,

    // Downloads Tab State
    pub downloads_list_state: ListState,
    pub downloaded_files: Vec<String>,

    // Reader state
    pub reader_pages: Vec<String>,
    pub original_page_urls: Vec<String>,
    pub current_page: usize,
    pub reader_loading: bool,
    pub reader_images: Vec<Option<image::DynamicImage>>,
    pub reader_thumbnails: Vec<Option<StatefulProtocol>>,
    pub requested_pages: HashSet<usize>,
    pub reader_generation: u64,
    pub page_error: Option<usize>,
    pub reader_scroll_y: u32,
    pub reader_zoom: f32,
    pub popup_message: Option<String>,
    pub popup_timeout: Option<u64>,
    pub preload_cancel_token: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub main_tab: usize,
    pub base_path: String,
    pub config: KomicalConfig,
    pub tick_count: u64,
    pub processed_image_cache: Option<(u16, u16, u32, f32, String, bool, StatefulProtocol)>,

    pub zen_mode: bool,
    pub night_mode: bool,
    pub offline_mode: bool,
    pub glitch_mode: bool,
    pub total_chapters_read: u32,
    pub history: Vec<Bookmark>,
    pub history_list_state: ratatui::widgets::ListState,
    pub music_input_open: bool,
    pub music_input_value: String,
    pub filter_list_state: ratatui::widgets::ListState,
    pub pending_manga_id: Option<String>,
    pub audio_tx: Option<std::sync::mpsc::Sender<AudioCommand>>,
    pub is_music_playing: bool,
    pub command_input: String,
    pub next_chapter_cache: Option<(String, Vec<String>)>,
    pub download_queue: std::collections::VecDeque<(String, String, String)>, // (manga_title, chapter_num, chapter_id)
    pub is_downloading: bool,
    // Next-chapter auto-loading state
    pub next_chapter_images: Option<(
        String,
        String,
        Vec<String>,
        Vec<Option<image::DynamicImage>>,
    )>, // (chapter_id, chapter_title, local_paths, images)
    pub next_chapter_preloading: bool,
    pub prefetch_triggered: bool,
    pub reader_chapter_title: Option<String>,
    pub reader_manga_title: Option<String>,
}

impl App {
    pub fn apply_search_page(&mut self, page: SearchPage) {
        if page.request != self.search_request {
            return;
        }
        let mut results = page.results;
        if self.only_unread {
            results.retain(|manga| {
                self.library_summaries
                    .get(&manga.id)
                    .is_some_and(|summary| summary.unread_count > 0)
            });
        }
        if self.only_downloaded {
            results.retain(|manga| {
                self.downloaded_files
                    .iter()
                    .any(|file| file.starts_with(&format!("{} - ", manga.title)))
            });
        }
        self.search_results = results;
        self.search_request.page = page.page;
        self.last_loaded_search_page = page.page;
        self.search_has_next = page.has_next;
        self.is_searching = false;
        self.search_list_state
            .select(if self.search_results.is_empty() {
                None
            } else {
                Some(0)
            });
    }
    pub fn fuzzy_match(haystack: &str, query: &str) -> bool {
        let mut chars = haystack.chars().flat_map(char::to_lowercase);
        query
            .chars()
            .flat_map(char::to_lowercase)
            .all(|needle| chars.by_ref().any(|c| c == needle))
    }

    pub fn visible_bookmark_indices(&self) -> Vec<usize> {
        let mut indices: Vec<_> = self
            .bookmarks
            .iter()
            .enumerate()
            .filter(|(_, bookmark)| {
                let profile = self.library_profiles.get(&bookmark.manga_id);
                Self::fuzzy_match(
                    &format!(
                        "{} {} {}",
                        bookmark.title,
                        profile.map_or("", |p| p.tags.as_str()),
                        profile.map_or("", |p| p.collection.as_str())
                    ),
                    &self.local_search,
                ) && (!self.only_unread
                    || self
                        .library_summaries
                        .get(&bookmark.manga_id)
                        .is_some_and(|s| s.unread_count > 0))
                    && (!self.only_downloaded
                        || self
                            .downloaded_files
                            .iter()
                            .any(|file| file.starts_with(&format!("{} - ", bookmark.title))))
            })
            .map(|(index, _)| index)
            .collect();
        match self.library_sort {
            0 => indices.sort_by_key(|index| {
                self.history
                    .iter()
                    .position(|item| item.manga_id == self.bookmarks[*index].manga_id)
                    .unwrap_or(usize::MAX)
            }),
            1 => indices.sort_by_key(|index| {
                std::cmp::Reverse(
                    self.library_summaries
                        .get(&self.bookmarks[*index].manga_id)
                        .is_some_and(|s| s.new_update),
                )
            }),
            2 => indices.sort_by_key(|index| self.bookmarks[*index].title.to_lowercase()),
            3 => indices.sort_by_key(|index| {
                std::cmp::Reverse(
                    self.library_summaries
                        .get(&self.bookmarks[*index].manga_id)
                        .map_or(0, |s| s.unread_count),
                )
            }),
            4 => indices.sort_by_key(|index| {
                std::cmp::Reverse(
                    self.downloaded_files
                        .iter()
                        .filter(|file| {
                            file.starts_with(&format!("{} - ", self.bookmarks[*index].title))
                        })
                        .count(),
                )
            }),
            _ => indices.sort_by_key(|index| {
                std::cmp::Reverse(
                    self.library_profiles
                        .get(&self.bookmarks[*index].manga_id)
                        .is_some_and(|p| p.favorite),
                )
            }),
        }
        indices
    }

    pub fn visible_history_indices(&self) -> Vec<usize> {
        self.history
            .iter()
            .enumerate()
            .filter(|(_, item)| Self::fuzzy_match(&item.title, &self.local_search))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn visible_download_indices(&self) -> Vec<usize> {
        self.downloaded_files
            .iter()
            .enumerate()
            .filter(|(_, item)| Self::fuzzy_match(item, &self.local_search))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn selected_bookmark(&self) -> Option<&Bookmark> {
        let indices = self.visible_bookmark_indices();
        self.library_list_state
            .selected()
            .and_then(|selected| indices.get(selected))
            .and_then(|index| self.bookmarks.get(*index))
    }

    pub fn discover_filter_count(&self) -> usize {
        GENRES.len() + STATUSES.len() + TYPES.len() + YEAR_RANGES.len() + 2
    }

    pub fn toggle_discover_filter(&mut self, index: usize) {
        if index < GENRES.len() {
            let genre = GENRES[index].to_string();
            if self.search_request.genres.contains(&genre) {
                self.search_request.genres.retain(|item| item != &genre);
            } else {
                self.search_request.genres.push(genre);
            }
        } else {
            let mut index = index - GENRES.len();
            if index < STATUSES.len() {
                let value = STATUSES[index];
                self.search_request.status = if value == "Any" {
                    String::new()
                } else {
                    value.to_string()
                };
                return;
            }
            index -= STATUSES.len();
            if index < TYPES.len() {
                let value = TYPES[index];
                self.search_request.manga_type = if value == "Any" {
                    String::new()
                } else {
                    value.to_string()
                };
                return;
            }
            index -= TYPES.len();
            if index < YEAR_RANGES.len() {
                let (from, to) = YEAR_RANGES[index];
                if self.search_request.year_from == Some(from) {
                    self.search_request.year_from = None;
                    self.search_request.year_to = None;
                } else {
                    self.search_request.year_from = Some(from);
                    self.search_request.year_to = Some(to);
                }
                return;
            }
            index -= YEAR_RANGES.len();
            if index == 0 {
                self.only_unread = !self.only_unread;
            }
            if index == 1 {
                self.only_downloaded = !self.only_downloaded;
            }
        }
    }

    pub fn new(action_tx: mpsc::Sender<Action>) -> Self {
        let config = KomicalConfig::load();
        Self {
            current_screen: CurrentScreen::Main,
            input_mode: InputMode::Normal,
            search_query: String::new(),
            active_pane: 1, // 1 for Menu, 2 for Search Results
            search_results: Vec::new(),
            search_request: SearchRequest {
                page: 1,
                ..Default::default()
            },
            search_has_next: false,
            last_loaded_search_page: 1,
            latest_chapters: Vec::new(),
            latest_list_state: ListState::default(),
            latest_refreshing: true,
            library_covers: HashMap::new(),
            library_grid: true,
            library_sort: 0,
            library_profiles: HashMap::new(),
            library_summaries: HashMap::new(),
            current_profile: MangaProfile::default(),
            profile_edit_field: None,
            profile_edit_value: String::new(),
            pending_position: None,
            continue_positions: Vec::new(),
            pending_chapter_id: None,
            auto_open_manga_id: None,
            resume_after_load: None,
            cache_usage_bytes: 0,
            last_input_tick: 0,
            thumbnail_open: false,
            chapter_end_open: false,
            local_search: String::new(),
            only_unread: false,
            only_downloaded: false,
            bookmarks: Vec::new(),
            is_searching: true,
            search_started_tick: 0,
            action_tx,
            image_state: None,
            cover_width: None,
            cover_height: None,
            picker: Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks()),
            search_list_state: ListState::default(),
            library_list_state: ListState::default(),
            selected_manga: None,
            chapters: Vec::new(),
            chapter_list_state: ListState::default(),
            tick_count: 0,
            read_chapters: HashSet::new(),
            download_status: None,
            reader_pages: Vec::new(),
            original_page_urls: Vec::new(),
            current_page: 0,
            reader_loading: false,
            reader_images: Vec::new(),
            reader_thumbnails: Vec::new(),
            requested_pages: HashSet::new(),
            reader_generation: 0,
            page_error: None,
            reader_scroll_y: 0,
            reader_zoom: 1.0,
            popup_message: None,
            popup_timeout: None,
            preload_cancel_token: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            main_tab: TAB_LATEST,
            base_path: config.base_path.clone(),
            downloaded_chapters: HashSet::new(),
            visual_selection_start: None,
            downloads_list_state: ListState::default(),
            downloaded_files: Vec::new(),
            config,
            processed_image_cache: None,

            zen_mode: false,
            night_mode: false,
            offline_mode: false,
            glitch_mode: false,
            total_chapters_read: 0,
            history: Vec::new(),
            history_list_state: ratatui::widgets::ListState::default(),
            music_input_open: false,
            music_input_value: String::new(),
            filter_list_state: ratatui::widgets::ListState::default(),
            pending_manga_id: None,
            audio_tx: None,
            is_music_playing: false,
            command_input: String::new(),
            next_chapter_cache: None,
            download_queue: std::collections::VecDeque::new(),
            is_downloading: false,
            next_chapter_images: None,
            next_chapter_preloading: false,
            prefetch_triggered: false,
            reader_chapter_title: None,
            reader_manga_title: None,
        }
    }

    pub fn next_search_result(&mut self) {
        if self.search_results.is_empty() {
            return;
        }
        let i = match self.search_list_state.selected() {
            Some(i) => {
                if i >= self.search_results.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.search_list_state.select(Some(i));
    }

    pub fn previous_search_result(&mut self) {
        if self.search_results.is_empty() {
            return;
        }
        let i = match self.search_list_state.selected() {
            Some(i) => {
                if i == 0 {
                    self.search_results.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.search_list_state.select(Some(i));
    }

    pub fn next_chapter(&mut self) {
        if self.chapters.is_empty() {
            return;
        }
        let i = match self.chapter_list_state.selected() {
            Some(i) => {
                if i >= self.chapters.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.chapter_list_state.select(Some(i));
    }

    pub fn previous_chapter(&mut self) {
        if self.chapters.is_empty() {
            return;
        }
        let i = match self.chapter_list_state.selected() {
            Some(i) => {
                if i == 0 {
                    self.chapters.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.chapter_list_state.select(Some(i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(number: usize) -> MangaData {
        MangaData {
            id: format!("manga-{number}"),
            title: format!("Manga {number}"),
            cover_url: String::new(),
            description: String::new(),
            status: String::new(),
            manga_type: String::new(),
            year: String::new(),
            genres: Vec::new(),
        }
    }

    #[test]
    fn next_discover_page_replaces_previous_results() {
        let (sender, _) = mpsc::channel(1);
        let mut app = App::new(sender);
        app.search_request.page = 1;
        let first_request = app.search_request.clone();
        app.apply_search_page(SearchPage {
            results: (1..=50).map(result).collect(),
            page: 1,
            has_next: true,
            request: first_request,
        });
        app.search_request.page = 2;
        let second_request = app.search_request.clone();
        app.apply_search_page(SearchPage {
            results: (51..=100).map(result).collect(),
            page: 2,
            has_next: true,
            request: second_request,
        });
        assert_eq!(app.search_results.len(), 50);
        assert_eq!(app.search_results[0].id, "manga-51");
        assert_eq!(app.search_list_state.selected(), Some(0));
    }

    #[test]
    fn fuzzy_search_matches_noncontiguous_case_insensitive_text() {
        assert!(App::fuzzy_match("One Piece", "oPc"));
        assert!(!App::fuzzy_match("Berserk", "berx"));
    }

    #[test]
    fn discover_filters_toggle_genres_and_year() {
        let (sender, _) = mpsc::channel(1);
        let mut app = App::new(sender);
        app.toggle_discover_filter(0);
        assert_eq!(app.search_request.genres, vec!["Action"]);
        app.toggle_discover_filter(0);
        assert!(app.search_request.genres.is_empty());
        let year_index = GENRES.len() + STATUSES.len() + TYPES.len();
        app.toggle_discover_filter(year_index);
        assert_eq!(app.search_request.year_from, Some(2020));
        app.toggle_discover_filter(year_index);
        assert_eq!(app.search_request.year_from, None);
    }
}
