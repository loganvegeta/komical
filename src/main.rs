use crossterm::event::EventStream;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use futures::StreamExt;
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
};
use std::{error::Error, io};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

mod api;
mod app;
mod config;
mod db;
mod ui;

use api::MangapillClient;
use app::{Action, App, AppEvent, CurrentScreen};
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

    // Cleanup temp cache directory on startup
    let temp_dir = std::env::temp_dir().join("komical_cache");
    if temp_dir.exists() {
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    // Load initial bookmarks and downloads
    let _ = action_tx.send(Action::LoadBookmarks).await;
    let _ = action_tx.send(Action::LoadDownloads).await;
    let _ = action_tx.send(Action::LoadLatest).await;
    let total_chapters = db.get_total_chapters_read().unwrap_or(0);

    let config = config::KomicalConfig::load();
    let local_music_path = config.local_music_path.clone();

    let (audio_tx, audio_rx) = std::sync::mpsc::channel::<crate::app::AudioCommand>();

    std::thread::spawn(move || {
        if let Ok((_stream, stream_handle)) = rodio::OutputStream::try_default() {
            if let Ok(sink) = rodio::Sink::try_new(&stream_handle) {
                loop {
                    if let Ok(cmd) = audio_rx.try_recv() {
                        match cmd {
                            crate::app::AudioCommand::Play(path) => {
                                sink.stop();
                                if let Ok(file) = std::fs::File::open(&path) {
                                    if let Ok(source) =
                                        rodio::Decoder::new(std::io::BufReader::new(file))
                                    {
                                        use rodio::Source;
                                        sink.append(source.repeat_infinite());
                                        sink.play();
                                    }
                                }
                            }
                            crate::app::AudioCommand::Toggle => {
                                if sink.is_paused() {
                                    sink.play();
                                } else {
                                    sink.pause();
                                }
                            }
                            crate::app::AudioCommand::Stop => {
                                sink.stop();
                            }
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
    });

    if !local_music_path.is_empty() {
        let _ = audio_tx.send(crate::app::AudioCommand::Play(local_music_path));
    }

    tokio::spawn(async move {
        while let Some(action) = action_rx.recv().await {
            match action {
                Action::Search(query, filter) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        if let Ok(results) = client_clone.search_manga(&query, &filter).await {
                            let _ = tx.send(AppEvent::SearchResults(results)).await;
                        }
                    });
                }
                Action::LoadLatest => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        if let Ok(results) = client_clone.get_latest_manga().await {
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
                Action::ToggleBookmark(id, title) => {
                    let mut exists = false;
                    if let Ok(bmarks) = db.get_bookmarks() {
                        exists = bmarks.iter().any(|b| b.manga_id == id);
                    }
                    if exists {
                        let _ = db.remove_bookmark(&id);
                    } else {
                        let _ = db.add_bookmark(&id, &title);
                    }
                    if let Ok(bmarks) = db.get_bookmarks() {
                        let _ = event_tx_clone.send(AppEvent::BookmarksLoaded(bmarks)).await;
                    }
                }
                Action::LoadBookmarks => {
                    if let Ok(bmarks) = db.get_bookmarks() {
                        let _ = event_tx_clone.send(AppEvent::BookmarksLoaded(bmarks)).await;
                    }
                }
                Action::LoadHistory => {
                    if let Ok(hist) = db.get_history() {
                        let _ = event_tx_clone.send(AppEvent::HistoryLoaded(hist)).await;
                    }
                }
                Action::ToggleChapterRead(manga_id, manga_title, chapter_id, read_state) => {
                    let _ = db.mark_chapter_read(&manga_id, &manga_title, &chapter_id, read_state);
                    if let Ok(read_history) = db.get_read_chapters(&manga_id) {
                        let _ = event_tx_clone
                            .send(AppEvent::ReadHistoryLoaded(read_history))
                            .await;
                    }
                }
                Action::ToggleChaptersRead(manga_id, manga_title, chapter_ids, read_state) => {
                    let _ = db.mark_chapters_read_batch(
                        &manga_id,
                        &manga_title,
                        chapter_ids,
                        read_state,
                    );
                    if let Ok(read_history) = db.get_read_chapters(&manga_id) {
                        let _ = event_tx_clone
                            .send(AppEvent::ReadHistoryLoaded(read_history))
                            .await;
                    }
                }
                Action::LoadReadHistory(manga_id) => {
                    if let Ok(read_history) = db.get_read_chapters(&manga_id) {
                        let _ = event_tx_clone
                            .send(AppEvent::ReadHistoryLoaded(read_history))
                            .await;
                    }
                }
                Action::ExportBookmarks => {
                    if let Ok(bmarks) = db.get_bookmarks() {
                        if let Ok(json) = serde_json::to_string_pretty(&bmarks) {
                            let _ = std::fs::write("bookmarks.json", json);
                            let _ = event_tx_clone
                                .send(AppEvent::PopupMessage(
                                    "Bookmarks exported to bookmarks.json!".to_string(),
                                ))
                                .await;
                        }
                    }
                }
                Action::ImportBookmarks => {
                    if let Ok(json) = std::fs::read_to_string("bookmarks.json") {
                        if let Ok(bmarks) = serde_json::from_str::<Vec<crate::db::Bookmark>>(&json)
                        {
                            for b in bmarks {
                                let _ = db.add_bookmark(&b.manga_id, &b.title);
                            }
                            if let Ok(b) = db.get_bookmarks() {
                                let _ = event_tx_clone.send(AppEvent::BookmarksLoaded(b)).await;
                            }
                            let _ = event_tx_clone
                                .send(AppEvent::PopupMessage("Bookmarks imported!".to_string()))
                                .await;
                        }
                    }
                }
                Action::PreloadNextChapter(chapter_id) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        if let Ok(urls) = client_clone.get_chapter_pages(&chapter_id).await {
                            let _ = tx
                                .send(AppEvent::NextChapterPreloaded(chapter_id, urls))
                                .await;
                        }
                    });
                }
                Action::PreloadNextChapterFull(manga_title, chapter_title, chapter_id) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        let config = config::KomicalConfig::load();
                        // First check if chapter is downloaded locally
                        let download_dir = config
                            .downloads_dir()
                            .join(&manga_title)
                            .join(&chapter_title);

                        let page_urls: Vec<String>;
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
                                page_urls = local_urls;
                            } else {
                                match client_clone.get_chapter_pages(&chapter_id).await {
                                    Ok(urls) => page_urls = urls,
                                    Err(_) => {
                                        let _ = tx
                                            .send(AppEvent::NextChapterFullyPreloaded(
                                                chapter_id,
                                                chapter_title,
                                                Vec::new(),
                                                Vec::new(),
                                            ))
                                            .await;
                                        return;
                                    }
                                }
                            }
                        } else {
                            match client_clone.get_chapter_pages(&chapter_id).await {
                                Ok(urls) => page_urls = urls,
                                Err(_) => {
                                    let _ = tx
                                        .send(AppEvent::NextChapterFullyPreloaded(
                                            chapter_id,
                                            chapter_title,
                                            Vec::new(),
                                            Vec::new(),
                                        ))
                                        .await;
                                    return;
                                }
                            }
                        }

                        if page_urls.is_empty() {
                            let _ = tx
                                .send(AppEvent::NextChapterFullyPreloaded(
                                    chapter_id,
                                    chapter_title,
                                    Vec::new(),
                                    Vec::new(),
                                ))
                                .await;
                            return;
                        }

                        let temp_dir = std::env::temp_dir().join("komical_cache");
                        let _ = std::fs::create_dir_all(&temp_dir);

                        // Download all pages to temp files and decode them

                        let stream = futures::stream::iter(page_urls.into_iter().enumerate()).map(
                            |(i, url)| {
                                let client_inner = client_clone.clone();
                                let temp_dir = temp_dir.clone();
                                async move {
                                    let is_local = std::path::Path::new(&url).exists();
                                    let local_path = if is_local {
                                        url.clone()
                                    } else {
                                        if let Ok(bytes) = client_inner.download_page(&url).await {
                                            use std::hash::{Hash, Hasher};
                                            let mut hasher =
                                                std::collections::hash_map::DefaultHasher::new();
                                            url.hash(&mut hasher);
                                            let hash = hasher.finish();
                                            let temp_path =
                                                temp_dir.join(format!("{:x}.jpg", hash));
                                            if std::fs::write(&temp_path, &bytes).is_ok() {
                                                if let Some(path_str) = temp_path.to_str() {
                                                    path_str.to_string()
                                                } else {
                                                    return (i, url, None);
                                                }
                                            } else {
                                                return (i, url, None);
                                            }
                                        } else {
                                            return (i, url, None);
                                        }
                                    };

                                    let lp = local_path.clone();
                                    let img = tokio::task::spawn_blocking(move || {
                                        let bytes = std::fs::read(&lp).ok()?;
                                        image::load_from_memory(&bytes).ok()
                                    })
                                    .await
                                    .unwrap_or(None);

                                    (i, local_path, img)
                                }
                            },
                        );

                        use futures::StreamExt;
                        let mut results: Vec<(usize, String, Option<image::DynamicImage>)> = stream
                            .buffer_unordered(config.concurrent_downloads.max(6))
                            .collect()
                            .await;
                        results.sort_by_key(|(i, _, _)| *i);

                        let mut final_paths = Vec::with_capacity(results.len());
                        let mut final_images = Vec::with_capacity(results.len());
                        for (_, path, img) in results {
                            final_paths.push(path);
                            final_images.push(img);
                        }

                        let _ = tx
                            .send(AppEvent::NextChapterFullyPreloaded(
                                chapter_id,
                                chapter_title,
                                final_paths,
                                final_images,
                            ))
                            .await;
                    });
                }
                Action::DownloadChapter(manga_title, chapter_num, chapter_id) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();

                    tokio::spawn(async move {
                        if let Ok(urls) = client_clone.get_chapter_pages(&chapter_id).await {
                            let config = config::KomicalConfig::load();
                            let download_dir =
                                config.downloads_dir().join(&manga_title).join(&chapter_num);

                            if let Err(e) = std::fs::create_dir_all(&download_dir) {
                                let _ = tx.send(AppEvent::DownloadError(e.to_string())).await;
                                return;
                            }

                            let total = urls.len();
                            let _ = tx.send(AppEvent::DownloadProgress(0, total)).await;

                            let completed =
                                std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                            let stream = futures::stream::iter(urls.into_iter().enumerate()).map(
                                |(i, url)| {
                                    let client_inner = client_clone.clone();
                                    let filepath = download_dir.join(format!("{:03}.jpeg", i));
                                    let tx_inner = tx.clone();
                                    let completed_inner = completed.clone();
                                    async move {
                                        if let Ok(bytes) = client_inner.download_page(&url).await {
                                            let _ = std::fs::write(&filepath, bytes);
                                            let c = completed_inner
                                                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                                                + 1;
                                            let _ = tx_inner
                                                .send(AppEvent::DownloadProgress(c, total))
                                                .await;
                                        }
                                    }
                                },
                            );

                            use futures::StreamExt;
                            stream
                                .buffer_unordered(config.concurrent_downloads)
                                .collect::<Vec<()>>()
                                .await;

                            let _ = tx
                                .send(AppEvent::DownloadComplete(manga_title, chapter_num))
                                .await;
                        } else {
                            let _ = tx
                                .send(AppEvent::DownloadError(
                                    "Failed to fetch chapter pages".to_string(),
                                ))
                                .await;
                        }
                    });
                }
                Action::LoadReader(manga_title, chapter_num, chapter_id) => {
                    let config = config::KomicalConfig::load();
                    let download_dir = config.downloads_dir().join(&manga_title).join(&chapter_num);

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
                            let _ = event_tx_clone
                                .send(AppEvent::ReaderPagesLoaded(local_urls))
                                .await;
                            continue;
                        }
                    }

                    if !chapter_id.is_empty() {
                        if let Ok(urls) = client.get_chapter_pages(&chapter_id).await {
                            let _ = event_tx_clone.send(AppEvent::ReaderPagesLoaded(urls)).await;
                        } else {
                            let _ = event_tx_clone
                                .send(AppEvent::DownloadError(
                                    "Failed to fetch chapter pages".to_string(),
                                ))
                                .await;
                        }
                    } else {
                        let _ = event_tx_clone
                            .send(AppEvent::DownloadError(
                                "Local chapter not found and no ID provided".to_string(),
                            ))
                            .await;
                    }
                }
                Action::PreloadPages(mut urls, cancel_token) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        let config = config::KomicalConfig::load();
                        let temp_dir = std::env::temp_dir().join("komical_cache");
                        let _ = std::fs::create_dir_all(&temp_dir);

                        let process_page = |index: usize,
                                            url: String,
                                            tx: tokio::sync::mpsc::Sender<AppEvent>,
                                            client_clone: crate::api::MangapillClient,
                                            temp_dir: std::path::PathBuf,
                                            cancel_token: std::sync::Arc<
                            std::sync::atomic::AtomicBool,
                        >| async move {
                            if cancel_token.load(std::sync::atomic::Ordering::Relaxed) {
                                return;
                            }

                            let is_local = std::path::Path::new(&url).exists();
                            let local_path = if is_local {
                                url.clone()
                            } else {
                                if let Ok(bytes) = client_clone.download_page(&url).await {
                                    if cancel_token.load(std::sync::atomic::Ordering::Relaxed) {
                                        return;
                                    }
                                    use std::hash::{Hash, Hasher};
                                    let mut hasher =
                                        std::collections::hash_map::DefaultHasher::new();
                                    url.hash(&mut hasher);
                                    let hash = hasher.finish();
                                    let temp_path = temp_dir.join(format!("{:x}.jpg", hash));
                                    if let Ok(_) = std::fs::write(&temp_path, &bytes) {
                                        if let Some(path_str) = temp_path.to_str() {
                                            path_str.to_string()
                                        } else {
                                            return;
                                        }
                                    } else {
                                        return;
                                    }
                                } else {
                                    return;
                                }
                            };

                            if cancel_token.load(std::sync::atomic::Ordering::Relaxed) {
                                return;
                            }
                            let _ = tx
                                .send(AppEvent::PagePreloaded(index, url, local_path.clone()))
                                .await;

                            match tokio::task::spawn_blocking(move || {
                                let bytes = std::fs::read(&local_path)?;
                                image::load_from_memory(&bytes).map_err(|e| {
                                    std::io::Error::new(std::io::ErrorKind::InvalidData, e)
                                })
                            })
                            .await
                            .unwrap_or(Err(std::io::Error::new(
                                std::io::ErrorKind::Other,
                                "Thread panic",
                            ))) {
                                Ok(img) => {
                                    if cancel_token.load(std::sync::atomic::Ordering::Relaxed) {
                                        return;
                                    }
                                    let _ = tx.send(AppEvent::PageImageLoaded(index, img)).await;
                                }
                                Err(_) => {}
                            }
                        };

                        // Fast-track the very first page
                        if !urls.is_empty() {
                            let (index, url) = urls.remove(0);
                            let tx_ft = tx.clone();
                            let client_ft = client_clone.clone();
                            let temp_ft = temp_dir.clone();
                            let cancel_ft = cancel_token.clone();
                            tokio::spawn(async move {
                                process_page(index, url, tx_ft, client_ft, temp_ft, cancel_ft)
                                    .await;
                            });
                        }

                        let stream = futures::stream::iter(urls).map(|(index, url)| {
                            let tx = tx.clone();
                            let client_clone = client_clone.clone();
                            let temp_dir = temp_dir.clone();
                            let cancel_token = cancel_token.clone();
                            async move {
                                process_page(index, url, tx, client_clone, temp_dir, cancel_token)
                                    .await;
                            }
                        });
                        stream
                            .buffer_unordered(config.concurrent_downloads.max(10))
                            .collect::<Vec<()>>()
                            .await;
                    });
                }
                Action::InjectCachedReader(urls) => {
                    let _ = event_tx_clone.send(AppEvent::ReaderPagesLoaded(urls)).await;
                }
                Action::LoadMangaDetails(manga_id) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        match client_clone.get_manga(&manga_id).await {
                            Ok((manga, chapters)) => {
                                let _ = tx.send(AppEvent::MangaDetailsLoaded(manga)).await;
                                let _ = tx.send(AppEvent::ChaptersLoaded(chapters)).await;
                            }
                            Err(_) => {
                                let _ = tx
                                    .send(AppEvent::DownloadError(
                                        "Failed to load manga details".to_string(),
                                    ))
                                    .await;
                            }
                        }
                    });
                }
                Action::DeleteDownload(manga_title, chapter_num) => {
                    let config = config::KomicalConfig::load();
                    let dir = config.downloads_dir().join(&manga_title).join(&chapter_num);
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
                                        if let Ok(chapter_entries) = std::fs::read_dir(entry.path())
                                        {
                                            for chapter_entry in chapter_entries.flatten() {
                                                if chapter_entry.path().is_dir() {
                                                    if let Some(chapter_num) =
                                                        chapter_entry.file_name().to_str()
                                                    {
                                                        downloads.push(format!(
                                                            "{} - {}",
                                                            manga_title, chapter_num
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        downloads.sort();
                        let _ = tx.send(AppEvent::DownloadsLoaded(downloads)).await;
                    });
                }
            }
        }
    });

    let mut app = App::new(action_tx.clone());
    app.audio_tx = Some(audio_tx.clone());
    app.total_chapters_read = total_chapters;

    let res = run_app(&mut terminal, &mut app, event_rx).await;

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

fn notification_timeout(app: &App) -> Option<u64> {
    (app.config.notification_timeout_secs != 0)
        .then_some(app.config.notification_timeout_secs.saturating_mul(20))
}

async fn prefetch_next_chapter(app: &mut App) {
    if app.prefetch_triggered || app.reader_pages.is_empty() {
        return;
    }

    let progress = (app.current_page + 1) as f64 / app.reader_pages.len() as f64;
    if progress < 0.8 {
        return;
    }

    let Some(current_index) = app.chapter_list_state.selected() else {
        return;
    };
    if current_index == 0 {
        return;
    }

    let Some(next_chapter) = app.chapters.get(current_index - 1) else {
        return;
    };
    let Some(manga) = app.selected_manga.as_ref() else {
        return;
    };

    app.prefetch_triggered = true;
    app.next_chapter_preloading = true;
    let _ = app
        .action_tx
        .send(Action::PreloadNextChapterFull(
            manga.title.clone(),
            next_chapter.title.clone(),
            next_chapter.id.clone(),
        ))
        .await;
}

async fn finish_current_chapter(app: &mut App) {
    let Some(current_index) = app.chapter_list_state.selected() else {
        return;
    };

    let finished_title = app
        .chapters
        .get(current_index)
        .map(|chapter| chapter.title.clone())
        .unwrap_or_else(|| "Chapter".to_string());

    if let (Some(chapter), Some(manga)) =
        (app.chapters.get(current_index), app.selected_manga.as_ref())
    {
        let _ = app
            .action_tx
            .send(Action::ToggleChapterRead(
                manga.id.clone(),
                manga.title.clone(),
                chapter.id.clone(),
                true,
            ))
            .await;
    }

    if current_index == 0 {
        app.popup_message = Some(format!("✓ {} complete · End of manga", finished_title));
        app.popup_timeout = notification_timeout(app);
        app.pet_level = app.pet_level.saturating_add(1);
        app.current_screen = CurrentScreen::MangaDetails;
        return;
    }

    // Stop page workers from the completed chapter before replacing reader state.
    app.preload_cancel_token
        .store(true, std::sync::atomic::Ordering::Relaxed);

    let next_index = current_index - 1;
    let Some(next_chapter) = app.chapters.get(next_index).cloned() else {
        return;
    };
    let manga_title = app.selected_manga.as_ref().map(|manga| manga.title.clone());

    app.chapter_list_state.select(Some(next_index));
    app.reader_chapter_title = Some(next_chapter.title.clone());
    app.current_page = 0;
    app.reader_scroll_y = 0;
    app.reader_zoom = 1.0;
    app.processed_image_cache = None;
    app.prefetch_triggered = false;
    app.next_chapter_preloading = false;
    app.popup_message = Some(format!(
        "✓ {} complete · Now reading {}",
        finished_title, next_chapter.title
    ));
    app.popup_timeout = notification_timeout(app);

    let fully_preloaded = app
        .next_chapter_images
        .take()
        .filter(|(chapter_id, _, _, _)| chapter_id == &next_chapter.id);

    if let Some((_, _, paths, images)) = fully_preloaded {
        if !paths.is_empty() && images.len() == paths.len() && images.iter().all(Option::is_some) {
            app.reader_pages = paths;
            app.reader_images = images;
            app.reader_loading = false;
        } else if !paths.is_empty() {
            app.reader_loading = true;
            let _ = app.action_tx.send(Action::InjectCachedReader(paths)).await;
        } else if let Some(title) = manga_title {
            app.reader_loading = true;
            let _ = app
                .action_tx
                .send(Action::LoadReader(
                    title,
                    next_chapter.title.clone(),
                    next_chapter.id.clone(),
                ))
                .await;
        }
    } else {
        let cached_urls = app
            .next_chapter_cache
            .take()
            .filter(|(chapter_id, _)| chapter_id == &next_chapter.id)
            .map(|(_, urls)| urls);

        app.reader_loading = true;
        if let Some(urls) = cached_urls {
            let _ = app.action_tx.send(Action::InjectCachedReader(urls)).await;
        } else if let Some(title) = manga_title {
            let _ = app
                .action_tx
                .send(Action::LoadReader(
                    title,
                    next_chapter.title.clone(),
                    next_chapter.id.clone(),
                ))
                .await;
        }
    }
}

async fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    event_rx: mpsc::Receiver<AppEvent>,
) -> io::Result<()>
where
    std::io::Error: From<<B as Backend>::Error>,
{
    let mut reader = EventStream::new();
    let mut app_events = ReceiverStream::new(event_rx);

    let (tick_tx, mut tick_rx) = mpsc::channel(1);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            if tick_tx.send(AppEvent::Tick).await.is_err() {
                break;
            }
        }
    });

    loop {
        terminal.draw(|f| ui::render(f, app))?;

        tokio::select! {
            Some(Ok(event)) = reader.next() => {
                if let Event::Key(key) = event {
                    if key.kind != crossterm::event::KeyEventKind::Press { continue; }
                    match app.current_screen {
                        CurrentScreen::Splash => {
                            app.current_screen = CurrentScreen::Main;
                        }
                        CurrentScreen::Main => match app.input_mode {
                            crate::app::InputMode::Normal => {

                                match key.code {
                                KeyCode::Char('p') | KeyCode::Char('P') => {
                                    if let Some(tx) = &app.audio_tx {
                                        let _ = tx.send(crate::app::AudioCommand::Toggle);
                                        app.is_music_playing = !app.is_music_playing;
                                    }
                                }
                                KeyCode::Char('S') => {
                                    if let Some(tx) = &app.audio_tx {
                                        let _ = tx.send(crate::app::AudioCommand::Stop);
                                        app.is_music_playing = false;
                                    }
                                }
                                KeyCode::Char(':') => {
                                    app.input_mode = crate::app::InputMode::Command;
                                    app.command_input.clear();
                                }
                                KeyCode::Char('q') => {
                                    app.current_screen = CurrentScreen::Exiting;
                                    return Ok(());
                                }
                                KeyCode::Char('/') => {
                                    app.main_tab = 2; // Search
                                    app.input_mode = crate::app::InputMode::Editing;

                                }
                                KeyCode::Char('s') => { app.main_tab = 3; }
                                KeyCode::Char('1') => {
                                    app.main_tab = 0;
                                    app.active_pane = 1;
                                }
                                KeyCode::Char('2') => {
                                    app.main_tab = 1;
                                    let _ = app.action_tx.try_send(Action::LoadHistory);
                                }
                                KeyCode::Char('3') => {
                                    app.main_tab = 2;
                                }
                                KeyCode::Char('4') => {
                                    app.main_tab = 3;
                                }
                                KeyCode::Char('j') | KeyCode::Down => {
                                    if app.main_tab == 2 {
                                        if app.active_pane == 1 {
                                            let i = match app.filter_list_state.selected() {
                                                Some(i) => if i >= 5 { 0 } else { i + 1 },
                                                None => 0,
                                            };
                                            app.filter_list_state.select(Some(i));
                                        } else {
                                            app.next_search_result();
                                        }
                                    } else if app.main_tab == 1 {
                                        let i = match app.history_list_state.selected() {
                                            Some(i) => if i >= app.history.len().saturating_sub(1) { i } else { i + 1 },
                                            None => 0,
                                        };
                                        app.history_list_state.select(Some(i));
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
                                    if app.main_tab == 2 {
                                        if app.active_pane == 1 {
                                            let i = match app.filter_list_state.selected() {
                                                Some(i) => if i == 0 { 5 } else { i - 1 },
                                                None => 0,
                                            };
                                            app.filter_list_state.select(Some(i));
                                        } else {
                                            app.previous_search_result();
                                        }
                                    } else if app.main_tab == 1 {
                                        let i = match app.history_list_state.selected() {
                                            Some(i) => if i == 0 { 0 } else { i - 1 },
                                            None => 0,
                                        };
                                        app.history_list_state.select(Some(i));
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
                                    if app.main_tab == 2 {
                                        if let Some(i) = app.search_list_state.selected() {
                                            if let Some(manga) = app.search_results.get(i) {
                                                let _ = app.action_tx.send(Action::ToggleBookmark(manga.id.clone(), manga.title.clone())).await;
                                            }
                                        }
                                    } else if app.main_tab == 1 {
                                        if let Some(i) = app.history_list_state.selected() {
                                            if let Some(manga) = app.history.get(i) {
                                                let _ = app.action_tx.send(Action::ToggleBookmark(manga.manga_id.clone(), manga.title.clone())).await;
                                            }
                                        }
                                    } else if app.main_tab == 0 && app.active_pane == 1 {
                                        if let Some(i) = app.library_list_state.selected() {
                                            if let Some(b) = app.bookmarks.get(i) {
                                                let _ = app.action_tx.send(Action::ToggleBookmark(b.manga_id.clone(), b.title.clone())).await;
                                            }
                                        }
                                    }
                                }
                                KeyCode::Char('E') => {
                                    if app.main_tab == 0 {
                                        let _ = app.action_tx.send(Action::ExportBookmarks).await;
                                    }
                                }
                                KeyCode::Char('I') => {
                                    if app.main_tab == 0 {
                                        let _ = app.action_tx.send(Action::ImportBookmarks).await;
                                    }
                                }
                                KeyCode::Char('h') | KeyCode::Left => {
                                    if app.main_tab == 0 {
                                        app.active_pane = 1;
                                        if app.library_list_state.selected().is_none() && !app.bookmarks.is_empty() {
                                            app.library_list_state.select(Some(0));
                                        }
                                    } else if app.main_tab == 2 {
                                        app.active_pane = 1;
                                        if app.filter_list_state.selected().is_none() {
                                            app.filter_list_state.select(Some(0));
                                        }
                                    }
                                }
                                KeyCode::Char('l') | KeyCode::Right => {
                                    if app.main_tab == 0 {
                                        app.active_pane = 2;
                                        if app.downloads_list_state.selected().is_none() && !app.downloaded_files.is_empty() {
                                            app.downloads_list_state.select(Some(0));
                                        }
                                    } else if app.main_tab == 2 {
                                        app.active_pane = 2;
                                        if app.search_list_state.selected().is_none() && !app.search_results.is_empty() {
                                            app.search_list_state.select(Some(0));
                                        }
                                    }
                                }
                                KeyCode::Char('X') => {
                                    if app.main_tab == 0 {
                                        if app.active_pane == 1 {
                                            if let Some(i) = app.library_list_state.selected() {
                                                if let Some(b) = app.bookmarks.get(i) {
                                                    let _ = app.action_tx.send(Action::ToggleBookmark(b.manga_id.clone(), b.title.clone())).await;
                                                }
                                            }
                                        } else if app.active_pane == 2 {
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
                                }
                                KeyCode::Tab => {
                                    if app.main_tab == 0 {
                                        app.active_pane = if app.active_pane == 1 { 2 } else { 1 };
                                        if app.active_pane == 2 && app.downloads_list_state.selected().is_none() && !app.downloaded_files.is_empty() {
                                            app.downloads_list_state.select(Some(0));
                                        }
                                        if app.active_pane == 1 && app.library_list_state.selected().is_none() && !app.bookmarks.is_empty() {
                                            app.library_list_state.select(Some(0));
                                        }
                                    } else if app.main_tab == 2 {
                                        app.active_pane = if app.active_pane == 1 { 2 } else { 1 };
                                        if app.active_pane == 1 && app.filter_list_state.selected().is_none() {
                                            app.filter_list_state.select(Some(0));
                                        }
                                        if app.active_pane == 2 && app.search_list_state.selected().is_none() && !app.search_results.is_empty() {
                                            app.search_list_state.select(Some(0));
                                        }
                                    }
                                }

                                KeyCode::Char('m') => {
                                    if app.main_tab == 3 {
                                        app.music_input_open = true;
                                        app.input_mode = crate::app::InputMode::MusicPath;
                                        app.music_input_value = app.config.local_music_path.clone();
                                    }
                                }
                                KeyCode::Char('G') => {
                                    app.glitch_mode = !app.glitch_mode;
                                }
                                KeyCode::Char('r') | KeyCode::Enter => {
                                    if app.main_tab == 0 {
                                        if app.active_pane == 1 {
                                            // Bookmarks selection
                                            if let Some(i) = app.library_list_state.selected() {
                                                if let Some(b) = app.bookmarks.get(i) {
                                                    app.pending_manga_id = Some(b.manga_id.clone());
                                                    app.selected_manga = None;
                                                    app.chapters.clear();
                                                    app.image_state = None;
                                                    app.current_screen = CurrentScreen::MangaDetails;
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
                                                        app.selected_manga = None;
                                                        let _ = app.action_tx.send(Action::LoadReader(parts[0].to_string(), parts[1].to_string(), "".to_string())).await;
                                                    }
                                                }
                                            }
                                        }
                                    } else if app.main_tab == 1 {
                                        if let Some(i) = app.history_list_state.selected() {
                                            if let Some(b) = app.history.get(i) {
                                                app.pending_manga_id = Some(b.manga_id.clone());
                                                app.selected_manga = None;
                                                app.chapters.clear();
                                                app.image_state = None;
                                                app.current_screen = CurrentScreen::MangaDetails;
                                                let _ = app.action_tx.send(Action::LoadMangaDetails(b.manga_id.clone())).await;
                                            }
                                        }
                                    } else if app.main_tab == 2 {
                                        if app.active_pane == 1 {
                                            if let Some(i) = app.filter_list_state.selected() {
                                                let filters = ["Any", "Action", "Romance", "Fantasy", "Sci-Fi", "Horror"];
                                                app.search_filter = filters[i].to_string();
                                                app.is_searching = true;
                                                app.search_results.clear();
                                                if app.offline_mode {
                                                    app.is_searching = false;
                                                    app.popup_message = Some("Offline Mode is active".to_string());
                                                    app.popup_timeout = Some(60);
                                                } else {
                                                    let _ = app.action_tx.try_send(Action::Search(app.search_query.clone(), app.search_filter.clone()));
                                                }
                                                app.active_pane = 2;
                                                if app.search_list_state.selected().is_none() {
                                                    app.search_list_state.select(Some(0));
                                                }
                                            }
                                        } else {
                                            if let Some(i) = app.search_list_state.selected() {
                                                if let Some(manga) = app.search_results.get(i) {
                                                    app.pending_manga_id = Some(manga.id.clone());
                                                    app.selected_manga = None;
                                                    app.chapters.clear();
                                                    app.image_state = None;
                                                    app.current_screen = CurrentScreen::MangaDetails;
                                                    let _ = app.action_tx.send(Action::LoadMangaDetails(manga.id.clone())).await;
                                                }
                                            }
                                        }
                                    }
                                }
                                _ => {}
                            }
                            },
                            crate::app::InputMode::MusicPath => match key.code {
                                KeyCode::Enter => {
                                    app.config.local_music_path = app.music_input_value.clone();
                                    if let Err(error) = app.config.save() {
                                        app.popup_message = Some(format!("Could not save settings: {error}"));
                                        app.popup_timeout = notification_timeout(app);
                                    }
                                    app.music_input_open = false;
                                    app.input_mode = crate::app::InputMode::Normal;

                                    // Spawn new audio thread
                                    if let Some(tx) = &app.audio_tx {
                                        let _ = tx.send(crate::app::AudioCommand::Play(app.config.local_music_path.clone()));
                                        app.is_music_playing = true;
                                    }
                                }
                                KeyCode::Char(c) => {
                                    app.music_input_value.push(c);
                                }
                                KeyCode::Backspace => {
                                    app.music_input_value.pop();
                                }
                                KeyCode::Esc => {
                                    app.music_input_open = false;
                                    app.input_mode = crate::app::InputMode::Normal;
                                }
                                _ => {}
                            },
                            crate::app::InputMode::Editing => match key.code {
                                KeyCode::Enter => {
                                    if !app.search_query.is_empty() {
                                        app.is_searching = true;
                                        app.search_results.clear();
                                        app.search_list_state.select(None);
                                        if app.offline_mode {
                                            app.is_searching = false;
                                            app.popup_message = Some("Offline Mode is active".to_string());
                                            app.popup_timeout = Some(60);
                                        } else {
                                            let _ = app.action_tx.send(Action::Search(app.search_query.clone(), app.search_filter.clone())).await;
                                        }
                                    }
                                    app.input_mode = crate::app::InputMode::Normal;
                                    app.active_pane = 2; // Switch to results pane after searching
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
                            crate::app::InputMode::Command => match key.code {
                                KeyCode::Enter => {
                                    let cmd = app.command_input.trim();
                                    if cmd == "q" || cmd == "wq" {
                                        app.current_screen = CurrentScreen::Exiting;
                                        return Ok(());
                                    } else if cmd == "w" {
                                        let _ = app.config.save();
                                        app.popup_message = Some("Settings saved".to_string());
                                        app.popup_timeout = Some(30);
                                    }
                                    app.input_mode = crate::app::InputMode::Normal;
                                    app.command_input.clear();
                                }
                                KeyCode::Char(c) => {
                                    app.command_input.push(c);
                                }
                                KeyCode::Backspace => {
                                    app.command_input.pop();
                                }
                                KeyCode::Esc => {
                                    app.input_mode = crate::app::InputMode::Normal;
                                    app.command_input.clear();
                                }
                                _ => {}
                            },
                        },
                        CurrentScreen::MangaDetails => {
                            if app.popup_message.is_some() {
                                app.popup_message = None;
                                app.popup_timeout = None;
                                continue;
                            }
                            match key.code {
                            KeyCode::Char('q') => {
                                app.current_screen = CurrentScreen::Main;
                                app.selected_manga = None;
                                app.chapters.clear();
                                app.image_state = None;
                                if app.main_tab == 1 {
                                    app.active_pane = 2;
                                }
                            }
                            KeyCode::Char('1') => {
                                app.current_screen = CurrentScreen::Main;
                                app.main_tab = 0;
                                app.active_pane = 1;
                            }
                            KeyCode::Esc => {
                                if app.visual_selection_start.is_some() {
                                    app.visual_selection_start = None;
                                } else {
                                    app.current_screen = CurrentScreen::Main;
                                    app.selected_manga = None;
                                    app.chapters.clear();
                                    app.image_state = None;
                                    if app.main_tab == 1 {
                                        app.active_pane = 2;
                                    }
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

                                if app.selected_manga.is_some() {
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
                                    if let Some(manga) = &app.selected_manga {
                                        let _ = app.action_tx.send(Action::ToggleChaptersRead(manga.id.clone(), manga.title.clone(), to_update, !first_read)).await;
                                    }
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

                                            let _ = app.action_tx.send(Action::ToggleChaptersRead(manga.id.clone(), manga.title.clone(), to_update, true)).await;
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

                                        let _ = app.action_tx.send(Action::ToggleChaptersRead(manga.id.clone(), manga.title.clone(), to_update, true)).await;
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
                                if !app.chapters.is_empty() {
                                    let i = match app.chapter_list_state.selected() {
                                        Some(i) => (i + 10).min(app.chapters.len() - 1),
                                        None => 0,
                                    };
                                    app.chapter_list_state.select(Some(i));
                                }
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
                                    for (index, ch) in app.chapters.iter().enumerate().rev() {
                                        if !app.read_chapters.contains(&ch.id) {
                                            unread_ch = Some((index, ch.clone()));
                                            break;
                                        }
                                    }
                                    if let Some((index, ch)) = unread_ch {
                                        app.chapter_list_state.select(Some(index));
                                        app.current_screen = CurrentScreen::Reader;
                                        app.reader_loading = true;
                                        app.reader_images.clear();
                                        app.reader_scroll_y = 0;
                                        app.reader_zoom = 1.0;
                                        app.popup_message = None;
                                        app.popup_timeout = None;
                                        if let Some(manga) = &app.selected_manga {
                                            app.reader_chapter_title = Some(ch.title.clone());
                                            app.reader_manga_title = Some(manga.title.clone());
                                            let _ = app.action_tx.send(Action::LoadReader(manga.title.clone(), ch.title.clone(), ch.id.clone())).await;
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('r') | KeyCode::Enter => {
                                if let Some(i) = app.chapter_list_state.selected() {
                                    if let Some(chapter) = app.chapters.get(i) {
                                        if let Some(manga) = &app.selected_manga {
                                            let title = manga.title.clone();
                                            let ch_num = chapter.title.clone();
                                            app.reader_loading = true;
                                            app.reader_images.clear();
                                            app.processed_image_cache = None;
                                            app.reader_scroll_y = 0;
                                            app.reader_zoom = 1.0;
                                            app.current_screen = CurrentScreen::Reader;
                                            app.popup_message = None;
                                            app.popup_timeout = None;
                                            app.reader_chapter_title = Some(ch_num.clone());
                                            app.reader_manga_title = Some(title.clone());

                                            let _ = app.action_tx.send(Action::LoadReader(title, ch_num, chapter.id.clone())).await;
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('d') => {
                                if let Some(i) = app.chapter_list_state.selected() {
                                    if let Some(chapter) = app.chapters.get(i) {
                                        if let Some(_manga) = &app.selected_manga {
                                            let is_downloaded = app.downloaded_chapters.contains(&chapter.title);
                                            if !is_downloaded {
                                                let title = app.selected_manga.as_ref().unwrap().title.clone();
                                                let ch_num = chapter.title.clone();

                                                app.download_queue.push_back((title.clone(), ch_num.clone(), chapter.id.clone()));
                                                if !app.is_downloading {
                                                    app.is_downloading = true;
                                                    let (t, n, id) = app.download_queue.pop_front().unwrap();
                                                    let _ = app.action_tx.send(Action::DownloadChapter(t, n, id)).await;
                                                } else {
                                                    app.popup_message = Some(format!("Queued: {} {}", title, ch_num));
                                                    app.popup_timeout = Some(60);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                            }
                        },
                        CurrentScreen::Reader => match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => {
                                if app.selected_manga.is_none() {
                                    app.current_screen = CurrentScreen::Main;
                                    app.main_tab = 0;
                                    app.active_pane = 2; // Downloads pane
                                } else {
                                    app.current_screen = CurrentScreen::MangaDetails;
                                }
                                app.preload_cancel_token.store(true, std::sync::atomic::Ordering::Relaxed);
                                app.reader_images.clear();
                                app.processed_image_cache = None;
                                app.reader_pages.clear();
                                app.current_page = 0;
                                app.reader_loading = false;
                            }
                            KeyCode::Char('z') => {
                                app.zen_mode = !app.zen_mode;
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('n') => {
                                app.night_mode = !app.night_mode;
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('g') => {
                                app.glitch_mode = !app.glitch_mode;
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('o') => {
                                app.offline_mode = !app.offline_mode;
                            }
                            KeyCode::Char('1') => {
                                app.current_screen = CurrentScreen::Main;
                                app.main_tab = 0;
                                app.active_pane = 1;
                                app.preload_cancel_token.store(true, std::sync::atomic::Ordering::Relaxed);
                                app.reader_images.clear();
                                app.processed_image_cache = None;
                                app.reader_pages.clear();
                                app.current_page = 0;
                                app.reader_loading = false;
                            }
                            KeyCode::Char(' ') => {
                                if !app.reader_loading && app.current_page < app.reader_images.len() && app.reader_images[app.current_page].is_some() {
                                    let img = app.reader_images[app.current_page].as_ref().unwrap();
                                    let iw = img.width() as f32;
                                    let cw = app.picker.font_size().width as f32;
                                    let ch = app.picker.font_size().height as f32;
                                    let term_w = (crossterm::terminal::size().map(|s| s.0).unwrap_or(80) as f32) * cw;
                                    let term_h = (crossterm::terminal::size().map(|s| s.1).unwrap_or(24).saturating_sub(2) as f32) * ch;

                                    let ih = img.height() as f32;
                                    let mut crop_h;
                                    if app.config.view_mode == "width" {
                                        let crop_w = iw / app.reader_zoom;
                                        crop_h = crop_w * (term_h / term_w);
                                    } else {
                                        let img_aspect = iw / ih;
                                        let term_aspect = term_w / term_h;
                                        if img_aspect > term_aspect {
                                            let crop_w = iw / app.reader_zoom;
                                            crop_h = crop_w * (term_h / term_w);
                                        } else {
                                            crop_h = ih / app.reader_zoom;
                                        }
                                    }

                                    if crop_h > ih { crop_h = ih; }
                                    if crop_h < 1.0 { crop_h = 1.0; }

                                    let scroll_amount = (crop_h * 0.8) as u32;

                                    let is_fit = app.config.view_mode == "fit" && app.reader_zoom <= 1.0;
                                    let remaining = img.height().saturating_sub(app.reader_scroll_y + (crop_h as u32));
                                    let threshold = (crop_h as u32 / 15).max(10); // Don't bother scrolling if less than ~7% of the viewport is left
                                    let can_scroll = remaining > threshold;

                                    if !is_fit && can_scroll {
                                        app.reader_scroll_y += scroll_amount;
                                        app.processed_image_cache = None;
                                    } else {
                                        // Reached bottom or in fit mode, move to next page
                                        if app.current_page + 1 < app.reader_pages.len() {
                                            app.current_page += 1;
                                            app.reader_scroll_y = 0;
                                            app.reader_zoom = 1.0;
                                            app.processed_image_cache = None;

                                            if app.reader_images[app.current_page].is_none() {
                                                app.reader_loading = true;
                                            }

                                            prefetch_next_chapter(app).await;
                                        } else {
                                            finish_current_chapter(app).await;
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('l') | KeyCode::Right => {
                                if !app.reader_loading {
                                    if app.current_page + 1 < app.reader_pages.len() {
                                        app.current_page += 1;
                                        app.reader_scroll_y = 0;
                                        app.reader_zoom = 1.0;
                                        app.processed_image_cache = None;

                                        if app.reader_images[app.current_page].is_none() {
                                            app.reader_loading = true;
                                        }

                                        prefetch_next_chapter(app).await;
                                    } else {
                                        finish_current_chapter(app).await;
                                    }
                                }
                            }
                            KeyCode::Char('h') | KeyCode::Left => {
                                if !app.reader_loading && app.current_page > 0 {
                                    app.current_page -= 1;
                                    app.reader_scroll_y = 0;
                                    app.reader_zoom = 1.0;
                                    app.processed_image_cache = None;

                                    if app.reader_images[app.current_page].is_none() {
                                        app.reader_loading = true;
                                    }
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                if !app.reader_loading && app.current_page < app.reader_images.len() && app.reader_images[app.current_page].is_some() {
                                    let img = app.reader_images[app.current_page].as_ref().unwrap();
                                    let iw = img.width() as f32;
                                    let cw = app.picker.font_size().width as f32;
                                    let ch = app.picker.font_size().height as f32;
                                    let term_w = (crossterm::terminal::size().map(|s| s.0).unwrap_or(80) as f32) * cw;
                                    let term_h = (crossterm::terminal::size().map(|s| s.1).unwrap_or(24).saturating_sub(2) as f32) * ch;

                                    let ih = img.height() as f32;
                                    let mut crop_h;
                                    if app.config.view_mode == "width" {
                                        let crop_w = iw / app.reader_zoom;
                                        crop_h = crop_w * (term_h / term_w);
                                    } else {
                                        let img_aspect = iw / ih;
                                        let term_aspect = term_w / term_h;
                                        if img_aspect > term_aspect {
                                            let crop_w = iw / app.reader_zoom;
                                            crop_h = crop_w * (term_h / term_w);
                                        } else {
                                            crop_h = ih / app.reader_zoom;
                                        }
                                    }
                                    if crop_h > ih { crop_h = ih; }
                                    if crop_h < 1.0 { crop_h = 1.0; }
                                    app.reader_scroll_y = app.reader_scroll_y.saturating_sub((crop_h * 0.5) as u32);
                                    app.processed_image_cache = None;
                                }
                            }
                            KeyCode::Char('j') | KeyCode::Down => {
                                if !app.reader_loading && app.current_page < app.reader_images.len() && app.reader_images[app.current_page].is_some() {
                                    let img = app.reader_images[app.current_page].as_ref().unwrap();
                                        let iw = img.width() as f32;
                                        let cw = app.picker.font_size().width as f32;
                                        let ch = app.picker.font_size().height as f32;
                                        let term_w = (crossterm::terminal::size().map(|s| s.0).unwrap_or(80) as f32) * cw;
                                        let term_h = (crossterm::terminal::size().map(|s| s.1).unwrap_or(24).saturating_sub(2) as f32) * ch;

                                        let ih = img.height() as f32;
                                        let mut crop_h;
                                        if app.config.view_mode == "width" {
                                            let crop_w = iw / app.reader_zoom;
                                            crop_h = crop_w * (term_h / term_w);
                                        } else {
                                            let img_aspect = iw / ih;
                                            let term_aspect = term_w / term_h;
                                            if img_aspect > term_aspect {
                                                let crop_w = iw / app.reader_zoom;
                                                crop_h = crop_w * (term_h / term_w);
                                            } else {
                                                crop_h = ih / app.reader_zoom;
                                            }
                                        }
                                        if crop_h > ih { crop_h = ih; }
                                        if crop_h < 1.0 { crop_h = 1.0; }
                                        if app.reader_scroll_y + (crop_h as u32) < img.height() {
                                            app.reader_scroll_y += (crop_h * 0.5) as u32;
                                            app.processed_image_cache = None;
                                        }
                                }
                            }
                            KeyCode::Char('+') | KeyCode::Char('=') => {
                                app.reader_zoom *= 1.2;
                                if app.reader_zoom > 5.0 { app.reader_zoom = 5.0; }
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('-') | KeyCode::Char('_') => {
                                app.reader_zoom /= 1.2;
                                if app.reader_zoom < 0.2 { app.reader_zoom = 0.2; }
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('f') => {
                                if app.config.view_mode == "fit" {
                                    app.config.view_mode = "width".to_string();
                                } else {
                                    app.config.view_mode = "fit".to_string();
                                }
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char('G') => {
                                app.glitch_mode = !app.glitch_mode;
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('b') => {
                                if let Some(manga) = &app.selected_manga {
                                    let _ = app.action_tx.send(Action::ToggleBookmark(manga.id.clone(), manga.title.clone())).await;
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
                    AppEvent::PopupMessage(msg) => {
                        app.popup_message = Some(msg);
                        app.popup_timeout = Some(40);
                    }
                    AppEvent::HistoryLoaded(hist) => {
                        app.history = hist;
                        if !app.history.is_empty() {
                            app.history_list_state.select(Some(0));
                        }
                    }
                    AppEvent::SearchResults(results) => {
                        app.search_results = results;
                        app.is_searching = false;
                        if !app.search_results.is_empty() {
                            app.search_list_state.select(Some(0));
                        }
                    }
                    AppEvent::CoverDownloaded(bytes) => {
                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                            app.cover_width = Some(dyn_img.width());
                            app.cover_height = Some(dyn_img.height());
                            app.image_state = Some(app.picker.new_resize_protocol(dyn_img));
                        }
                    }
                    AppEvent::BookmarksLoaded(bmarks) => {
                        app.bookmarks = bmarks;
                        if app.library_list_state.selected().is_none() && !app.bookmarks.is_empty() {
                            app.library_list_state.select(Some(0));
                        }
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
                    AppEvent::DownloadComplete(manga_title, chapter_num) => {
                        app.downloaded_chapters.insert(chapter_num.clone());
                        let msg = format!("Downloaded: {} - {}", manga_title, chapter_num);
                        app.popup_message = Some(msg);
                        app.popup_timeout = if app.config.notification_timeout_secs == 0 { None } else { Some(app.config.notification_timeout_secs * 20) };
                        app.download_status = None;

                        // Process the next item in the queue if any
                        if let Some((next_title, next_ch, next_id)) = app.download_queue.pop_front() {
                            let _ = app.action_tx.send(Action::DownloadChapter(next_title, next_ch, next_id)).await;
                        } else {
                            app.is_downloading = false;
                        }

                        // Refresh the downloads tab
                        let _ = app.action_tx.try_send(Action::LoadDownloads);
                    }
                    AppEvent::DownloadError(err) => {
                        app.download_status = Some(format!("Error: {}", err));
                        if app.reader_loading {
                            app.reader_loading = false;
                            app.popup_message = Some(format!("Error loading image: {}", err));
                            app.popup_timeout = if app.config.notification_timeout_secs == 0 { None } else { Some(app.config.notification_timeout_secs * 20) };
                        }

                    }
                    AppEvent::DownloadsLoaded(downloads) => {
                        app.downloaded_files = downloads;
                    }
                    AppEvent::ReaderPagesLoaded(urls) => {
                        app.reader_pages = urls;
                        app.current_page = 0;
                        app.reader_images = vec![None; app.reader_pages.len()];
                        // Ensure we're on the Reader screen
                        app.current_screen = CurrentScreen::Reader;
                        if !app.reader_pages.is_empty() {
                            app.preload_cancel_token.store(true, std::sync::atomic::Ordering::Relaxed);
                            let new_token = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                            app.preload_cancel_token = new_token.clone();
                            let to_preload: Vec<(usize, String)> = app.reader_pages.iter().enumerate().map(|(i, url)| (i, url.clone())).collect();
                            let _ = app.action_tx.send(Action::PreloadPages(to_preload, new_token)).await;
                            app.reader_loading = true; // Wait for the first image to decode
                            app.prefetch_triggered = false;
                            app.next_chapter_images = None;
                            app.next_chapter_preloading = false;

                            // Trigger prefetching for the next chronological chapter
                            if let Some(i) = app.chapter_list_state.selected() {
                                if i > 0 {
                                    if let Some(next_chap) = app.chapters.get(i - 1) {
                                        let _ = app.action_tx.send(Action::PreloadNextChapter(next_chap.id.clone())).await;
                                    }
                                }
                            }
                        } else {
                            app.reader_loading = false;
                            app.popup_message = Some("No pages found for this chapter.".to_string());
                            app.popup_timeout = if app.config.notification_timeout_secs == 0 { None } else { Some(app.config.notification_timeout_secs * 20) };
                            app.current_screen = CurrentScreen::MangaDetails;
                        }
                    }
                    AppEvent::NextChapterPreloaded(chapter_id, urls) => {
                        app.next_chapter_cache = Some((chapter_id, urls));
                    }
                    AppEvent::NextChapterFullyPreloaded(chapter_id, chapter_title, local_paths, images) => {
                        let expected_id = app
                            .chapter_list_state
                            .selected()
                            .and_then(|index| index.checked_sub(1))
                            .and_then(|index| app.chapters.get(index))
                            .map(|chapter| chapter.id.as_str());
                        if expected_id == Some(chapter_id.as_str()) {
                            app.next_chapter_images = if local_paths.is_empty() {
                                None
                            } else {
                                Some((chapter_id, chapter_title, local_paths, images))
                            };
                            app.next_chapter_preloading = false;
                        }
                    }
                    AppEvent::PagePreloaded(index, _url, local_path) => {
                        if index < app.reader_pages.len() {
                            app.reader_pages[index] = local_path;
                        }
                    }
                    AppEvent::PageImageLoaded(index, img) => {
                        if index < app.reader_images.len() {
                            app.reader_images[index] = Some(img);
                            if index == app.current_page {
                                app.reader_loading = false;
                                app.processed_image_cache = None;
                            }
                        }
                    }

                    AppEvent::Tick => {
                        app.tick_count += 1;
                        if let Some(t) = app.popup_timeout {
                            if t > 0 {
                                app.popup_timeout = Some(t - 1);
                            } else {
                                app.popup_timeout = None;
                                app.popup_message = None;
                            }
                        }
                        for p in &mut app.particles {
                            p.y += p.speed_y;
                            p.phase += 0.05;
                            p.x += p.speed_x + p.phase.sin() * 0.1;

                            // Wrap around
                            if p.y > 60.0 {
                                p.y = -2.0;
                            }
                            if p.x > 200.0 {
                                p.x = -2.0;
                            }
                        }
                    }
                    AppEvent::MangaDetailsLoaded(manga) => {
                        // Only process if this is still the manga we are trying to view
                        if Some(&manga.id) == app.pending_manga_id.as_ref() {
                            app.popup_message = None;
                            app.popup_timeout = None;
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
            Some(tick) = tick_rx.recv() => {
                if let AppEvent::Tick = tick {
                    app.tick_count += 1;
                    if app.current_screen == CurrentScreen::Reader && !app.reader_loading && app.tick_count % 20 == 0 {
                        // Preloading is now fully handled in ReaderPagesLoaded
                    }
                }
            }
        }
    }
}
