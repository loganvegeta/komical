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
use app::{
    Action, App, AppEvent, CurrentScreen, LatestChapter, LibrarySummary, TAB_DISCOVER, TAB_HISTORY,
    TAB_LATEST, TAB_LIBRARY, TAB_SETTINGS,
};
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

    // Load initial bookmarks and downloads
    let _ = action_tx.send(Action::LoadBookmarks).await;
    let _ = action_tx.send(Action::LoadDownloads).await;
    let _ = action_tx.send(Action::LoadHistory).await;
    let _ = action_tx.send(Action::LoadPositions).await;
    let _ = action_tx.send(Action::RefreshBookmarkedChapters).await;
    let _ = action_tx
        .send(Action::Search(api::SearchRequest {
            page: 1,
            ..Default::default()
        }))
        .await;
    let _ = action_tx.send(Action::CleanupCache).await;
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
                Action::Search(request) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        match client_clone.search_manga(&request).await {
                            Ok(page) => {
                                let _ = tx.send(AppEvent::SearchResults(page)).await;
                            }
                            Err(error) => {
                                let _ = tx
                                    .send(AppEvent::SearchFailed(
                                        request,
                                        format!("Discover failed: {error}"),
                                    ))
                                    .await;
                            }
                        }
                    });
                }
                Action::RefreshBookmarkedChapters => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    let bookmarks = db.get_bookmarks().unwrap_or_default();
                    let context: Vec<_> = bookmarks
                        .into_iter()
                        .map(|bookmark| {
                            let read = db.get_read_chapters(&bookmark.manga_id).unwrap_or_default();
                            let seen = db.get_latest_seen(&bookmark.manga_id).ok().flatten();
                            (bookmark, read, seen)
                        })
                        .collect();
                    tokio::spawn(async move {
                        let total = context.len();
                        let stream = futures::stream::iter(context.into_iter()).map(
                            |(bookmark, read, seen)| {
                                let client = client_clone.clone();
                                async move {
                                    let (manga, chapters) =
                                        client.get_manga(&bookmark.manga_id).await.ok()?;
                                    let latest = chapters.first();
                                    let unread_count = chapters
                                        .iter()
                                        .filter(|chapter| !read.contains(&chapter.id))
                                        .count();
                                    let summary = LibrarySummary {
                                        manga_id: bookmark.manga_id.clone(),
                                        cover_url: manga.cover_url,
                                        unread_count,
                                        latest_chapter_id: latest.map(|chapter| chapter.id.clone()),
                                        new_update: seen.as_ref().is_some_and(|old| {
                                            Some(old.as_str())
                                                != latest.map(|chapter| chapter.id.as_str())
                                        }),
                                        year: manga.year,
                                        status: manga.status,
                                    };
                                    let unread =
                                        chapters.iter().find(|chapter| !read.contains(&chapter.id));
                                    let item = unread.map(|unread| LatestChapter {
                                        manga_id: bookmark.manga_id,
                                        manga_title: bookmark.title,
                                        chapter_id: unread.id.clone(),
                                        chapter_title: unread.title.clone(),
                                        unread_count,
                                        is_new: seen.as_ref().is_some_and(|old| {
                                            Some(old.as_str())
                                                != latest.map(|chapter| chapter.id.as_str())
                                        }),
                                    });
                                    Some((summary, item))
                                }
                            },
                        );
                        let results = stream.buffer_unordered(4).collect::<Vec<_>>().await;
                        let failed = results.iter().filter(|result| result.is_none()).count();
                        if failed > 0 {
                            let _ = tx
                                .send(AppEvent::LatestRefreshFailed(format!(
                                    "Could not check {failed} of {total} bookmarked titles"
                                )))
                                .await;
                            return;
                        }
                        let (summaries, items): (Vec<_>, Vec<_>) =
                            results.into_iter().flatten().unzip();
                        let mut items: Vec<LatestChapter> = items.into_iter().flatten().collect();
                        items.sort_by_key(|item| (!item.is_new, item.manga_title.to_lowercase()));
                        let _ = tx.send(AppEvent::LibrarySummariesLoaded(summaries)).await;
                        let _ = tx.send(AppEvent::LatestChaptersLoaded(items)).await;
                    });
                }
                Action::RecordLatestSeen(entries) => {
                    for (manga_id, chapter_id) in entries {
                        let _ = db.record_latest_seen(&manga_id, &chapter_id);
                    }
                }
                Action::SavePosition(position) => {
                    let _ = db.save_position(&position);
                }
                Action::ClearPosition(manga_id) => {
                    let _ = db.clear_position(&manga_id);
                }
                Action::LoadPositions => {
                    let _ = event_tx_clone
                        .send(AppEvent::PositionsLoaded(
                            db.get_all_positions().unwrap_or_default(),
                        ))
                        .await;
                }
                Action::LoadPosition(manga_id) => {
                    let position = db.get_position(&manga_id).ok().flatten();
                    let _ = event_tx_clone
                        .send(AppEvent::PositionLoaded(manga_id, position))
                        .await;
                }
                Action::SaveProfile(profile) => {
                    let _ = db.save_profile(&profile);
                }
                Action::LoadProfile(manga_id) => {
                    if let Ok(profile) = db.get_profile(&manga_id) {
                        let _ = event_tx_clone.send(AppEvent::ProfileLoaded(profile)).await;
                    }
                }
                Action::FetchLibraryCover(id, url) => {
                    let tx = event_tx_clone.clone();
                    let client = client.clone();
                    tokio::spawn(async move {
                        if let Ok(bytes) = client.download_cover(&url).await {
                            let _ = tx.send(AppEvent::LibraryCoverLoaded(id, bytes)).await;
                        }
                    });
                }
                Action::ExportLibrary => {
                    let result = db
                        .backup(config::KomicalConfig::load())
                        .map_err(|error| error.to_string())
                        .and_then(|data| {
                            serde_json::to_vec_pretty(&data).map_err(|error| error.to_string())
                        })
                        .and_then(|bytes| {
                            std::fs::write("komical-backup.json", bytes)
                                .map_err(|error| error.to_string())
                        });
                    let message = match result {
                        Ok(()) => "Library exported to komical-backup.json".to_string(),
                        Err(error) => format!("Export failed: {error}"),
                    };
                    let _ = event_tx_clone.send(AppEvent::PopupMessage(message)).await;
                }
                Action::ImportLibrary => {
                    let result = std::fs::read("komical-backup.json")
                        .map_err(|error| error.to_string())
                        .and_then(|bytes| {
                            serde_json::from_slice::<db::LibraryBackup>(&bytes)
                                .map_err(|error| error.to_string())
                        })
                        .and_then(|mut backup| {
                            db.restore(&backup).map_err(|error| error.to_string())?;
                            // The current database connection is already tied to this path.
                            backup.config.base_path = config::KomicalConfig::load().base_path;
                            backup.config.save().map_err(|error| error.to_string())?;
                            Ok(backup.config)
                        });
                    let message = match result {
                        Ok(config) => {
                            let _ = event_tx_clone.send(AppEvent::ConfigLoaded(config)).await;
                            "Library imported".to_string()
                        }
                        Err(error) => format!("Import failed: {error}"),
                    };
                    let _ = event_tx_clone.send(AppEvent::PopupMessage(message)).await;
                    if let Ok(bookmarks) = db.get_bookmarks() {
                        let _ = event_tx_clone
                            .send(AppEvent::BookmarksLoaded(bookmarks))
                            .await;
                    }
                    let _ = event_tx_clone
                        .send(AppEvent::PositionsLoaded(
                            db.get_all_positions().unwrap_or_default(),
                        ))
                        .await;
                }
                Action::CleanupCache => {
                    let tx = event_tx_clone.clone();
                    tokio::spawn(async move {
                        let config = config::KomicalConfig::load();
                        let bytes = cleanup_cache(&config.cache_dir(), config.cache_limit_mb);
                        let _ = tx.send(AppEvent::CacheUsage(bytes)).await;
                    });
                }
                Action::ExportDiagnostics => {
                    let message = match export_diagnostics() {
                        Ok(()) => "Diagnostics saved to komical-diagnostics.txt".to_string(),
                        Err(error) => format!("Diagnostics failed: {error}"),
                    };
                    let _ = event_tx_clone.send(AppEvent::PopupMessage(message)).await;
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
                            .send(AppEvent::ReadHistoryLoaded(manga_id, read_history))
                            .await;
                    }
                    let _ = event_tx_clone.send(AppEvent::ReadStateChanged).await;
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
                            .send(AppEvent::ReadHistoryLoaded(manga_id, read_history))
                            .await;
                    }
                    let _ = event_tx_clone.send(AppEvent::ReadStateChanged).await;
                }
                Action::LoadReadHistory(manga_id) => {
                    if let Ok(read_history) = db.get_read_chapters(&manga_id) {
                        let _ = event_tx_clone
                            .send(AppEvent::ReadHistoryLoaded(manga_id, read_history))
                            .await;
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
                                .send(AppEvent::ReaderPagesLoaded(chapter_id.clone(), local_urls))
                                .await;
                            continue;
                        }
                    }

                    if !chapter_id.is_empty() {
                        if let Ok(urls) = client.get_chapter_pages(&chapter_id).await {
                            let _ = event_tx_clone
                                .send(AppEvent::ReaderPagesLoaded(chapter_id, urls))
                                .await;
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
                Action::PreloadPages(generation, mut urls, cancel_token) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        let config = config::KomicalConfig::load();
                        let temp_dir = std::env::temp_dir().join("komical_cache");
                        let _ = std::fs::create_dir_all(&temp_dir);

                        let process_page = |index: usize,
                                            url: String,
                                            generation: u64,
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
                                    if std::fs::write(&temp_path, &bytes).is_ok() {
                                        if let Some(path_str) = temp_path.to_str() {
                                            path_str.to_string()
                                        } else {
                                            return;
                                        }
                                    } else {
                                        let _ = tx
                                            .send(AppEvent::PageFailed(
                                                generation,
                                                index,
                                                "Could not save page image".into(),
                                            ))
                                            .await;
                                        return;
                                    }
                                } else {
                                    let _ = tx
                                        .send(AppEvent::PageFailed(
                                            generation,
                                            index,
                                            "Page download failed".into(),
                                        ))
                                        .await;
                                    return;
                                }
                            };

                            if cancel_token.load(std::sync::atomic::Ordering::Relaxed) {
                                return;
                            }
                            let _ = tx
                                .send(AppEvent::PagePreloaded(
                                    generation,
                                    index,
                                    url,
                                    local_path.clone(),
                                ))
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
                                    let _ = tx
                                        .send(AppEvent::PageImageLoaded(generation, index, img))
                                        .await;
                                }
                                Err(error) => {
                                    let _ = tx
                                        .send(AppEvent::PageFailed(
                                            generation,
                                            index,
                                            error.to_string(),
                                        ))
                                        .await;
                                }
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
                                process_page(
                                    index, url, generation, tx_ft, client_ft, temp_ft, cancel_ft,
                                )
                                .await;
                            });
                        }

                        let stream = futures::stream::iter(urls).map(|(index, url)| {
                            let tx = tx.clone();
                            let client_clone = client_clone.clone();
                            let temp_dir = temp_dir.clone();
                            let cancel_token = cancel_token.clone();
                            async move {
                                process_page(
                                    index,
                                    url,
                                    generation,
                                    tx,
                                    client_clone,
                                    temp_dir,
                                    cancel_token,
                                )
                                .await;
                            }
                        });
                        stream
                            .buffer_unordered(config.concurrent_downloads.max(1))
                            .collect::<Vec<()>>()
                            .await;
                    });
                }
                Action::InjectCachedReader(chapter_id, urls) => {
                    let _ = event_tx_clone
                        .send(AppEvent::ReaderPagesLoaded(chapter_id, urls))
                        .await;
                }
                Action::LoadMangaDetails(manga_id) => {
                    let tx = event_tx_clone.clone();
                    let client_clone = client.clone();
                    tokio::spawn(async move {
                        match client_clone.get_manga(&manga_id).await {
                            Ok((manga, chapters)) => {
                                let _ = tx.send(AppEvent::MangaDetailsLoaded(manga)).await;
                                let _ = tx.send(AppEvent::ChaptersLoaded(manga_id, chapters)).await;
                            }
                            Err(error) => {
                                let _ = tx
                                    .send(AppEvent::MangaDetailsFailed(manga_id, error.to_string()))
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

fn cleanup_cache(path: &std::path::Path, limit_mb: u64) -> u64 {
    let limit = limit_mb.saturating_mul(1024 * 1024);
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            if !metadata.is_file() {
                return None;
            }
            Some((entry.path(), metadata.len(), metadata.modified().ok()))
        })
        .collect();
    let mut used: u64 = files.iter().map(|(_, size, _)| size).sum();
    files.sort_by_key(|(_, _, modified)| *modified);
    for (file, size, _) in files {
        if used <= limit {
            break;
        }
        if std::fs::remove_file(file).is_ok() {
            used = used.saturating_sub(size);
        }
    }
    used
}

fn export_diagnostics() -> std::io::Result<()> {
    let config = config::KomicalConfig::load();
    let database = db::DbClient::new();
    let bookmark_count = database
        .as_ref()
        .ok()
        .and_then(|db| db.get_bookmarks().ok())
        .map_or(0, |items| items.len());
    let chapter_count = database
        .as_ref()
        .ok()
        .and_then(|db| db.get_total_chapters_read().ok())
        .unwrap_or(0);
    let report = format!(
        "Komical diagnostics\nversion={}\nbookmarks={}\nchapters_read={}\nview_mode={}\ntheme={}\ncache_limit_mb={}\nnetwork_timeout_secs={}\n",
        env!("CARGO_PKG_VERSION"),
        bookmark_count,
        chapter_count,
        config.view_mode,
        config.theme,
        config.cache_limit_mb,
        config.network_timeout_secs,
    );
    let recent_errors = std::fs::read_to_string("komical-errors.jsonl").unwrap_or_default();
    let lines: Vec<_> = recent_errors.lines().rev().take(100).collect();
    let mut output = report;
    output.push_str("\nrecent_errors_jsonl=\n");
    for line in lines.into_iter().rev() {
        output.push_str(&redact_private_paths(line));
        output.push('\n');
    }
    std::fs::write("komical-diagnostics.txt", redact_private_paths(&output))
}

fn redact_private_paths(message: &str) -> String {
    let mut redacted = message.to_string();
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(path) = cwd.to_str() {
            if !path.is_empty() {
                redacted = redacted.replace(path, "<WORKSPACE>");
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            redacted = redacted.replace(&home, "<HOME>");
        }
    }
    redacted
}

fn log_error(category: &str, message: &str) {
    use std::io::Write;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let record = serde_json::json!({
        "timestamp_unix": timestamp,
        "category": category,
        "message": redact_private_paths(message),
    });
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("komical-errors.jsonl")
    {
        let _ = writeln!(file, "{record}");
    }
}

fn save_reader_position(app: &App) {
    let Some(manga) = app.selected_manga.as_ref() else {
        return;
    };
    let Some(index) = app.chapter_list_state.selected() else {
        return;
    };
    let Some(chapter) = app.chapters.get(index) else {
        return;
    };
    let position = db::ReadingPosition {
        manga_id: manga.id.clone(),
        chapter_id: chapter.id.clone(),
        page: app.current_page as u32,
        scroll_y: app.reader_scroll_y,
        zoom: app.reader_zoom,
        view_mode: app.config.view_mode.clone(),
    };
    let _ = app.action_tx.try_send(Action::SavePosition(position));
}

async fn schedule_page_prefetch(app: &mut App) {
    if app.reader_pages.is_empty() {
        return;
    }
    let end = app
        .current_page
        .saturating_add(app.config.preload_ahead.max(1))
        .min(app.reader_pages.len().saturating_sub(1));
    let mut pages = Vec::new();
    for index in app.current_page..=end {
        if !app.requested_pages.contains(&index) {
            pages.push((index, app.reader_pages[index].clone()));
        }
    }
    if pages.is_empty() {
        return;
    }
    if app
        .action_tx
        .send(Action::PreloadPages(
            app.reader_generation,
            pages.clone(),
            app.preload_cancel_token.clone(),
        ))
        .await
        .is_ok()
    {
        app.requested_pages
            .extend(pages.into_iter().map(|(index, _)| index));
    }
}

async fn prefetch_next_chapter(app: &mut App) {
    if app.prefetch_triggered || app.reader_pages.is_empty() {
        return;
    }

    let progress = (app.current_page + 1) as f64 / app.reader_pages.len() as f64;
    if progress < (app.config.prefetch_at_percent.clamp(1, 100) as f64 / 100.0) {
        return;
    }

    let Some(current_index) = app.chapter_list_state.selected() else {
        return;
    };
    if current_index == 0 {
        if let Some(manga) = app.selected_manga.as_ref() {
            let _ = app
                .action_tx
                .send(Action::ClearPosition(manga.id.clone()))
                .await;
            app.continue_positions
                .retain(|position| position.manga_id != manga.id);
        }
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
    app.chapter_end_open = false;
    app.thumbnail_open = false;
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
    app.reader_generation = app.reader_generation.wrapping_add(1);
    app.page_error = None;
    app.requested_pages.clear();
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
    save_reader_position(app);

    let fully_preloaded = app
        .next_chapter_images
        .take()
        .filter(|(chapter_id, _, _, _)| chapter_id == &next_chapter.id);
    app.reader_pages.clear();
    app.original_page_urls.clear();
    app.reader_images.clear();
    app.reader_thumbnails.clear();

    if let Some((_, _, paths, images)) = fully_preloaded {
        if !paths.is_empty() && images.len() == paths.len() && images.iter().all(Option::is_some) {
            app.reader_pages = paths;
            app.original_page_urls = app.reader_pages.clone();
            app.reader_images = images;
            app.requested_pages.extend(0..app.reader_pages.len());
            app.reader_thumbnails = app
                .reader_images
                .iter()
                .map(|image| {
                    image
                        .as_ref()
                        .map(|img| app.picker.new_resize_protocol(img.thumbnail(120, 170)))
                })
                .collect();
            app.reader_loading = false;
        } else if !paths.is_empty() {
            app.reader_loading = true;
            let _ = app
                .action_tx
                .send(Action::InjectCachedReader(next_chapter.id.clone(), paths))
                .await;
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
            let _ = app
                .action_tx
                .send(Action::InjectCachedReader(next_chapter.id.clone(), urls))
                .await;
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
    schedule_page_prefetch(app).await;
}

async fn show_chapter_end(app: &mut App) {
    if app.chapter_end_open {
        return;
    }
    if let (Some(index), Some(manga)) = (
        app.chapter_list_state.selected(),
        app.selected_manga.as_ref(),
    ) {
        if let Some(chapter) = app.chapters.get(index) {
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
    }
    app.chapter_end_open = true;
    save_reader_position(app);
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
                    app.last_input_tick = app.tick_count;
                    if let Some(field) = app.profile_edit_field.clone() {
                        match key.code {
                            KeyCode::Enter => {
                                match field.as_str() {
                                    "tags" => app.current_profile.tags = app.profile_edit_value.trim().to_string(),
                                    "collection" => app.current_profile.collection = app.profile_edit_value.trim().to_string(),
                                    "notes" => app.current_profile.notes = app.profile_edit_value.trim().to_string(),
                                    _ => {},
                                }
                                let _ = app.action_tx.send(Action::SaveProfile(app.current_profile.clone())).await;
                                app.library_profiles.insert(app.current_profile.manga_id.clone(), app.current_profile.clone());
                                app.profile_edit_field = None;
                            }
                            KeyCode::Esc => { app.profile_edit_field = None; }
                            KeyCode::Backspace => { app.profile_edit_value.pop(); }
                            KeyCode::Char(c) => { app.profile_edit_value.push(c); }
                            _ => {},
                        }
                        continue;
                    }
                    if app.current_screen == CurrentScreen::Reader && app.chapter_end_open {
                        match key.code {
                            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right | KeyCode::Char('l') => {
                                finish_current_chapter(app).await;
                            }
                            KeyCode::Char('b') | KeyCode::Esc => {
                                app.chapter_end_open = false;
                                app.current_screen = CurrentScreen::MangaDetails;
                                if let Some(manga) = app.selected_manga.as_ref() {
                                    let _ = app.action_tx.send(Action::ClearPosition(manga.id.clone())).await;
                                    app.continue_positions.retain(|position| position.manga_id != manga.id);
                                }
                            }
                            KeyCode::Char('r') => {
                                app.chapter_end_open = false;
                                app.current_page = 0;
                                app.reader_scroll_y = 0;
                                app.processed_image_cache = None;
                                save_reader_position(app);
                            }
                            _ => {},
                        }
                        continue;
                    }
                    match app.current_screen {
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
                                    if app.main_tab == TAB_DISCOVER {
                                        app.input_mode = crate::app::InputMode::Editing;
                                    } else {
                                        app.input_mode = crate::app::InputMode::LocalSearch;
                                    }

                                }
                                KeyCode::Char('s') => { app.main_tab = TAB_SETTINGS; }
                                KeyCode::Char('1') => {
                                    app.main_tab = TAB_LATEST;
                                    app.active_pane = 1;
                                }
                                KeyCode::Char('2') => {
                                    app.main_tab = TAB_LIBRARY;
                                    app.active_pane = 1;
                                }
                                KeyCode::Char('3') => {
                                    app.main_tab = TAB_HISTORY;
                                    let _ = app.action_tx.try_send(Action::LoadHistory);
                                }
                                KeyCode::Char('4') => {
                                    app.main_tab = TAB_DISCOVER;
                                    app.active_pane = 2;
                                }
                                KeyCode::Char('5') => {
                                    app.main_tab = TAB_SETTINGS;
                                }
                                KeyCode::Char('R') => {
                                    if app.main_tab == TAB_LATEST || app.main_tab == TAB_LIBRARY {
                                        app.latest_refreshing = true;
                                        let _ = app.action_tx.send(Action::RefreshBookmarkedChapters).await;
                                    }
                                }
                                KeyCode::Char('c') => {
                                    if app.main_tab == TAB_LATEST {
                                        if let Some(position) = app.continue_positions.first() {
                                            let id = position.manga_id.clone();
                                            app.pending_manga_id = Some(id.clone());
                                            app.pending_chapter_id = Some(position.chapter_id.clone());
                                            app.auto_open_manga_id = Some(id.clone());
                                            app.resume_after_load = Some(position.clone());
                                            app.current_screen = CurrentScreen::MangaDetails;
                                            app.selected_manga = None;
                                            app.chapters.clear();
                                            let _ = app.action_tx.send(Action::LoadMangaDetails(id)).await;
                                        }
                                    }
                                }
                                KeyCode::Char('n') => {
                                    if app.main_tab == TAB_DISCOVER && app.search_has_next && !app.is_searching {
                                        app.search_request.page += 1;
                                        app.is_searching = true;
                                        let _ = app.action_tx.send(Action::Search(app.search_request.clone())).await;
                                    }
                                }
                                KeyCode::Char('V') => {
                                    if app.main_tab == TAB_LIBRARY { app.library_grid = !app.library_grid; }
                                }
                                KeyCode::Char('O') => {
                                    if app.main_tab == TAB_LIBRARY { app.library_sort = (app.library_sort + 1) % 6; app.library_list_state.select(Some(0)); }
                                }
                                KeyCode::Char('u') => {
                                    if app.main_tab == TAB_LIBRARY { app.only_unread = !app.only_unread; app.library_list_state.select(Some(0)); }
                                }
                                KeyCode::Char('w') => {
                                    if app.main_tab == TAB_LIBRARY { app.only_downloaded = !app.only_downloaded; app.library_list_state.select(Some(0)); }
                                }
                                KeyCode::Char('t') => {
                                    if app.main_tab == TAB_SETTINGS {
                                        app.config.theme = match app.config.theme.as_str() {
                                            "sakura" => "high-contrast", "high-contrast" => "colorblind", _ => "sakura"
                                        }.to_string();
                                        let _ = app.config.save();
                                    }
                                }
                                KeyCode::Char('a') => {
                                    if app.main_tab == TAB_SETTINGS { app.config.reduced_motion = !app.config.reduced_motion; if app.config.reduced_motion { app.glitch_mode = false; } let _ = app.config.save(); }
                                }
                                KeyCode::Char('+') => {
                                    if app.main_tab == TAB_SETTINGS { app.config.cache_limit_mb = (app.config.cache_limit_mb + 128).min(8192); let _ = app.config.save(); let _ = app.action_tx.try_send(Action::CleanupCache); }
                                }
                                KeyCode::Char('-') => {
                                    if app.main_tab == TAB_SETTINGS { app.config.cache_limit_mb = app.config.cache_limit_mb.saturating_sub(128).max(128); let _ = app.config.save(); let _ = app.action_tx.try_send(Action::CleanupCache); }
                                }
                                KeyCode::Char('D') => {
                                    let _ = app.action_tx.send(Action::ExportDiagnostics).await;
                                }
                                KeyCode::Char('j') | KeyCode::Down => {
                                    if app.main_tab == TAB_DISCOVER {
                                        if app.active_pane == 1 {
                                            let i = match app.filter_list_state.selected() {
                                                Some(i) => (i + 1) % app.discover_filter_count(),
                                                None => 0,
                                            };
                                            app.filter_list_state.select(Some(i));
                                        } else {
                                            app.next_search_result();
                                        }
                                    } else if app.main_tab == TAB_LATEST {
                                        let i = app.latest_list_state.selected().unwrap_or(0);
                                        app.latest_list_state.select(Some((i + 1).min(app.latest_chapters.len().saturating_sub(1))));
                                    } else if app.main_tab == TAB_HISTORY {
                                        let count = app.visible_history_indices().len();
                                        let i = match app.history_list_state.selected() {
                                            Some(i) => if i >= count.saturating_sub(1) { i } else { i + 1 },
                                            None => 0,
                                        };
                                        app.history_list_state.select(Some(i));
                                    } else if app.main_tab == TAB_LIBRARY {
                                        if app.active_pane == 1 {
                                            let i = match app.library_list_state.selected() {
                                                Some(i) => (i + 1).min(app.visible_bookmark_indices().len().saturating_sub(1)),
                                                None => 0,
                                            };
                                            app.library_list_state.select(Some(i));
                                        } else {
                                            let i = match app.downloads_list_state.selected() {
                                                Some(i) => if i >= app.visible_download_indices().len().saturating_sub(1) { i } else { i + 1 },
                                                None => 0,
                                            };
                                            app.downloads_list_state.select(Some(i));
                                        }
                                    }
                                }
                                KeyCode::Char('k') | KeyCode::Up => {
                                    if app.main_tab == TAB_DISCOVER {
                                        if app.active_pane == 1 {
                                            let i = match app.filter_list_state.selected() {
                                                Some(i) => if i == 0 { app.discover_filter_count() - 1 } else { i - 1 },
                                                None => 0,
                                            };
                                            app.filter_list_state.select(Some(i));
                                        } else {
                                            app.previous_search_result();
                                        }
                                    } else if app.main_tab == TAB_LATEST {
                                        app.latest_list_state.select(Some(app.latest_list_state.selected().unwrap_or(0).saturating_sub(1)));
                                    } else if app.main_tab == TAB_HISTORY {
                                        let i = match app.history_list_state.selected() {
                                            Some(i) => if i == 0 { 0 } else { i - 1 },
                                            None => 0,
                                        };
                                        app.history_list_state.select(Some(i));
                                    } else if app.main_tab == TAB_LIBRARY {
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
                                    if app.main_tab == TAB_DISCOVER {
                                        if let Some(i) = app.search_list_state.selected() {
                                            if let Some(manga) = app.search_results.get(i) {
                                                let _ = app.action_tx.send(Action::ToggleBookmark(manga.id.clone(), manga.title.clone())).await;
                                            }
                                        }
                                    } else if app.main_tab == TAB_HISTORY {
                                        if let Some(i) = app.history_list_state.selected() {
                                            if let Some(manga) = app.visible_history_indices().get(i).and_then(|index| app.history.get(*index)) {
                                                let _ = app.action_tx.send(Action::ToggleBookmark(manga.manga_id.clone(), manga.title.clone())).await;
                                            }
                                        }
                                    } else if app.main_tab == TAB_LIBRARY && app.active_pane == 1 {
                                        if let Some(b) = app.selected_bookmark() {
                                            let _ = app.action_tx.send(Action::ToggleBookmark(b.manga_id.clone(), b.title.clone())).await;
                                        }
                                    }
                                }
                                KeyCode::Char('E') => {
                                    let _ = app.action_tx.send(Action::ExportLibrary).await;
                                }
                                KeyCode::Char('I') => {
                                    let _ = app.action_tx.send(Action::ImportLibrary).await;
                                }
                                KeyCode::Char('h') | KeyCode::Left => {
                                    if app.main_tab == TAB_LIBRARY {
                                        app.active_pane = 1;
                                        if app.library_list_state.selected().is_none() && !app.bookmarks.is_empty() {
                                            app.library_list_state.select(Some(0));
                                        }
                                    } else if app.main_tab == TAB_DISCOVER {
                                        app.active_pane = 1;
                                        if app.filter_list_state.selected().is_none() {
                                            app.filter_list_state.select(Some(0));
                                        }
                                    }
                                }
                                KeyCode::Char('l') | KeyCode::Right => {
                                    if app.main_tab == TAB_LIBRARY {
                                        app.active_pane = 2;
                                        if app.downloads_list_state.selected().is_none() && !app.downloaded_files.is_empty() {
                                            app.downloads_list_state.select(Some(0));
                                        }
                                    } else if app.main_tab == TAB_DISCOVER {
                                        app.active_pane = 2;
                                        if app.search_list_state.selected().is_none() && !app.search_results.is_empty() {
                                            app.search_list_state.select(Some(0));
                                        }
                                    }
                                }
                                KeyCode::Char('X') => {
                                    if app.main_tab == TAB_LIBRARY {
                                        if app.active_pane == 1 {
                                            if let Some(b) = app.selected_bookmark() {
                                                let _ = app.action_tx.send(Action::ToggleBookmark(b.manga_id.clone(), b.title.clone())).await;
                                            }
                                        } else if app.active_pane == 2 {
                                            if let Some(i) = app.downloads_list_state.selected() {
                                                if let Some(file) = app.visible_download_indices().get(i).and_then(|index| app.downloaded_files.get(*index)) {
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
                                    if app.main_tab == TAB_LIBRARY {
                                        app.active_pane = if app.active_pane == 1 { 2 } else { 1 };
                                        if app.active_pane == 2 && app.downloads_list_state.selected().is_none() && !app.downloaded_files.is_empty() {
                                            app.downloads_list_state.select(Some(0));
                                        }
                                        if app.active_pane == 1 && app.library_list_state.selected().is_none() && !app.bookmarks.is_empty() {
                                            app.library_list_state.select(Some(0));
                                        }
                                    } else if app.main_tab == TAB_DISCOVER {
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
                                    if app.main_tab == TAB_SETTINGS {
                                        app.music_input_open = true;
                                        app.input_mode = crate::app::InputMode::MusicPath;
                                        app.music_input_value = app.config.local_music_path.clone();
                                    }
                                }
                                KeyCode::Char('G') => {
                                    if !app.config.reduced_motion { app.glitch_mode = !app.glitch_mode; }
                                }
                                KeyCode::Char('r') | KeyCode::Enter => {
                                    if app.main_tab == TAB_LATEST {
                                        if let Some(index) = app.latest_list_state.selected() {
                                            if let Some(item) = app.latest_chapters.get(index) {
                                                app.pending_manga_id = Some(item.manga_id.clone());
                                                app.pending_chapter_id = Some(item.chapter_id.clone());
                                                app.auto_open_manga_id = Some(item.manga_id.clone());
                                                app.resume_after_load = None;
                                                app.selected_manga = None;
                                                app.chapters.clear();
                                                app.image_state = None;
                                                app.current_screen = CurrentScreen::MangaDetails;
                                                let _ = app.action_tx.send(Action::LoadMangaDetails(item.manga_id.clone())).await;
                                            }
                                        }
                                    } else if app.main_tab == TAB_LIBRARY {
                                        if app.active_pane == 1 {
                                            // Bookmarks selection
                                            if let Some(b) = app.selected_bookmark() {
                                                let id = b.manga_id.clone();
                                                app.pending_manga_id = Some(id.clone());
                                                app.selected_manga = None;
                                                app.chapters.clear();
                                                app.image_state = None;
                                                app.current_screen = CurrentScreen::MangaDetails;
                                                let _ = app.action_tx.send(Action::LoadMangaDetails(id)).await;
                                            }
                                        } else {
                                            // Downloads selection
                                            if let Some(i) = app.downloads_list_state.selected() {
                                                if let Some(file) = app.visible_download_indices().get(i).and_then(|index| app.downloaded_files.get(*index)) {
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
                                    } else if app.main_tab == TAB_HISTORY {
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
                                    } else if app.main_tab == TAB_DISCOVER {
                                        if app.active_pane == 1 {
                                            if let Some(i) = app.filter_list_state.selected() {
                                                app.toggle_discover_filter(i);
                                                app.is_searching = true;
                                                app.search_results.clear();
                                                if app.offline_mode {
                                                    app.is_searching = false;
                                                    app.popup_message = Some("Offline Mode is active".to_string());
                                                    app.popup_timeout = Some(60);
                                                } else {
                                            app.search_request.query = app.search_query.clone();
                                            app.search_request.page = 1;
                                            let _ = app.action_tx.try_send(Action::Search(app.search_request.clone()));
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
                                    app.is_searching = true;
                                    app.search_results.clear();
                                    app.search_list_state.select(None);
                                    app.search_request.query = app.search_query.clone();
                                    app.search_request.page = 1;
                                    if app.offline_mode {
                                        app.is_searching = false;
                                        app.popup_message = Some("Offline Mode is active".to_string());
                                        app.popup_timeout = Some(60);
                                    } else {
                                        let _ = app.action_tx.send(Action::Search(app.search_request.clone())).await;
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
                            crate::app::InputMode::LocalSearch => match key.code {
                                KeyCode::Enter | KeyCode::Esc => app.input_mode = crate::app::InputMode::Normal,
                                KeyCode::Backspace => { app.local_search.pop(); app.library_list_state.select(Some(0)); app.history_list_state.select(Some(0)); app.downloads_list_state.select(Some(0)); },
                                KeyCode::Char(c) => { app.local_search.push(c); app.library_list_state.select(Some(0)); app.history_list_state.select(Some(0)); app.downloads_list_state.select(Some(0)); },
                                _ => {},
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
                            KeyCode::Char('T') | KeyCode::Char('C') | KeyCode::Char('N') => {
                                let field = match key.code { KeyCode::Char('T') => "tags", KeyCode::Char('C') => "collection", _ => "notes" };
                                app.profile_edit_field = Some(field.to_string());
                                app.profile_edit_value = match field {
                                    "tags" => app.current_profile.tags.clone(),
                                    "collection" => app.current_profile.collection.clone(),
                                    _ => app.current_profile.notes.clone(),
                                };
                            }
                            KeyCode::Char('F') => {
                                app.current_profile.favorite = !app.current_profile.favorite;
                                let _ = app.action_tx.send(Action::SaveProfile(app.current_profile.clone())).await;
                                app.library_profiles.insert(app.current_profile.manga_id.clone(), app.current_profile.clone());
                            }
                            KeyCode::Char('R') => {
                                app.current_profile.rating = (app.current_profile.rating + 1) % 6;
                                let _ = app.action_tx.send(Action::SaveProfile(app.current_profile.clone())).await;
                                app.library_profiles.insert(app.current_profile.manga_id.clone(), app.current_profile.clone());
                            }
                            KeyCode::Char('q') => {
                                app.current_screen = CurrentScreen::Main;
                                let _ = app.action_tx.try_send(Action::LoadPositions);
                                app.selected_manga = None;
                                app.chapters.clear();
                                app.image_state = None;
                                if app.main_tab == TAB_LIBRARY {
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
                                    let _ = app.action_tx.try_send(Action::LoadPositions);
                                    app.selected_manga = None;
                                    app.chapters.clear();
                                    app.image_state = None;
                                    if app.main_tab == TAB_LIBRARY {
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
                                    let mut unread_ch = app.pending_position.as_ref()
                                        .filter(|position| app.selected_manga.as_ref().is_some_and(|manga| manga.id == position.manga_id))
                                        .and_then(|position| app.chapters.iter().enumerate().find(|(_, chapter)| chapter.id == position.chapter_id))
                                        .map(|(index, chapter)| (index, chapter.clone()));
                                    for (index, ch) in app.chapters.iter().enumerate().rev() {
                                        if unread_ch.is_some() { break; }
                                        if !app.read_chapters.contains(&ch.id) {
                                            unread_ch = Some((index, ch.clone()));
                                            break;
                                        }
                                    }
                                    if let Some((index, ch)) = unread_ch {
                                        app.resume_after_load = app.pending_position.clone().filter(|position| position.chapter_id == ch.id);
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
                                save_reader_position(app);
                                app.thumbnail_open = false;
                                if app.selected_manga.is_none() {
                                    app.current_screen = CurrentScreen::Main;
                                    app.main_tab = TAB_LIBRARY;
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
                            KeyCode::Char('t') => {
                                app.thumbnail_open = !app.thumbnail_open;
                            }
                            KeyCode::Char('r') => {
                                if app.page_error == Some(app.current_page) {
                                    app.page_error = None;
                                    app.requested_pages.remove(&app.current_page);
                                    app.reader_loading = true;
                                }
                            }
                            KeyCode::Enter => {
                                app.thumbnail_open = false;
                            }
                            KeyCode::Char('[') => {
                                app.config.brightness = (app.config.brightness - 10).max(-100);
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char(']') => {
                                app.config.brightness = (app.config.brightness + 10).min(100);
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char(';') => {
                                app.config.contrast = (app.config.contrast - 5.0).max(-50.0);
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char('\'') => {
                                app.config.contrast = (app.config.contrast + 5.0).min(50.0);
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char('u') => {
                                app.config.sharpness = (app.config.sharpness + 0.5).min(3.0);
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char('U') => {
                                app.config.sharpness = (app.config.sharpness - 0.5).max(0.0);
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char('0') => {
                                app.config.brightness = 0;
                                app.config.contrast = 0.0;
                                app.config.sharpness = 0.0;
                                app.processed_image_cache = None;
                                let _ = app.config.save();
                            }
                            KeyCode::Char('B') => {
                                app.config.reader_background = match app.config.reader_background.as_str() {
                                    "theme" => "black", "black" => "gray", "gray" => "paper", _ => "theme"
                                }.to_string();
                                let _ = app.config.save();
                            }
                            KeyCode::Char('n') => {
                                app.night_mode = !app.night_mode;
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('g') => {
                                if !app.config.reduced_motion { app.glitch_mode = !app.glitch_mode; }
                                app.processed_image_cache = None;
                            }
                            KeyCode::Char('o') => {
                                app.offline_mode = !app.offline_mode;
                            }
                            KeyCode::Char('1') => {
                                save_reader_position(app);
                                app.thumbnail_open = false;
                                app.current_screen = CurrentScreen::Main;
                                app.main_tab = TAB_LATEST;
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
                                            show_chapter_end(app).await;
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
                                        show_chapter_end(app).await;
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
                                if !app.config.reduced_motion { app.glitch_mode = !app.glitch_mode; }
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
                    if app.current_screen == CurrentScreen::Reader && !app.reader_loading {
                        save_reader_position(app);
                    }
                    if app.current_screen == CurrentScreen::Reader && !app.chapter_end_open {
                        schedule_page_prefetch(app).await;
                    }
                }
            }
            Some(app_event) = app_events.next() => {
                match app_event {
                    AppEvent::LatestChaptersLoaded(items) => {
                        app.latest_chapters = items;
                        app.latest_refreshing = false;
                        if !app.latest_chapters.is_empty() { app.latest_list_state.select(Some(0)); }
                    }
                    AppEvent::LatestRefreshFailed(message) => {
                        app.latest_refreshing = false;
                        log_error("updates", &message);
                        app.popup_message = Some(message);
                        app.popup_timeout = notification_timeout(app);
                    }
                    AppEvent::LibrarySummariesLoaded(summaries) => {
                        let seen: Vec<_> = summaries.iter().filter(|summary| !summary.new_update)
                            .filter_map(|summary| summary.latest_chapter_id.as_ref().map(|id| (summary.manga_id.clone(), id.clone()))).collect();
                        let _ = app.action_tx.try_send(Action::RecordLatestSeen(seen));
                        for summary in summaries {
                            if !summary.cover_url.is_empty() && !app.library_covers.contains_key(&summary.manga_id) {
                                let _ = app.action_tx.try_send(Action::FetchLibraryCover(summary.manga_id.clone(), summary.cover_url.clone()));
                            }
                            app.library_summaries.insert(summary.manga_id.clone(), summary);
                        }
                    }
                    AppEvent::LibraryCoverLoaded(id, bytes) => {
                        if let Ok(image) = image::load_from_memory(&bytes) {
                            app.library_covers.insert(id, app.picker.new_resize_protocol(image));
                        }
                    }
                    AppEvent::PositionLoaded(manga_id, position) => {
                        if app.selected_manga.as_ref().is_some_and(|manga| manga.id == manga_id) {
                            app.pending_position = position;
                        }
                    }
                    AppEvent::PositionsLoaded(positions) => { app.continue_positions = positions; }
                    AppEvent::SearchFailed(request, message) => {
                        if request != app.search_request { continue; }
                        log_error("discover", &message);
                        app.is_searching = false;
                        app.popup_message = Some(message);
                        app.popup_timeout = notification_timeout(app);
                    }
                    AppEvent::ProfileLoaded(profile) => {
                        app.library_profiles.insert(profile.manga_id.clone(), profile.clone());
                        if app.selected_manga.as_ref().is_some_and(|manga| manga.id == profile.manga_id) {
                            app.current_profile = profile;
                        }
                    }
                    AppEvent::CacheUsage(bytes) => { app.cache_usage_bytes = bytes; }
                    AppEvent::ConfigLoaded(config) => { app.config = config; }
                    AppEvent::PopupMessage(msg) => {
                        if msg.contains("failed") || msg.contains("Failed") || msg.contains("Error") { log_error("application", &msg); }
                        app.popup_message = Some(msg);
                        app.popup_timeout = Some(40);
                    }
                    AppEvent::HistoryLoaded(hist) => {
                        app.history = hist;
                        if !app.history.is_empty() {
                            app.history_list_state.select(Some(0));
                        }
                    }
                    AppEvent::SearchResults(page) => {
                        if page.request != app.search_request { continue; }
                        if page.page == 1 { app.search_results.clear(); }
                        app.search_request.page = page.page;
                        app.search_has_next = page.has_next;
                        let mut results = page.results;
                        if app.only_unread {
                            results.retain(|manga| app.library_summaries.get(&manga.id).is_some_and(|summary| summary.unread_count > 0));
                        }
                        if app.only_downloaded {
                            results.retain(|manga| app.downloaded_files.iter().any(|file| file.starts_with(&format!("{} - ", manga.title))));
                        }
                        app.search_results.extend(results);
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
                        let _ = app.action_tx.try_send(Action::RefreshBookmarkedChapters);
                        for bookmark in &app.bookmarks {
                            let _ = app.action_tx.try_send(Action::LoadProfile(bookmark.manga_id.clone()));
                        }
                        if app.library_list_state.selected().is_none() && !app.bookmarks.is_empty() {
                            app.library_list_state.select(Some(0));
                        }
                    }
                    AppEvent::ChaptersLoaded(manga_id, chapters) => {
                        if app.pending_manga_id.as_deref() != Some(manga_id.as_str()) { continue; }
                        app.chapters = chapters;
                        let index = app.pending_chapter_id.take().and_then(|id| app.chapters.iter().position(|chapter| chapter.id == id)).unwrap_or(0);
                        if !app.chapters.is_empty() { app.chapter_list_state.select(Some(index)); }
                        if app.auto_open_manga_id.as_deref() == Some(manga_id.as_str()) {
                            app.auto_open_manga_id = None;
                            if let (Some(manga), Some(chapter)) = (app.selected_manga.as_ref(), app.chapters.get(index)) {
                                app.reader_chapter_title = Some(chapter.title.clone());
                                app.reader_manga_title = Some(manga.title.clone());
                                app.reader_loading = true;
                                app.reader_images.clear();
                                app.current_screen = CurrentScreen::Reader;
                                let _ = app.action_tx.send(Action::LoadReader(manga.title.clone(), chapter.title.clone(), chapter.id.clone())).await;
                            }
                        }
                    }
                    AppEvent::ReadHistoryLoaded(manga_id, history) => {
                        if app.selected_manga.as_ref().is_some_and(|manga| manga.id == manga_id) {
                            app.read_chapters = history;
                        }
                    }
                    AppEvent::ReadStateChanged => {
                        let _ = app.action_tx.try_send(Action::LoadHistory);
                        let _ = app.action_tx.try_send(Action::RefreshBookmarkedChapters);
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
                        log_error("download", &err);
                        app.download_status = Some(format!("Error: {}", err));
                        if app.reader_loading {
                            app.reader_loading = false;
                            app.popup_message = Some(format!("Error loading image: {}", err));
                            app.popup_timeout = if app.config.notification_timeout_secs == 0 { None } else { Some(app.config.notification_timeout_secs * 20) };
                            if app.current_screen == CurrentScreen::Reader && app.reader_pages.is_empty() {
                                app.current_screen = if app.selected_manga.is_some() { CurrentScreen::MangaDetails } else { CurrentScreen::Main };
                                app.resume_after_load = None;
                            }
                        }

                    }
                    AppEvent::DownloadsLoaded(downloads) => {
                        app.downloaded_files = downloads;
                    }
                    AppEvent::ReaderPagesLoaded(chapter_id, urls) => {
                        if app.current_screen != CurrentScreen::Reader { continue; }
                        if app.selected_manga.is_some() {
                            let expected = app.chapter_list_state.selected().and_then(|index| app.chapters.get(index)).map(|chapter| chapter.id.as_str());
                            if expected != Some(chapter_id.as_str()) { continue; }
                        } else if !chapter_id.is_empty() { continue; }
                        app.reader_generation = app.reader_generation.wrapping_add(1);
                        app.page_error = None;
                        app.reader_pages = urls;
                        app.original_page_urls = app.reader_pages.clone();
                        app.current_page = 0;
                        app.reader_images = vec![None; app.reader_pages.len()];
                        app.reader_thumbnails = std::iter::repeat_with(|| None).take(app.reader_pages.len()).collect();
                        app.requested_pages.clear();
                        if let Some(position) = app.resume_after_load.take().filter(|position| position.chapter_id == chapter_id) {
                            app.current_page = (position.page as usize).min(app.reader_pages.len().saturating_sub(1));
                            app.reader_scroll_y = position.scroll_y;
                            app.reader_zoom = position.zoom.clamp(0.2, 5.0);
                            app.config.view_mode = position.view_mode;
                        }
                        // Ensure we're on the Reader screen
                        app.current_screen = CurrentScreen::Reader;
                        if !app.reader_pages.is_empty() {
                            app.preload_cancel_token.store(true, std::sync::atomic::Ordering::Relaxed);
                            let new_token = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                            app.preload_cancel_token = new_token.clone();
                            schedule_page_prefetch(app).await;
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
                    AppEvent::PagePreloaded(generation, index, _url, local_path) => {
                        if generation != app.reader_generation { continue; }
                        if index < app.reader_pages.len() {
                            app.reader_pages[index] = local_path;
                        }
                    }
                    AppEvent::PageImageLoaded(generation, index, img) => {
                        if generation != app.reader_generation { continue; }
                        if index < app.reader_images.len() {
                            if index < app.reader_thumbnails.len() {
                                app.reader_thumbnails[index] = Some(app.picker.new_resize_protocol(img.thumbnail(120, 170)));
                            }
                            app.reader_images[index] = Some(img);
                            if index == app.current_page {
                                app.reader_loading = false;
                                app.page_error = None;
                                app.processed_image_cache = None;
                            }
                        }
                    }
                    AppEvent::PageFailed(generation, index, error) => {
                        if generation != app.reader_generation { continue; }
                        log_error("page", &error);
                        app.requested_pages.remove(&index);
                        if let Some(source) = app.original_page_urls.get(index) {
                            if let Some(page) = app.reader_pages.get_mut(index) { *page = source.clone(); }
                        }
                        if index == app.current_page {
                            app.reader_loading = false;
                            app.page_error = Some(index);
                        }
                    }

                    AppEvent::Tick => {}
                    AppEvent::MangaDetailsLoaded(manga) => {
                        // Only process if this is still the manga we are trying to view
                        if Some(&manga.id) == app.pending_manga_id.as_ref() {
                            if let Some(summary) = app.library_summaries.get_mut(&manga.id) {
                                if summary.new_update {
                                    if let Some(chapter_id) = &summary.latest_chapter_id {
                                        let _ = app.action_tx.try_send(Action::RecordLatestSeen(vec![(manga.id.clone(), chapter_id.clone())]));
                                    }
                                    summary.new_update = false;
                                    for item in &mut app.latest_chapters {
                                        if item.manga_id == manga.id { item.is_new = false; }
                                    }
                                }
                            }
                            app.popup_message = None;
                            app.popup_timeout = None;
                            app.pending_position = app.continue_positions.iter()
                                .find(|position| position.manga_id == manga.id).cloned();
                            app.current_profile = db::MangaProfile { manga_id: manga.id.clone(), ..Default::default() };
                            let _ = app.action_tx.try_send(Action::LoadPosition(manga.id.clone()));
                            let _ = app.action_tx.try_send(Action::LoadProfile(manga.id.clone()));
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
                    AppEvent::MangaDetailsFailed(manga_id, error) => {
                        if app.pending_manga_id.as_deref() == Some(manga_id.as_str()) {
                            log_error("manga_details", &error);
                            app.auto_open_manga_id = None;
                            app.resume_after_load = None;
                            app.current_screen = CurrentScreen::Main;
                            app.popup_message = Some(format!("Could not open manga: {error}"));
                            app.popup_timeout = notification_timeout(app);
                        }
                    }
                }
            }
            Some(tick) = tick_rx.recv() => {
                if let AppEvent::Tick = tick {
                    app.tick_count += 1;
                    if app.tick_count % 1200 == 0 && app.current_screen == CurrentScreen::Main {
                        let _ = app.action_tx.try_send(Action::CleanupCache);
                    }
                    if let Some(remaining) = app.popup_timeout {
                        if remaining > 0 { app.popup_timeout = Some(remaining - 1); }
                        else { app.popup_timeout = None; app.popup_message = None; }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn diagnostics_redact_workspace_path() {
        let cwd = std::env::current_dir().unwrap();
        let message = format!("failed at {}", cwd.join("secret.txt").display());
        let redacted = super::redact_private_paths(&message);
        assert!(!redacted.contains(&cwd.display().to_string()));
        assert!(redacted.contains("<WORKSPACE>"));
    }
}
