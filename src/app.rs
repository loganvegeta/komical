use crate::api::{ChapterData, MangaData};
use crate::config::KomicalConfig;
use crate::db::Bookmark;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use tokio::sync::mpsc;

use ratatui::widgets::ListState;
use std::collections::HashSet;

pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub speed_x: f32,
    pub speed_y: f32,
    pub phase: f32,
}
#[derive(PartialEq)]
pub enum CurrentScreen {
    Splash,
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
}

pub enum Action {
    Search(String, String),         // query, filter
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
    InjectCachedReader(Vec<String>),                // urls
    PreloadPages(
        Vec<(usize, String)>,
        std::sync::Arc<std::sync::atomic::AtomicBool>,
    ), // index, urls to download to temp files
    LoadMangaDetails(String),                       // manga_id from library
    DeleteDownload(String, String),                 // manga_title, chapter_title
    LoadDownloads,                                  // Scan local downloads folder
    LoadLatest,                                     // Load latest updates
    ExportBookmarks,
    ImportBookmarks,
}

pub enum AudioCommand {
    Play(String),
    Toggle,
    Stop,
}

pub enum AppEvent {
    SearchResults(Vec<MangaData>),
    CoverDownloaded(Vec<u8>),
    BookmarksLoaded(Vec<Bookmark>),
    HistoryLoaded(Vec<Bookmark>),
    ChaptersLoaded(Vec<ChapterData>),
    ReadHistoryLoaded(HashSet<String>),
    DownloadProgress(usize, usize),   // completed, total
    DownloadComplete(String, String), // manga_title, chapter_title
    DownloadError(String),
    PopupMessage(String),
    ReaderPagesLoaded(Vec<String>),              // urls
    DownloadsLoaded(Vec<String>),                // list of downloaded paths
    PagePreloaded(usize, String, String),        // index, remote url -> local temp file path
    PageImageLoaded(usize, image::DynamicImage), // index, img
    MangaDetailsLoaded(MangaData),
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
    pub bookmarks: Vec<Bookmark>,
    pub is_searching: bool,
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
    pub current_page: usize,
    pub reader_loading: bool,
    pub reader_images: Vec<Option<image::DynamicImage>>,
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
    pub search_filter: String,

    pub particles: Vec<Particle>,
    pub zen_mode: bool,
    pub night_mode: bool,
    pub offline_mode: bool,
    pub glitch_mode: bool,
    pub pet_level: u32,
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
    pub fn new(action_tx: mpsc::Sender<Action>) -> Self {
        let config = KomicalConfig::load();
        Self {
            current_screen: CurrentScreen::Splash,
            input_mode: InputMode::Normal,
            search_query: String::new(),
            active_pane: 1, // 1 for Menu, 2 for Search Results
            search_results: Vec::new(),
            bookmarks: Vec::new(),
            is_searching: false,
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
            current_page: 0,
            reader_loading: false,
            reader_images: Vec::new(),
            reader_scroll_y: 0,
            reader_zoom: 1.0,
            popup_message: None,
            popup_timeout: None,
            preload_cancel_token: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            main_tab: 0,
            base_path: config.base_path.clone(),
            downloaded_chapters: HashSet::new(),
            visual_selection_start: None,
            downloads_list_state: ListState::default(),
            downloaded_files: Vec::new(),
            config,
            search_filter: "Any".to_string(),
            processed_image_cache: None,

            particles: (0..60)
                .map(|i| Particle {
                    x: ((i * 37) % 150) as f32,
                    y: ((i * 13) % 40) as f32,
                    speed_x: (((i * 7) % 10) as f32 / 10.0) + 0.2,
                    speed_y: (((i * 11) % 10) as f32 / 20.0) + 0.1,
                    phase: (i as f32) * 0.5,
                })
                .collect(),
            zen_mode: false,
            night_mode: false,
            offline_mode: false,
            glitch_mode: false,
            pet_level: 1,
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
