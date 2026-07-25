use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use std::{error::Error, io};
use futures::StreamExt;
use crossterm::event::EventStream;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use ratatui_image::picker::Picker;

mod app;
mod ui;
mod api;
mod db;
mod config;

use app::{App, CurrentScreen, Action, AppEvent};
use api::MangapillClient;
use db::DbClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let (action_tx, mut action_rx) = mpsc::channel(32);
    let (event_tx, event_rx) = mpsc::channel(32);

    let client = MangapillClient::new();
    let db = DbClient::new()?;
    let event_tx_clone = event_tx.clone();
    
    // Load initial bookmarks
    let _ = action_tx.send(Action::LoadBookmarks).await;

    tokio::spawn(async move {
        while let Some(action) = action_rx.recv().await {
            match action {
                Action::Search(query) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        if let Ok(results) = client_clone.search_manga(&query).await {
                            let _ = tx.send(AppEvent::SearchResults(results)).await;
                        }
                    });
                }
                Action::FetchCover(cover_url) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        if let Ok(bytes) = client_clone.download_cover(&cover_url).await {
                            let _ = tx.send(AppEvent::CoverDownloaded(bytes)).await;
                        }
                    });
                }
                Action::BookmarkManga(id, title) => {
                    let _ = db.add_bookmark(&id, &title);
                    if let Ok(bmarks) = db.get_bookmarks() {
                        let _ = event_tx_clone.send(AppEvent::BookmarksLoaded(bmarks)).await;
                    }
                }
                Action::LoadBookmarks => {
                    if let Ok(bmarks) = db.get_bookmarks() {
                        let _ = event_tx_clone.send(AppEvent::BookmarksLoaded(bmarks)).await;
                    }
                }
                Action::ToggleChapterRead(manga_id, chapter_id, read_state) => {
                    let _ = db.mark_chapter_read(&manga_id, &chapter_id, read_state);
                    if let Ok(read_history) = db.get_read_chapters(&manga_id) {
                        let _ = event_tx_clone.send(AppEvent::ReadHistoryLoaded(read_history)).await;
                    }
                }
                Action::ToggleChaptersRead(manga_id, chapter_ids, read_state) => {
                    let _ = db.mark_chapters_read_batch(&manga_id, chapter_ids, read_state);
                    if let Ok(read_history) = db.get_read_chapters(&manga_id) {
                        let _ = event_tx_clone.send(AppEvent::ReadHistoryLoaded(read_history)).await;
                    }
                }
                Action::LoadReadHistory(manga_id) => {
                    if let Ok(read_history) = db.get_read_chapters(&manga_id) {
                        let _ = event_tx_clone.send(AppEvent::ReadHistoryLoaded(read_history)).await;
                    }
                }
                Action::DownloadChapter(manga_title, chapter_num, chapter_id) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    
                    tokio::spawn(async move {
                        if let Ok(urls) = client_clone.get_chapter_pages(&chapter_id).await {
                            let config = config::KomicalConfig::load();
                            let download_dir = config.downloads_dir()
                                .join(&manga_title)
                                .join(&chapter_num);
                                
                            if let Err(e) = std::fs::create_dir_all(&download_dir) {
                                let _ = tx.send(AppEvent::DownloadError(e.to_string())).await;
                                return;
                            }

                            let total = urls.len();
                            let _ = tx.send(AppEvent::DownloadProgress(0, total)).await;
                            
                            let completed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                            let mut handles = vec![];
                            
                            for (i, url) in urls.into_iter().enumerate() {
                                let client_inner = client_clone.clone();
                                let filepath = download_dir.join(format!("{:03}.jpeg", i));
                                let tx_inner = tx.clone();
                                let completed_inner = completed.clone();
                                
                                handles.push(tokio::spawn(async move {
                                    if let Ok(bytes) = client_inner.download_page(&url).await {
                                        let _ = std::fs::write(&filepath, bytes);
                                        let c = completed_inner.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                                        let _ = tx_inner.send(AppEvent::DownloadProgress(c, total)).await;
                                    }
                                }));
                                tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                            }
                            
                            futures::future::join_all(handles).await;
                            let _ = tx.send(AppEvent::DownloadComplete(manga_title, chapter_num)).await;
                        } else {
                            let _ = tx.send(AppEvent::DownloadError("Failed to fetch chapter pages".to_string())).await;
                        }
                    });
                }
                Action::LoadReader(manga_title, chapter_num, chapter_id) => {
                    let config = config::KomicalConfig::load();
                    let download_dir = config.downloads_dir()
                        .join(&manga_title)
                        .join(&chapter_num);
                        
                    if download_dir.exists() && download_dir.is_dir() {
                        let mut local_urls = Vec::new();
                        if let Ok(entries) = std::fs::read_dir(&download_dir) {
                            for entry in entries.filter_map(|e| e.ok()) {
                                if entry.path().is_file() {
                                    if let Some(path_str) = entry.path().to_str() {
                                        local_urls.push(path_str.to_string());
                                    }
                                }
                            }
                        }
                        local_urls.sort();
                        if !local_urls.is_empty() {
                            let _ = event_tx_clone.send(AppEvent::ReaderPagesLoaded(local_urls)).await;
                            continue;
                        }
                    }

                    if !chapter_id.is_empty() {
                        if let Ok(urls) = client.get_chapter_pages(&chapter_id).await {
                            let _ = event_tx_clone.send(AppEvent::ReaderPagesLoaded(urls)).await;
                        }
                    }
                }
                Action::PreloadPages(urls, fit_to_width) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        let config = config::KomicalConfig::load();
                        let throttle = tokio::time::Duration::from_millis(config.throttle_ms);
                        
                        let stream = futures::stream::iter(urls).map(|url| {
                            let tx = tx.clone();
                            let client_clone = client_clone.clone();
                            async move {
                                let is_local = std::path::Path::new(&url).exists();
                                let bytes_res = if is_local {
                                    std::fs::read(&url).map_err(|_| Box::new(std::io::Error::new(std::io::ErrorKind::NotFound, "not found")) as Box<dyn std::error::Error + Send + Sync>)
                                } else {
                                    client_clone.download_page(&url).await
                                };
                                
                                if let Ok(bytes) = bytes_res {
                                    let tx_clone = tx.clone();
                                    let url_clone = url.clone();
                                    tokio::task::spawn_blocking(move || {
                                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                                            let width = dyn_img.width();
                                            let height = dyn_img.height();
                                            let mut resulting_images = Vec::new();

                                            let num_chunks = if fit_to_width && (height as f32 > (width as f32 * 2.5)) {
                                                let chunks = (height as f32 / (width as f32 * 1.5)).ceil() as u32;
                                                std::cmp::max(1, chunks)
                                            } else {
                                                1
                                            };
                                            
                                            if num_chunks > 1 {
                                                let chunk_height = height / num_chunks;
                                                for chunk_idx in 0..num_chunks {
                                                    let y = chunk_idx * chunk_height;
                                                    let h = if chunk_idx == num_chunks - 1 { height - y } else { chunk_height };
                                                    let chunk = dyn_img.crop_imm(0, y, width, h);
                                                    let mut c_bytes = std::io::Cursor::new(Vec::new());
                                                    let _ = chunk.write_to(&mut c_bytes, image::ImageFormat::Jpeg);
                                                    resulting_images.push(c_bytes.into_inner());
                                                }
                                            } else {
                                                resulting_images.push(bytes.clone());
                                            }
                                            
                                            let _ = tx_clone.blocking_send(AppEvent::PagePreloaded(url_clone, resulting_images));
                                        } else {
                                            let _ = tx_clone.blocking_send(AppEvent::PagePreloaded(url_clone, vec![bytes.to_vec()]));
                                        }
                                    });
                                }
                                if !is_local {
                                    tokio::time::sleep(throttle).await;
                                }
                            }
                        });
                        stream.buffer_unordered(4).collect::<Vec<()>>().await;
                    });
                }
                Action::LoadMangaDetails(manga_id) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        if let Ok((manga, chapters)) = client_clone.get_manga(&manga_id).await {
                            let _ = tx.send(AppEvent::MangaDetailsLoaded(manga)).await;
                            let _ = tx.send(AppEvent::ChaptersLoaded(chapters)).await;
                        }
                    });
                }
                Action::DeleteDownload(manga_title, chapter_num) => {
                    let config = config::KomicalConfig::load();
                    let dir = config.downloads_dir()
                        .join(&manga_title)
                        .join(&chapter_num);
                    let _ = std::fs::remove_dir_all(&dir);
                }
                Action::LoadDownloads => {
                    let tx = event_tx_clone.clone();
                    tokio::spawn(async move {
                        let config = config::KomicalConfig::load();
                        let downloads_dir = config.downloads_dir();
                        let mut downloads = Vec::new();
                        if let Ok(entries) = std::fs::read_dir(downloads_dir) {
                            for entry in entries.flatten() {
                                if entry.path().is_dir() {
                                    if let Some(manga_title) = entry.file_name().to_str() {
                                        if let Ok(chapter_entries) = std::fs::read_dir(entry.path()) {
                                            for chapter_entry in chapter_entries.flatten() {
                                                if chapter_entry.path().is_dir() {
                                                    if let Some(chapter_num) = chapter_entry.file_name().to_str() {
                                                        downloads.push(format!("{} - {}", manga_title, chapter_num));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let _ = tx.send(AppEvent::DownloadsLoaded(downloads)).await;
                    });
                }
            }
        }
    });

    let mut app = App::new(action_tx);
    let mut picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());

    let res = run_app(&mut terminal, &mut app, &mut picker, event_rx).await;

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{:?}", err)
    }

    Ok(())
}

async fn run_app<B: Backend>(
    terminal: &mut Terminal<B>, 
    app: &mut App,
    picker: &mut Picker,
    event_rx: mpsc::Receiver<AppEvent>
) -> io::Result<()> 
where 
    std::io::Error: From<<B as Backend>::Error>,
{
    let mut reader = EventStream::new();
    let mut app_events = ReceiverStream::new(event_rx);

    loop {
        terminal.draw(|f| ui::render(f, app))?;

        tokio::select! {
            Some(Ok(event)) = reader.next() => {
                if let Event::Key(key) = event {
                    match app.current_screen {
                        CurrentScreen::Main => match app.input_mode {
                            crate::app::InputMode::Normal => match key.code {
                                KeyCode::Char('q') => {
                                    app.current_screen = CurrentScreen::Exiting;
                                    return Ok(());
                                }
                                KeyCode::Char('/') => {
                                    app.main_tab = 1;
                                    app.input_mode = crate::app::InputMode::Editing;
                                }
                                KeyCode::Char('s') => app.main_tab = 2,
                                KeyCode::Char('1') => app.main_tab = 0,
                                KeyCode::Char('2') => app.main_tab = 1,
                                KeyCode::Char('3') => app.main_tab = 2,
                                KeyCode::Char('j') | KeyCode::Down => {
                                    if app.main_tab == 1 {
                                        app.next_search_result();
                                    } else if app.main_tab == 0 {
                                        if app.active_pane == 1 {
                                            let i = match app.library_list_state.selected() {
                                                Some(i) => if i >= app.bookmarks.len().saturating_sub(1) { i } else { i + 1 },
                                                None => 0,
                                            };
                                            app.library_list_state.select(Some(i));
                                        } else {
                                            let i = match app.downloads_list_state.selected() {
                                                Some(i) => if i >= app.downloaded_files.len().saturating_sub(1) { i } else { i + 1 },
                                                None => 0,
                                            };
                                            app.downloads_list_state.select(Some(i));
                                        }
                                    }
                                }
                                KeyCode::Char('k') | KeyCode::Up => {
                                    if app.main_tab == 1 {
                                        app.previous_search_result();
                                    } else if app.main_tab == 0 {
                                        if app.active_pane == 1 {
                                            let i = match app.library_list_state.selected() {
                                                Some(i) => if i == 0 { 0 } else { i - 1 },
                                                None => 0,
                                            };
                                            app.library_list_state.select(Some(i));
                                        } else {
                                            let i = match app.downloads_list_state.selected() {
                                                Some(i) => if i == 0 { 0 } else { i - 1 },
                                                None => 0,
                                            };
                                            app.downloads_list_state.select(Some(i));
                                        }
                                    }
                                }
                                KeyCode::Char('b') => {
                                    if app.main_tab == 1 {
                                        if let Some(i) = app.search_list_state.selected() {
                                            if let Some(manga) = app.search_results.get(i) {
                                                let _ = app.action_tx.send(Action::BookmarkManga(manga.id.clone(), manga.title.clone())).await;
                                            }
                                        }
                                    }
                                }
                                KeyCode::Left => {
                                    if app.main_tab == 0 {
                                        app.active_pane = 1;
                                    }
                                }
                                KeyCode::Right => {
                                    if app.main_tab == 0 {
                                        app.active_pane = 2;
                                    }
                                }
                                KeyCode::Char('X') => {
                                    if app.main_tab == 0 && app.active_pane == 2 {
                                        if let Some(i) = app.downloads_list_state.selected() {
                                            if let Some(file) = app.downloaded_files.get(i) {
                                                let parts: Vec<&str> = file.split(" - ").collect();
                                                if parts.len() == 2 {
                                                    let _ = app.action_tx.send(Action::DeleteDownload(parts[0].to_string(), parts[1].to_string())).await;
                                                    let _ = app.action_tx.send(Action::LoadDownloads).await;
                                                }
                                            }
                                        }
                                    }
                                }
                                KeyCode::Char('r') | KeyCode::Enter => {
                                    if app.main_tab == 0 {
                                        if app.active_pane == 1 {
                                            // Bookmarks selection
                                            if let Some(i) = app.library_list_state.selected() {
                                                if let Some(b) = app.bookmarks.get(i) {
                                                    app.selected_manga = Some(api::MangaData {
                                                        id: b.manga_id.clone(),
                                                        title: b.title.clone(),
                                                        cover_url: "".to_string(),
                                                        description: "Loading...".to_string(),
                                                        status: "Unknown".to_string(),
                                                        manga_type: "Unknown".to_string(),
                                                        year: "Unknown".to_string(),
                                                    });
                                                    app.current_screen = CurrentScreen::MangaDetails;
                                                    app.image_state = None;
                                                    let _ = app.action_tx.send(Action::LoadMangaDetails(b.manga_id.clone())).await;
                                                }
                                            }
                                        } else {
                                            // Downloads selection
                                            if let Some(i) = app.downloads_list_state.selected() {
                                                if let Some(file) = app.downloaded_files.get(i) {
                                                    let parts: Vec<&str> = file.split(" - ").collect();
                                                    if parts.len() == 2 {
                                                        app.current_screen = CurrentScreen::Reader;
                                                        app.reader_loading = true;
                                                        app.reader_image_state = None;
                                                        app.page_cache.clear();
                                                        let _ = app.action_tx.send(Action::LoadReader(parts[0].to_string(), parts[1].to_string(), "".to_string())).await;
                                                    }
                                                }
                                            }
                                        }
                                    } else if app.main_tab == 1 {
                                        if let Some(i) = app.search_list_state.selected() {
                                            if let Some(manga) = app.search_results.get(i) {
                                                app.selected_manga = Some(manga.clone());
                                                app.current_screen = CurrentScreen::MangaDetails;
                                                app.image_state = None;
                                                let _ = app.action_tx.send(Action::LoadMangaDetails(manga.id.clone())).await;
                                            }
                                        }
                                    }
                                }
                                _ => {}
                            },
                            crate::app::InputMode::Editing => match key.code {
                                KeyCode::Enter => {
                                    app.input_mode = crate::app::InputMode::Normal;
                                    app.active_pane = 2; // Switch to results pane after searching
                                    if !app.search_query.is_empty() {
                                        app.is_searching = true;
                                        app.search_results.clear();
                                        app.search_list_state.select(None);
                                        let _ = app.action_tx.send(Action::Search(app.search_query.clone())).await;
                                    }
                                }
                                KeyCode::Char(c) => {
                                    app.search_query.push(c);
                                }
                                KeyCode::Backspace => {
                                    app.search_query.pop();
                                }
                                KeyCode::Esc => {
                                    app.input_mode = crate::app::InputMode::Normal;
                                }
                                _ => {}
                            },
                        },
                        CurrentScreen::MangaDetails => {
                            if app.popup_message.is_some() {
                                app.popup_message = None;
                                continue;
                            }
                            match key.code {
                            KeyCode::Char('q') => {
                                app.current_screen = CurrentScreen::Main;
                                app.active_pane = 2;
                            }
                            KeyCode::Esc => {
                                if app.visual_selection_start.is_some() {
                                    app.visual_selection_start = None;
                                } else {
                                    app.current_screen = CurrentScreen::Main;
                                    app.active_pane = 2;
                                }
                            }
                            KeyCode::Char('v') => {
                                if app.visual_selection_start.is_none() {
                                    app.visual_selection_start = app.chapter_list_state.selected();
                                } else {
                                    app.visual_selection_start = None;
                                }
                            }
                            KeyCode::Char('m') => {
                                let end_idx = app.chapter_list_state.selected().unwrap_or(0);
                                let start_idx = app.visual_selection_start.unwrap_or(end_idx);
                                let min = std::cmp::min(start_idx, end_idx);
                                let max = std::cmp::max(start_idx, end_idx);
                                
                                if let Some(manga) = &app.selected_manga {
                                    let mut to_update = Vec::new();
                                    // we determine read state based on the first chapter in the selection
                                    let first_read = if let Some(ch) = app.chapters.get(min) {
                                        app.read_chapters.contains(&ch.id)
                                    } else { false };
                                    
                                    for i in min..=max {
                                        if let Some(ch) = app.chapters.get(i) {
                                            to_update.push(ch.id.clone());
                                        }
                                    }
                                    let _ = app.action_tx.send(Action::ToggleChaptersRead(manga.id.clone(), to_update, !first_read)).await;
                                }
                                app.visual_selection_start = None;
                            }
                            KeyCode::Char('j') | KeyCode::Down => {
                                app.next_chapter();
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                // Wait, in App struct, next_chapter / previous_chapter goes through list
                                // but we might want them reversed since we sort desc.
                                app.previous_chapter();
                            }
                            KeyCode::Char('M') => {
                                if let Some(i) = app.chapter_list_state.selected() {
                                    if let Some(manga) = &app.selected_manga {
                                        let mut to_update = Vec::new();
                                        for ch in app.chapters.iter().skip(i) {
                                            if !app.read_chapters.contains(&ch.id) {
                                                to_update.push(ch.id.clone());
                                            }
                                        }
                                        if !to_update.is_empty() {
                                            let _ = app.action_tx.send(Action::ToggleChaptersRead(manga.id.clone(), to_update, true)).await;
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('A') => {
                                if let Some(manga) = &app.selected_manga {
                                    let mut to_update = Vec::new();
                                    for ch in &app.chapters {
                                        if !app.read_chapters.contains(&ch.id) {
                                            to_update.push(ch.id.clone());
                                        }
                                    }
                                    if !to_update.is_empty() {
                                        let _ = app.action_tx.send(Action::ToggleChaptersRead(manga.id.clone(), to_update, true)).await;
                                    }
                                }
                            }
                            KeyCode::Char('g') => {
                                if !app.chapters.is_empty() {
                                    app.chapter_list_state.select(Some(0));
                                }
                            }
                            KeyCode::Char('G') => {
                                if !app.chapters.is_empty() {
                                    app.chapter_list_state.select(Some(app.chapters.len() - 1));
                                }
                            }
                            KeyCode::PageDown => {
                                let i = match app.chapter_list_state.selected() {
                                    Some(i) => if i + 10 >= app.chapters.len() { app.chapters.len() - 1 } else { i + 10 },
                                    None => 0,
                                };
                                app.chapter_list_state.select(Some(i));
                            }
                            KeyCode::PageUp => {
                                let i = match app.chapter_list_state.selected() {
                                    Some(i) => if i < 10 { 0 } else { i - 10 },
                                    None => 0,
                                };
                                app.chapter_list_state.select(Some(i));
                            }
                            KeyCode::Char('c') => {
                                if app.selected_manga.is_some() {
                                    let mut unread_ch = None;
                                    for ch in app.chapters.iter().rev() {
                                        if !app.read_chapters.contains(&ch.id) {
                                            unread_ch = Some(ch.clone());
                                            break;
                                        }
                                    }
                                    if let Some(ch) = unread_ch {
                                        app.current_screen = CurrentScreen::Reader;
                                        app.reader_loading = true;
                                        app.reader_image_state = None;
                                        app.page_cache.clear();
                                        if let Some(manga) = &app.selected_manga {
                                            let _ = app.action_tx.send(Action::LoadReader(manga.title.clone(), ch.title.clone(), ch.id.clone())).await;
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('r') | KeyCode::Enter => {
                                if let Some(i) = app.chapter_list_state.selected() {
                                    if let Some(chapter) = app.chapters.get(i) {
                                        app.current_screen = CurrentScreen::Reader;
                                        app.reader_loading = true;
                                        app.reader_image_state = None;
                                        if let Some(manga) = &app.selected_manga {
                                            let _ = app.action_tx.send(Action::LoadReader(manga.title.clone(), chapter.title.clone(), chapter.id.clone())).await;
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('d') => {
                                if let Some(i) = app.chapter_list_state.selected() {
                                    if let Some(chapter) = app.chapters.get(i) {
                                        if let Some(manga) = &app.selected_manga {
                                            let title = manga.title.clone();
                                            let ch_num = chapter.title.clone();
                                            app.download_status = Some(format!("Starting download for {}...", ch_num));
                                            let _ = app.action_tx.send(Action::DownloadChapter(title, ch_num, chapter.id.clone())).await;
                                        }
                                    }
                                }
                            }
                            _ => {}
                            }
                        },
                        CurrentScreen::Reader => match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => {
                                app.current_screen = CurrentScreen::MangaDetails;
                            }
                            KeyCode::Char(' ') | KeyCode::Right => {
                                if !app.reader_loading {
                                    if app.current_page + 1 < app.reader_pages.len() {
                                        app.current_page += 1;
                                        let url = &app.reader_pages[app.current_page];
                                        if let Some(bytes) = app.page_cache.get(url) {
                                            if let Ok(dyn_img) = image::load_from_memory(bytes) {
                                                app.reader_image_state = Some(picker.new_resize_protocol(dyn_img));
                                            }
                                            let mut to_preload = Vec::new();
                                            let end = std::cmp::min(app.current_page + 5, app.reader_pages.len());
                                            for i in app.current_page..end {
                                                let u = &app.reader_pages[i];
                                                if u == "split" || u.contains("_split_") { continue; }
                                                if !app.page_cache.contains_key(u) {
                                                    to_preload.push(u.clone());
                                                }
                                            }
                                            if !to_preload.is_empty() {
                                                let _ = app.action_tx.send(Action::PreloadPages(to_preload, app.fit_to_width)).await;
                                            }
                                        } else {
                                            app.reader_loading = true;
                                            app.reader_image_state = None;
                                            let mut to_preload = Vec::new();
                                            let end = std::cmp::min(app.current_page + 5, app.reader_pages.len());
                                            for i in app.current_page..end {
                                                let u = &app.reader_pages[i];
                                                if u == "split" || u.contains("_split_") { continue; }
                                                if !app.page_cache.contains_key(u) {
                                                    to_preload.push(u.clone());
                                                }
                                            }
                                            if !to_preload.is_empty() {
                                                let _ = app.action_tx.send(Action::PreloadPages(to_preload, app.fit_to_width)).await;
                                            }
                                        }
                                    } else {
                                        // End of Chapter
                                        if let Some(i) = app.chapter_list_state.selected() {
                                            if let Some(chapter) = app.chapters.get(i) {
                                                if let Some(manga) = &app.selected_manga {
                                                    let _ = app.action_tx.send(Action::ToggleChapterRead(manga.id.clone(), chapter.id.clone(), true)).await;
                                                }
                                            }
                                        }
                                        app.popup_message = Some("End of Chapter!".to_string());
                                        app.current_screen = CurrentScreen::MangaDetails;
                                        app.active_pane = 2;
                                    }
                                }
                            }
                            KeyCode::Char('f') => {
                                app.fit_to_width = !app.fit_to_width;
                                app.config.fit_to_width = app.fit_to_width;
                                let _ = app.config.save();
                                app.page_cache.clear();
                                app.reader_image_state = None;
                                app.reader_loading = true;
                                let mut to_preload = Vec::new();
                                let end = std::cmp::min(app.current_page + 5, app.reader_pages.len());
                                for i in app.current_page..end {
                                    to_preload.push(app.reader_pages[i].clone());
                                }
                                if !to_preload.is_empty() {
                                    let _ = app.action_tx.send(Action::PreloadPages(to_preload, app.fit_to_width)).await;
                                }
                            }
                            KeyCode::Left => {
                                if !app.reader_loading && app.current_page > 0 {
                                    app.current_page -= 1;
                                    app.reader_loading = true;
                                    app.reader_image_state = None;
                                            let url = &app.reader_pages[app.current_page];
                                            if let Some(bytes) = app.page_cache.get(url) {
                                                if let Ok(dyn_img) = image::load_from_memory(bytes) {
                                                    app.reader_image_state = Some(picker.new_resize_protocol(dyn_img));
                                                }
                                                app.reader_loading = false;
                                            } else {
                                                let mut to_preload = Vec::new();
                                                let end = std::cmp::min(app.current_page + 5, app.reader_pages.len());
                                                for i in app.current_page..end {
                                                    let u = &app.reader_pages[i];
                                                    if u == "split" || u.contains("_split_") { continue; }
                                                    if !app.page_cache.contains_key(u) {
                                                        to_preload.push(u.clone());
                                                    }
                                                }
                                                if !to_preload.is_empty() {
                                                    let _ = app.action_tx.send(Action::PreloadPages(to_preload, app.fit_to_width)).await;
                                                }
                                            }
                                }
                            }
                            _ => {}
                        },
                        CurrentScreen::Exiting => return Ok(()),
                    }
                }
            }
            Some(app_event) = app_events.next() => {
                match app_event {
                    AppEvent::SearchResults(results) => {
                        app.search_results = results;
                        app.is_searching = false;
                        if !app.search_results.is_empty() {
                            app.search_list_state.select(Some(0));
                        }
                    }
                    AppEvent::CoverDownloaded(bytes) => {
                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                            app.image_state = Some(picker.new_resize_protocol(dyn_img));
                        }
                    }
                    AppEvent::BookmarksLoaded(bmarks) => {
                        app.bookmarks = bmarks;
                    }
                    AppEvent::ChaptersLoaded(chapters) => {
                        app.chapters = chapters;
                        if !app.chapters.is_empty() {
                            app.chapter_list_state.select(Some(0));
                        }
                    }
                    AppEvent::ReadHistoryLoaded(history) => {
                        app.read_chapters = history;
                    }
                    AppEvent::DownloadProgress(completed, total) => {
                        app.download_status = Some(format!("Downloading... ({}/{})", completed, total));
                    }
                    AppEvent::DownloadComplete(_manga_title, chapter_title) => {
                        app.downloaded_chapters.insert(chapter_title);
                        app.download_status = Some("Download Complete!".to_string());
                    }
                    AppEvent::DownloadError(err) => {
                        app.download_status = Some(format!("Error: {}", err));
                    }
                    AppEvent::DownloadsLoaded(downloads) => {
                        app.downloaded_files = downloads;
                    }
                    AppEvent::ReaderPagesLoaded(urls) => {
                        app.reader_pages = urls;
                        app.current_page = 0;
                        if !app.reader_pages.is_empty() {
                            let mut to_preload = Vec::new();
                            let end = std::cmp::min(5, app.reader_pages.len());
                            for i in 0..end {
                                let u = &app.reader_pages[i];
                                if u == "split" || u.contains("_split_") { continue; }
                                if !app.page_cache.contains_key(u) {
                                    to_preload.push(u.clone());
                                }
                            }
                            if !to_preload.is_empty() {
                                let _ = app.action_tx.send(Action::PreloadPages(to_preload, app.fit_to_width)).await;
                            }
                        } else {
                            app.reader_loading = false;
                        }
                    }
                    AppEvent::PagePreloaded(url, images) => {
                        let num_images = images.len();
                        if num_images == 0 { continue; }
                        
                        if let Some(index) = app.reader_pages.iter().position(|u| u == &url) {
                            if num_images > 1 {
                                // Check if we already expanded this URL
                                let already_expanded = index + 1 < app.reader_pages.len() && app.reader_pages[index + 1] == format!("{}_split_{}", url, 1);
                                if !already_expanded {
                                    for j in 1..num_images {
                                        app.reader_pages.insert(index + j, format!("{}_split_{}", url, j));
                                    }
                                }
                            }
                            
                            app.page_cache.insert(url.clone(), images[0].clone());
                            for j in 1..num_images {
                                app.page_cache.insert(format!("{}_split_{}", url, j), images[j].clone());
                            }
                            
                            // If currently viewed page is one of these loaded slices, display it
                            if app.current_page < app.reader_pages.len() {
                                let current_url = &app.reader_pages[app.current_page];
                                if current_url == &url || current_url.starts_with(&format!("{}_split_", url)) {
                                    if let Some(b) = app.page_cache.get(current_url) {
                                        if let Ok(dyn_img) = image::load_from_memory(b) {
                                            app.reader_image_state = Some(picker.new_resize_protocol(dyn_img));
                                        }
                                        app.reader_loading = false;
                                    }
                                }
                            }
                        }
                    }
                    AppEvent::MangaDetailsLoaded(manga) => {
                        let download_dir = std::path::PathBuf::from(&app.base_path)
                            .join("downloads")
                            .join(&manga.title);
                            
                        app.downloaded_chapters.clear();
                        if download_dir.exists() && download_dir.is_dir() {
                            if let Ok(entries) = std::fs::read_dir(download_dir) {
                                for entry in entries.filter_map(|e| e.ok()) {
                                    if entry.path().is_dir() {
                                        if let Ok(name) = entry.file_name().into_string() {
                                            app.downloaded_chapters.insert(name);
                                        }
                                    }
                                }
                            }
                        }

                        app.selected_manga = Some(manga.clone());
                        app.current_screen = CurrentScreen::MangaDetails;
                        app.image_state = None; // Reset previous cover
                        app.chapters.clear();
                        app.chapter_list_state.select(Some(0));
                        
                        let _ = app.action_tx.send(Action::LoadReadHistory(manga.id.clone())).await;

                        let _ = app.action_tx.send(Action::FetchCover(manga.cover_url.clone())).await;
                    }
                }
            }
        }
    }
}
