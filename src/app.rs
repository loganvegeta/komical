use crate::api::{MangaData, ChapterData};
use crate::config::KomicalConfig;
use crate::db::Bookmark;
use tokio::sync::mpsc;
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::picker::Picker;

use ratatui::widgets::ListState;
use std::collections::HashSet;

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
}

pub enum Action {
    Search(String),
    FetchCover(String), // cover_url
    BookmarkManga(String, String), // id, title
    LoadBookmarks,
    ToggleChapterRead(String, String, bool), // manga_id, chapter_id, read_state
    ToggleChaptersRead(String, Vec<String>, bool), // manga_id, chapter_ids, read_state
    LoadReadHistory(String), // manga_id
    DownloadChapter(String, String, String), // manga_title, chapter_num, chapter_id
    LoadReader(String, String, String), // manga_title, chapter_title, chapter_id
    LoadPageImage(String), // local file path
    PreloadPages(Vec<String>), // urls to download to temp files
    LoadMangaDetails(String), // manga_id from library
    DeleteDownload(String, String), // manga_title, chapter_title
    LoadDownloads, // Scan local downloads folder
}

pub enum AppEvent {
    SearchResults(Vec<MangaData>),
    CoverDownloaded(Vec<u8>),
    BookmarksLoaded(Vec<Bookmark>),
    ChaptersLoaded(Vec<ChapterData>),
    ReadHistoryLoaded(HashSet<String>),
    DownloadProgress(usize, usize), // completed, total
    DownloadComplete(String, String), // manga_title, chapter_title
    DownloadError(String),
    ReaderPagesLoaded(Vec<String>), // urls
    DownloadsLoaded(Vec<String>), // list of downloaded paths
    PagePreloaded(String, String), // remote url -> local temp file path
    PageImageLoaded(image::DynamicImage),
    MangaDetailsLoaded(MangaData),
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
    pub reader_image: Option<image::DynamicImage>,
    pub reader_scroll_y: u32,
    pub reader_zoom: f32,
    pub popup_message: Option<String>,
    pub popup_timeout: Option<u64>,
    pub main_tab: usize,
    pub base_path: String,
    pub config: KomicalConfig,
    pub tick_count: u64,
}

impl App {
    pub fn new(action_tx: mpsc::Sender<Action>) -> Self {
        let config = KomicalConfig::load();
        Self {
            current_screen: CurrentScreen::Main,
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
            reader_image: None,
            reader_scroll_y: 0,
            reader_zoom: 1.0,
            popup_message: None,
            popup_timeout: None,
            main_tab: 0,
            base_path: config.base_path.clone(),
            downloaded_chapters: HashSet::new(),
            visual_selection_start: None,
            downloads_list_state: ListState::default(),
            downloaded_files: Vec::new(),
            config,
        }
    }
    
    pub fn next_search_result(&mut self) {
        if self.search_results.is_empty() { return; }
        let i = match self.search_list_state.selected() {
            Some(i) => if i >= self.search_results.len() - 1 { 0 } else { i + 1 },
            None => 0,
        };
        self.search_list_state.select(Some(i));
    }

    pub fn previous_search_result(&mut self) {
        if self.search_results.is_empty() { return; }
        let i = match self.search_list_state.selected() {
            Some(i) => if i == 0 { self.search_results.len() - 1 } else { i - 1 },
            None => 0,
        };
        self.search_list_state.select(Some(i));
    }

    pub fn next_chapter(&mut self) {
        if self.chapters.is_empty() { return; }
        let i = match self.chapter_list_state.selected() {
            Some(i) => if i >= self.chapters.len() - 1 { 0 } else { i + 1 },
            None => 0,
        };
        self.chapter_list_state.select(Some(i));
    }

    pub fn previous_chapter(&mut self) {
        if self.chapters.is_empty() { return; }
        let i = match self.chapter_list_state.selected() {
            Some(i) => if i == 0 { self.chapters.len() - 1 } else { i - 1 },
            None => 0,
        };
        self.chapter_list_state.select(Some(i));
    }
}
