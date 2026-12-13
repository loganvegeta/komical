use crate::api::GENRES;
use crate::app::{
    App, CurrentScreen, STATUSES, TAB_DISCOVER, TAB_HISTORY, TAB_LATEST, TAB_LIBRARY, TYPES,
    YEAR_RANGES,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use ratatui_image::StatefulImage;
use serde::Deserialize;
use std::cell::RefCell;

#[derive(Clone, Deserialize)]
#[serde(default)]
struct ThemePalette {
    background: [u8; 3],
    foreground: [u8; 3],
    title: [u8; 3],
    border: [u8; 3],
    muted_border: [u8; 3],
    accent: [u8; 3],
    highlight: [u8; 3],
    surface: [u8; 3],
    surface_alt: [u8; 3],
}

impl Default for ThemePalette {
    fn default() -> Self {
        Self {
            background: [10, 8, 18],
            foreground: [240, 240, 245],
            title: [255, 154, 162],
            border: [255, 154, 162],
            muted_border: [45, 40, 60],
            accent: [0, 242, 254],
            highlight: [45, 25, 55],
            surface: [16, 13, 27],
            surface_alt: [20, 16, 34],
        }
    }
}

impl ThemePalette {
    fn color(rgb: [u8; 3]) -> Color {
        Color::Rgb(rgb[0], rgb[1], rgb[2])
    }
    fn load(name: &str) -> Self {
        let fallback = match name {
            "high-contrast" => Self {
                background: [0, 0, 0],
                foreground: [255, 255, 255],
                title: [255, 235, 59],
                border: [255, 235, 59],
                muted_border: [180, 180, 180],
                accent: [0, 230, 255],
                highlight: [75, 75, 75],
                surface: [0, 0, 0],
                surface_alt: [22, 22, 22],
            },
            "colorblind" => Self {
                background: [13, 22, 31],
                foreground: [247, 247, 242],
                title: [255, 202, 40],
                border: [255, 202, 40],
                muted_border: [100, 124, 142],
                accent: [86, 180, 233],
                highlight: [30, 76, 102],
                surface: [17, 32, 43],
                surface_alt: [22, 42, 56],
            },
            _ => Self::default(),
        };
        if name == "sakura" {
            return fallback;
        }
        let safe_name = name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
        if !safe_name {
            return fallback;
        }
        let path = std::path::Path::new("themes").join(format!("{name}.toml"));
        std::fs::read_to_string(path)
            .ok()
            .and_then(|contents| toml::from_str(&contents).ok())
            .unwrap_or(fallback)
    }
}

thread_local! { static CURRENT_THEME: RefCell<(String, ThemePalette)> = RefCell::new((String::new(), ThemePalette::default())); }
fn set_theme(name: &str) {
    CURRENT_THEME.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.0 != name {
            *state = (name.to_string(), ThemePalette::load(name));
        }
    });
}
fn themed_color(get: impl FnOnce(&ThemePalette) -> [u8; 3]) -> Color {
    CURRENT_THEME.with(|cell| ThemePalette::color(get(&cell.borrow().1)))
}

fn bg_color() -> Color {
    themed_color(|theme| theme.background)
}
fn fg_color() -> Color {
    themed_color(|theme| theme.foreground)
}
fn title_color() -> Color {
    themed_color(|theme| theme.title)
}
fn muted_border() -> Color {
    themed_color(|theme| theme.muted_border)
}
fn accent_color() -> Color {
    themed_color(|theme| theme.accent)
}
fn panel_alt() -> Color {
    themed_color(|theme| theme.surface)
}
fn panel_alt_2() -> Color {
    themed_color(|theme| theme.surface_alt)
}
fn get_border_active(_tick: u64, _offset: u64) -> Color {
    themed_color(|theme| theme.border)
}

fn get_highlight_bg(_tick: u64) -> Color {
    themed_color(|theme| theme.highlight)
}

fn get_audio_visualizer(tick: u64) -> String {
    let bars = [' ', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let mut viz = String::new();
    for i in 0..8 {
        // Create a chaotic but aesthetic wave pattern using multiple sines
        let t = tick as f32 * 0.5;
        let offset = i as f32 * 1.2;
        let mut height =
            (t + offset).sin() + (t * 1.5 - offset * 0.5).cos() + ((t * 0.3).sin() * 2.0);

        // Normalize roughly to 0..=7
        height = ((height + 3.0) / 6.0) * 8.0;
        let idx = (height as usize).clamp(0, 7);
        viz.push(bars[idx]);
    }
    viz
}

fn spinner(tick: u64) -> char {
    let frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    frames[(tick as usize / 2) % frames.len()]
}

fn loading_symbol(app: &App) -> char {
    if app.config.reduced_motion {
        '•'
    } else {
        spinner(app.tick_count)
    }
}

fn dark_block(title: &str, tick: u64, glitch: bool, offset: u64) -> Block<'_> {
    let title_color = themed_color(|theme| theme.title);
    let bg_color = themed_color(|theme| theme.background);
    let fg_color = themed_color(|theme| theme.foreground);
    let mut display_title = if title.is_empty() {
        String::new()
    } else {
        format!(" {title} ")
    };
    if glitch && tick % 10 < 3 && !title.is_empty() {
        let chars = ['@', '#', '$', '%', '&', '*', '!', '?'];
        let char_idx = (tick + offset) as usize % chars.len();
        display_title = format!(" {} {} ", chars[char_idx], title);
    }

    Block::default()
        .title(Line::from(Span::styled(
            display_title,
            Style::default()
                .fg(title_color)
                .add_modifier(Modifier::BOLD),
        )))
        .title_alignment(ratatui::layout::Alignment::Center)
        .borders(Borders::ALL)
        .border_type(if glitch {
            ratatui::widgets::BorderType::Double
        } else {
            ratatui::widgets::BorderType::Plain
        })
        .border_style(
            Style::default()
                .fg(get_border_active(tick, offset))
                .bg(bg_color),
        )
        .style(Style::default().bg(bg_color).fg(fg_color))
}

pub fn render(frame: &mut Frame, app: &mut App) {
    set_theme(&app.config.theme);
    if frame.area().width < 35 || frame.area().height < 12 {
        frame.render_widget(
            Paragraph::new("Komical\nEnlarge terminal to at least 35 × 12")
                .style(Style::default().fg(themed_color(|theme| theme.foreground)))
                .alignment(ratatui::layout::Alignment::Center),
            frame.area(),
        );
        return;
    }
    let background = Block::default().style(Style::default().bg(bg_color()));
    frame.render_widget(background, frame.area());
    match app.current_screen {
        CurrentScreen::Main => render_main_screen(frame, app),
        CurrentScreen::MangaDetails => render_manga_details_screen(frame, app),
        CurrentScreen::Reader => render_reader_screen(frame, app),
        CurrentScreen::Exiting => {}
    }
}

fn render_main_screen(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let titles = vec![
        " 1 Latest ",
        " 2 Library ",
        " 3 History ",
        " 4 Discover ",
        " 5 Settings ",
    ]
    .into_iter()
    .map(|t| {
        Line::from(Span::styled(
            t,
            Style::default().fg(themed_color(|theme| theme.foreground)),
        ))
    })
    .collect::<Vec<_>>();
    let tabs = ratatui::widgets::Tabs::new(titles)
        .block(dark_block("KOMICAL", app.tick_count, app.glitch_mode, 91))
        .select(app.main_tab)
        .highlight_style(
            Style::default()
                .fg(themed_color(|theme| theme.title))
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
        );
    frame.render_widget(tabs, chunks[0]);

    if app.main_tab == TAB_LATEST {
        let shelf_area = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(if app.continue_positions.is_empty() {
                    0
                } else {
                    6
                }),
                Constraint::Min(0),
            ])
            .split(chunks[2]);
        if !app.continue_positions.is_empty() {
            let rows: Vec<_> = app
                .continue_positions
                .iter()
                .take(3)
                .map(|position| {
                    let title = app
                        .bookmarks
                        .iter()
                        .find(|bookmark| bookmark.manga_id == position.manga_id)
                        .map_or(position.manga_id.as_str(), |bookmark| {
                            bookmark.title.as_str()
                        });
                    ratatui::widgets::ListItem::new(format!(
                        " {}  ·  page {}",
                        title,
                        position.page + 1
                    ))
                })
                .collect();
            frame.render_widget(
                ratatui::widgets::List::new(rows).block(dark_block(
                    "Continue Reading · [c] resume most recent",
                    app.tick_count,
                    app.glitch_mode,
                    12,
                )),
                shelf_area[0],
            );
        }
        let latest_title = format!("Unread chapters · {} titles", app.latest_chapters.len());
        let block = dark_block(&latest_title, app.tick_count, app.glitch_mode, 19);
        let items = if app.latest_chapters.is_empty() {
            vec![ratatui::widgets::ListItem::new(if app.latest_refreshing {
                "Checking bookmarked titles..."
            } else {
                "No unread chapters. Bookmark a title or press [R] to refresh."
            })]
        } else {
            app.latest_chapters
                .iter()
                .map(|item| {
                    let badge = if item.is_new { "NEW  " } else { "     " };
                    ratatui::widgets::ListItem::new(format!(
                        " {badge}{}  ·  {}  ·  {} unread",
                        item.manga_title, item.chapter_title, item.unread_count
                    ))
                    .style(Style::default().fg(if item.is_new {
                        accent_color()
                    } else {
                        fg_color()
                    }))
                })
                .collect()
        };
        let list = ratatui::widgets::List::new(items)
            .block(block)
            .highlight_style(
                Style::default()
                    .bg(get_highlight_bg(app.tick_count))
                    .fg(fg_color())
                    .add_modifier(Modifier::BOLD),
            );
        frame.render_stateful_widget(list, shelf_area[1], &mut app.latest_list_state);
    } else if app.main_tab == TAB_DISCOVER {
        let search_title = if app.is_searching {
            format!("Search · loading page {}", app.search_request.page)
        } else if app.input_mode == crate::app::InputMode::Editing {
            "Search · typing".to_string()
        } else {
            "Search".to_string()
        };
        let search_block = dark_block(&search_title, app.tick_count, app.glitch_mode, 84)
            .border_style(if app.input_mode == crate::app::InputMode::Editing {
                Style::default().fg(get_border_active(app.tick_count, 0))
            } else {
                Style::default().fg(muted_border())
            });

        let search_text = if app.input_mode == crate::app::InputMode::Editing {
            format!("{}█", app.search_query)
        } else {
            app.search_query.clone()
        };
        let search = Paragraph::new(search_text)
            .block(search_block)
            .style(Style::default().fg(fg_color()));
        frame.render_widget(search, chunks[1]);

        let search_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(if chunks[2].width < 80 {
                [Constraint::Percentage(100), Constraint::Percentage(0)]
            } else {
                [Constraint::Percentage(25), Constraint::Percentage(75)]
            })
            .split(chunks[2]);
        let filter_area = if chunks[2].width < 80 && app.active_pane == 2 {
            ratatui::layout::Rect::default()
        } else {
            search_layout[0]
        };
        let results_area = if chunks[2].width < 80 && app.active_pane == 2 {
            chunks[2]
        } else {
            search_layout[1]
        };

        let filter_block = dark_block("Filter", app.tick_count, app.glitch_mode, 0).border_style(
            if app.active_pane == 1 {
                Style::default().fg(get_border_active(app.tick_count, 77))
            } else {
                Style::default().fg(muted_border())
            },
        );
        let mut filter_items = vec![];
        let mut labels: Vec<(String, bool)> = GENRES
            .iter()
            .map(|genre| {
                (
                    format!("Genre · {genre}"),
                    app.search_request.genres.iter().any(|item| item == genre),
                )
            })
            .collect();
        labels.extend(STATUSES.iter().map(|status| {
            (
                format!("Status · {status}"),
                app.search_request.status == *status
                    || (*status == "Any" && app.search_request.status.is_empty()),
            )
        }));
        labels.extend(TYPES.iter().map(|kind| {
            (
                format!("Type · {kind}"),
                app.search_request.manga_type == *kind
                    || (*kind == "Any" && app.search_request.manga_type.is_empty()),
            )
        }));
        labels.extend(YEAR_RANGES.iter().map(|(from, to)| {
            (
                format!("Year · {from}–{to}"),
                app.search_request.year_from == Some(*from),
            )
        }));
        labels.push(("Only unread bookmarks".to_string(), app.only_unread));
        labels.push(("Only downloaded".to_string(), app.only_downloaded));
        for (i, (label, selected)) in labels.iter().enumerate() {
            let bg = if i % 2 == 0 {
                panel_alt()
            } else {
                panel_alt_2()
            };
            let prefix = if *selected { "◆ " } else { "  " };
            filter_items.push(
                ratatui::widgets::ListItem::new(format!("{}{}", prefix, label))
                    .style(Style::default().bg(bg)),
            );
        }
        let mut filter_list = ratatui::widgets::List::new(filter_items)
            .block(filter_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 200)));
        if app.active_pane == 1 {
            filter_list = filter_list.highlight_style(
                Style::default()
                    .bg(get_highlight_bg(app.tick_count))
                    .fg(fg_color())
                    .add_modifier(Modifier::BOLD),
            );
        }
        if filter_area.width > 0 {
            frame.render_stateful_widget(filter_list, filter_area, &mut app.filter_list_state);
        }

        let title = format!(
            "Discover · page {} · {} shown{}{}",
            app.search_request.page,
            app.search_results.len(),
            if app.search_request.page > 1 {
                " · [p] previous"
            } else {
                ""
            },
            if app.search_has_next {
                " · [n] next"
            } else {
                ""
            }
        );
        let content_block = dark_block(&title, app.tick_count, app.glitch_mode, 539).border_style(
            if app.active_pane == 2 {
                Style::default().fg(get_border_active(app.tick_count, 133))
            } else {
                Style::default().fg(muted_border())
            },
        );
        let mut results_items = vec![];
        if app.is_searching {
            let elapsed = app.tick_count.saturating_sub(app.search_started_tick) / 20;
            let status = if elapsed >= 5 {
                format!(
                    "{} Still waiting for page {} from MangaPill ({}s)…",
                    loading_symbol(app),
                    app.search_request.page,
                    elapsed
                )
            } else {
                format!(
                    "{} Fetching page {} from MangaPill…",
                    loading_symbol(app),
                    app.search_request.page
                )
            };
            results_items.push(ratatui::widgets::ListItem::new(status));
            results_items.push(ratatui::widgets::ListItem::new(
                "Your filters are applied; results will appear here when ready.",
            ));
        } else if app.search_results.is_empty() {
            results_items.push(ratatui::widgets::ListItem::new(
                "No results. Press [/] to search or change filters.",
            ));
        } else {
            for (i, manga) in app.search_results.iter().enumerate() {
                results_items.push(ratatui::widgets::ListItem::new(format!(
                    "{:>3}  {}  ·  {} {}  ·  {}",
                    app.search_request.page.saturating_sub(1) * 50 + i + 1,
                    manga.title,
                    manga.year,
                    manga.status,
                    manga
                        .genres
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
        }
        let mut content = ratatui::widgets::List::new(results_items)
            .block(content_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 200)));
        if app.active_pane == 2 {
            content = content.highlight_style(
                Style::default()
                    .bg(get_highlight_bg(app.tick_count))
                    .fg(fg_color())
                    .add_modifier(Modifier::BOLD),
            );
        }
        if results_area.width > 0 {
            frame.render_stateful_widget(content, results_area, &mut app.search_list_state);
        }
    } else if app.main_tab == TAB_HISTORY {
        let title = "Recently Read";
        let content_block = dark_block(&title, app.tick_count, app.glitch_mode, 111)
            .border_style(Style::default().fg(get_border_active(app.tick_count, 77)));
        let mut results_items = vec![];
        let visible_history = app.visible_history_indices();
        if visible_history.is_empty() {
            results_items.push(ratatui::widgets::ListItem::new("No reading history yet."));
        } else {
            for (i, index) in visible_history.iter().enumerate() {
                let bookmark = &app.history[*index];
                results_items.push(ratatui::widgets::ListItem::new(format!(
                    "[{}] {}",
                    i + 1,
                    bookmark.title
                )));
            }
        }
        let content = ratatui::widgets::List::new(results_items)
            .block(content_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 200)))
            .highlight_style(
                Style::default()
                    .bg(get_highlight_bg(app.tick_count))
                    .fg(fg_color())
                    .add_modifier(Modifier::BOLD),
            );
        frame.render_stateful_widget(content, chunks[2], &mut app.history_list_state);
    } else if app.main_tab == TAB_LIBRARY {
        let single_pane = chunks[2].width < 85 || app.library_grid;
        let library_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(if single_pane {
                [Constraint::Percentage(100), Constraint::Percentage(0)]
            } else {
                [Constraint::Percentage(55), Constraint::Percentage(45)]
            })
            .split(chunks[2]);
        let library_area = if single_pane && app.active_pane == 2 {
            ratatui::layout::Rect::default()
        } else {
            library_layout[0]
        };
        let downloads_area = if single_pane && app.active_pane == 2 {
            chunks[2]
        } else {
            library_layout[1]
        };
        let visible = app.visible_bookmark_indices();

        let mut bmark_items = vec![];
        if visible.is_empty() {
            bmark_items.push(ratatui::widgets::ListItem::new(
                "  No matching bookmarks. Bookmark a title in Discover.",
            ));
        } else {
            for (i, index) in visible.iter().enumerate() {
                let bmark = &app.bookmarks[*index];
                let bg = if i % 2 == 0 {
                    panel_alt()
                } else {
                    panel_alt_2()
                };
                let unread = app
                    .library_summaries
                    .get(&bmark.manga_id)
                    .map_or(0, |summary| summary.unread_count);
                let favorite = app
                    .library_profiles
                    .get(&bmark.manga_id)
                    .is_some_and(|profile| profile.favorite);
                let new = app
                    .library_summaries
                    .get(&bmark.manga_id)
                    .is_some_and(|summary| summary.new_update);
                let metadata = app
                    .library_summaries
                    .get(&bmark.manga_id)
                    .map(|summary| format!(" · {} {}", summary.year, summary.status))
                    .unwrap_or_default();
                let item = ratatui::widgets::ListItem::new(format!(
                    " {}{}{}  ·  {} unread{}",
                    if new { "NEW " } else { "" },
                    if favorite { "★ " } else { "" },
                    bmark.title,
                    unread,
                    metadata
                ))
                .style(Style::default().bg(bg));
                bmark_items.push(item);
            }
        }
        let b_color = if app.active_pane == 1 {
            get_border_active(app.tick_count, 77)
        } else {
            muted_border()
        };
        let sort_name = [
            "Recently read",
            "Newest update",
            "Title",
            "Unread",
            "Downloaded",
            "Favorites",
        ][app.library_sort];
        let library_title = format!(
            "Library · {} titles · {} · [{}]{}{}",
            visible.len(),
            sort_name,
            if app.library_grid { "Grid" } else { "List" },
            if app.only_unread { " · unread" } else { "" },
            if app.only_downloaded {
                " · offline"
            } else {
                ""
            },
        );
        let library_block = dark_block(&library_title, app.tick_count, app.glitch_mode, 77)
            .border_style(Style::default().fg(b_color));
        let mut menu = ratatui::widgets::List::new(bmark_items)
            .block(library_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 200)));
        if app.active_pane == 1 {
            menu = menu.highlight_style(
                Style::default()
                    .bg(get_highlight_bg(app.tick_count))
                    .fg(fg_color())
                    .add_modifier(Modifier::BOLD),
            );
        }
        if library_area.width > 0 {
            if app.library_grid {
                render_library_grid(frame, app, library_area, &visible);
            } else {
                frame.render_stateful_widget(menu, library_area, &mut app.library_list_state);
            }
        }

        let mut download_items = vec![];
        if app.is_downloading {
            let status = app.download_status.as_deref().unwrap_or("Downloading...");
            download_items.push(
                ratatui::widgets::ListItem::new(format!(" ⬇ ACTIVE: {}", status)).style(
                    Style::default()
                        .fg(Color::Rgb(120, 200, 200))
                        .add_modifier(Modifier::BOLD),
                ),
            );

            for (t, n, _) in app.download_queue.iter() {
                download_items.push(
                    ratatui::widgets::ListItem::new(format!(" ⏳ QUEUED: {} {}", t, n))
                        .style(Style::default().fg(Color::DarkGray)),
                );
            }
            download_items.push(ratatui::widgets::ListItem::new(
                " ─────────────────────────────────",
            ));
        }

        if app.downloaded_files.is_empty() && !app.is_downloading {
            download_items.push(ratatui::widgets::ListItem::new("  No downloaded chapters."));
        } else {
            for (i, index) in app.visible_download_indices().iter().enumerate() {
                let file = &app.downloaded_files[*index];
                let bg = if i % 2 == 0 {
                    panel_alt()
                } else {
                    panel_alt_2()
                };
                let item = ratatui::widgets::ListItem::new(format!(" {}", file))
                    .style(Style::default().bg(bg));
                download_items.push(item);
            }
        }
        let d_color = if app.active_pane == 2 {
            get_border_active(app.tick_count, 133)
        } else {
            muted_border()
        };
        let downloads_block = dark_block("Offline Downloads", app.tick_count, app.glitch_mode, 133)
            .border_style(Style::default().fg(d_color));
        let mut downloads_menu = ratatui::widgets::List::new(download_items)
            .block(downloads_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 200)));
        if app.active_pane == 2 {
            downloads_menu = downloads_menu.highlight_style(
                Style::default()
                    .bg(get_highlight_bg(app.tick_count))
                    .fg(fg_color())
                    .add_modifier(Modifier::BOLD),
            );
        }
        if downloads_area.width > 0 {
            frame.render_stateful_widget(
                downloads_menu,
                downloads_area,
                &mut app.downloads_list_state,
            );
        }
    } else {
        let settings_block = dark_block("Settings", app.tick_count, app.glitch_mode, 70);
        let inner = settings_block.inner(chunks[2]);
        frame.render_widget(settings_block, chunks[2]);

        let layout = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Horizontal)
            .constraints(if inner.width < 80 {
                [
                    ratatui::layout::Constraint::Percentage(100),
                    ratatui::layout::Constraint::Percentage(0),
                ]
            } else {
                [
                    ratatui::layout::Constraint::Percentage(35),
                    ratatui::layout::Constraint::Percentage(65),
                ]
            })
            .split(inner);

        let stats_text = format!(
            "READING\n  Chapters read   {}\n  Bookmarks       {}\n\nAPPEARANCE\n  Theme           {}  [t]\n  Reduced motion  {}  [a]\n\nSTORAGE\n  Cache           {:.1} / {} MiB  [+/-]\n  Download path   {}\n\nMUSIC\n  {}  [m]",
            app.total_chapters_read,
            app.bookmarks.len(),
            app.config.theme,
            if app.config.reduced_motion {
                "On"
            } else {
                "Off"
            },
            app.cache_usage_bytes as f64 / (1024.0 * 1024.0),
            app.config.cache_limit_mb,
            app.config.base_path,
            if app.config.local_music_path.is_empty() {
                "None (komical.toml)"
            } else {
                &app.config.local_music_path
            }
        );
        frame.render_widget(
            Paragraph::new(stats_text).style(Style::default().fg(accent_color())),
            layout[0],
        );

        use ratatui::widgets::{List, ListItem};

        let shortcut_items = vec![
            ListItem::new("Global navigation").style(
                Style::default()
                    .fg(title_color())
                    .add_modifier(Modifier::BOLD),
            ),
            ListItem::new(Line::from(vec![
                Span::styled(" [1-5]   ", Style::default().fg(accent_color())),
                Span::raw("Switch tabs (Latest, Library, History, Discover, Settings)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Tab]   ", Style::default().fg(accent_color())),
                Span::raw("Switch focus between Panes"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [q/Esc] ", Style::default().fg(accent_color())),
                Span::raw("Go Back or Quit"),
            ])),
            ListItem::new(""),
            ListItem::new("Library & Discover").style(
                Style::default()
                    .fg(title_color())
                    .add_modifier(Modifier::BOLD),
            ),
            ListItem::new(Line::from(vec![
                Span::styled(" [/]     ", Style::default().fg(accent_color())),
                Span::raw("Focus search bar"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [j/k]   ", Style::default().fg(accent_color())),
                Span::raw("Scroll lists"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Enter] ", Style::default().fg(accent_color())),
                Span::raw("Select item / Read chapter"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [b]     ", Style::default().fg(accent_color())),
                Span::raw("Bookmark Manga"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [d]     ", Style::default().fg(accent_color())),
                Span::raw("Download Chapter"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [X]     ", Style::default().fg(accent_color())),
                Span::raw("Delete Download"),
            ])),
            ListItem::new(""),
            ListItem::new("Reading & tracking").style(
                Style::default()
                    .fg(title_color())
                    .add_modifier(Modifier::BOLD),
            ),
            ListItem::new(Line::from(vec![
                Span::styled(" [Space] ", Style::default().fg(accent_color())),
                Span::raw("Next Page (Smart scroll)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Right] ", Style::default().fg(accent_color())),
                Span::raw("Next Page"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Left]  ", Style::default().fg(accent_color())),
                Span::raw("Previous Page"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [c]     ", Style::default().fg(accent_color())),
                Span::raw("Continue Reading (Earliest unread)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [m]     ", Style::default().fg(accent_color())),
                Span::raw("Toggle Read Status"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [M]     ", Style::default().fg(accent_color())),
                Span::raw("Mark chapter & ALL PREVIOUS as read"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [v]     ", Style::default().fg(accent_color())),
                Span::raw("Visual Select (Bulk actions)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [f]     ", Style::default().fg(accent_color())),
                Span::raw("Toggle view mode (Fit / Width)"),
            ])),
        ];

        let shortcuts_list = List::new(shortcut_items)
            .block(Block::default().padding(ratatui::widgets::Padding::new(2, 2, 1, 1)))
            .style(Style::default().fg(fg_color()));

        frame.render_widget(shortcuts_list, layout[1]);
    }

    let footer_block = dark_block("", app.tick_count, app.glitch_mode, 14)
        .border_type(ratatui::widgets::BorderType::Plain);
    let mut footer_text = if app.input_mode == crate::app::InputMode::Editing {
        " [Enter] Search  [Esc] Cancel ".to_string()
    } else if app.input_mode == crate::app::InputMode::Command {
        format!(":{}█", app.command_input)
    } else {
        match app.main_tab {
            TAB_LATEST => " [c] Resume  [R] Check updates  [j/k] Choose  [Enter] Open  [1-5] Tabs "
                .to_string(),
            TAB_LIBRARY => {
                " [/] Filter  [u] Unread  [w] Downloaded  [V] Grid/List  [O] Sort  [R] Refresh "
                    .to_string()
            }
            TAB_HISTORY => " [/] Filter  [j/k] Choose  [Enter] Open  [b] Bookmark ".to_string(),
            TAB_DISCOVER => {
                " [/] Search  [Tab] Filters/Results  [Enter] Apply/Open  [p/n] Pages  [b] Bookmark "
                    .to_string()
            }
            _ => " [t] Theme  [a] Reduce motion  [+/-] Cache quota  [m] Music  [E/I] Backup "
                .to_string(),
        }
    };
    if app.input_mode == crate::app::InputMode::LocalSearch {
        footer_text = format!(
            " Filter: {}█  [Enter] Apply  [Esc] Close ",
            app.local_search
        );
    } else if !app.local_search.is_empty() && app.main_tab != TAB_DISCOVER {
        footer_text = format!(" Filter: {}  | {}", app.local_search, footer_text);
    }

    if app.is_music_playing {
        let title = std::path::Path::new(&app.config.local_music_path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let viz = if app.config.reduced_motion {
            "♪ ♪ ♪ ♪".to_string()
        } else {
            get_audio_visualizer(app.tick_count)
        };
        footer_text = format!(
            "{} | {} ♪ {} {} [P] Pause [S] Stop ",
            footer_text, viz, title, viz
        );
    } else if !app.config.local_music_path.is_empty() {
        footer_text = format!("{} | [P] Play Music ", footer_text);
    }

    if app.reader_loading {
        footer_text = format!(
            "{} | {} LOADING READER... ",
            footer_text,
            loading_symbol(app)
        );
    }
    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(themed_color(|theme| theme.foreground)))
        .alignment(ratatui::layout::Alignment::Center)
        .block(footer_block);
    frame.render_widget(footer, chunks[3]);

    // Popup removed, integrated into Search tab as a pane
    if app.music_input_open {
        let area = frame.area();
        let popup_width = 60;
        let popup_height = 5;
        let popup_x = area.x + (area.width.saturating_sub(popup_width)) / 2;
        let popup_y = area.y + (area.height.saturating_sub(popup_height)) / 2;
        let popup_area = ratatui::layout::Rect::new(popup_x, popup_y, popup_width, popup_height);

        frame.render_widget(Clear, popup_area);

        let block = dark_block("Select Local Music", app.tick_count, app.glitch_mode, 0)
            .border_type(ratatui::widgets::BorderType::Double);

        let input_text = format!("{}\n[Enter] Save   [Esc] Cancel", app.music_input_value);
        let paragraph = Paragraph::new(input_text)
            .style(Style::default().fg(accent_color()))
            .alignment(ratatui::layout::Alignment::Center)
            .block(block);

        frame.render_widget(paragraph, popup_area);
    }
}

fn render_library_grid(
    frame: &mut Frame,
    app: &mut App,
    area: ratatui::layout::Rect,
    visible: &[usize],
) {
    let title = format!(
        "Library · {} titles · [V] List  [O] Sort{}{}",
        visible.len(),
        if app.only_unread { " · unread" } else { "" },
        if app.only_downloaded {
            " · offline"
        } else {
            ""
        }
    );
    let block = dark_block(&title, app.tick_count, app.glitch_mode, 77);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 12 || inner.height < 5 {
        return;
    }
    let columns = if inner.width >= 105 {
        4
    } else if inner.width >= 76 {
        3
    } else if inner.width >= 50 {
        2
    } else {
        1
    };
    let card_w = inner.width / columns;
    let card_h: u16 = 10;
    let rows = (inner.height / card_h).max(1) as usize;
    let selected = app
        .library_list_state
        .selected()
        .unwrap_or(0)
        .min(visible.len().saturating_sub(1));
    let start_row = (selected / columns as usize) / rows * rows;
    let start = start_row * columns as usize;
    let capacity = rows * columns as usize;

    for (offset, index) in visible.iter().skip(start).take(capacity).enumerate() {
        let bookmark = &app.bookmarks[*index];
        let x = inner.x + (offset % columns as usize) as u16 * card_w;
        let y = inner.y + (offset / columns as usize) as u16 * card_h;
        let card = ratatui::layout::Rect::new(
            x,
            y,
            card_w.min(inner.right().saturating_sub(x)),
            card_h.min(inner.bottom().saturating_sub(y)),
        );
        let focused = start + offset == selected && app.active_pane == 1;
        let card_block = Block::default()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(if focused {
                title_color()
            } else {
                muted_border()
            }))
            .style(Style::default().bg(panel_alt()));
        frame.render_widget(card_block, card);
        let image_area = ratatui::layout::Rect::new(
            card.x + 1,
            card.y + 1,
            card.width.saturating_sub(2),
            card.height.saturating_sub(4),
        );
        if image_area.width > 0 && image_area.height > 0 {
            if let Some(protocol) = app.library_covers.get_mut(&bookmark.manga_id) {
                frame.render_stateful_widget(StatefulImage::default(), image_area, protocol);
            } else {
                frame.render_widget(
                    Paragraph::new("◈  cover loading").style(Style::default().fg(muted_border())),
                    image_area,
                );
            }
        }
        let unread = app
            .library_summaries
            .get(&bookmark.manga_id)
            .map_or(0, |summary| summary.unread_count);
        let new = app
            .library_summaries
            .get(&bookmark.manga_id)
            .is_some_and(|summary| summary.new_update);
        let favorite = app
            .library_profiles
            .get(&bookmark.manga_id)
            .is_some_and(|profile| profile.favorite);
        let title_text: String = bookmark
            .title
            .chars()
            .take(card.width.saturating_sub(3) as usize)
            .collect();
        if card.height >= 3 {
            frame.render_widget(
                Paragraph::new(format!(
                    "{}{}",
                    if favorite { "★ " } else { "" },
                    title_text
                ))
                .style(Style::default().fg(fg_color()).add_modifier(Modifier::BOLD)),
                ratatui::layout::Rect::new(
                    card.x + 1,
                    card.bottom() - 3,
                    card.width.saturating_sub(2),
                    1,
                ),
            );
            frame.render_widget(
                Paragraph::new(format!(
                    "{}{} unread",
                    if new { "NEW · " } else { "" },
                    unread
                ))
                .style(Style::default().fg(accent_color())),
                ratatui::layout::Rect::new(
                    card.x + 1,
                    card.bottom() - 2,
                    card.width.saturating_sub(2),
                    1,
                ),
            );
        }
    }
}

fn render_manga_details_screen(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let manga_title = app
        .selected_manga
        .as_ref()
        .map(|m| format!("{} ({})", m.title.as_str(), m.year.as_str()))
        .unwrap_or("Manga Details".to_string());

    let header_block = dark_block(&manga_title, app.tick_count, app.glitch_mode, 84);
    let header = Paragraph::new(Line::from(vec![
        Span::raw("                           "),
        Span::styled("[q] Back", Style::default().fg(title_color())),
    ]))
    .style(Style::default().fg(fg_color()))
    .block(header_block);
    frame.render_widget(header, chunks[0]);

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(chunks[1]);

    let left_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(main_chunks[0]);

    // Cover Art pane
    let cover_block = dark_block("Cover Art", app.tick_count, app.glitch_mode, 77)
        .border_type(ratatui::widgets::BorderType::Rounded);
    if let Some(ref mut image_state) = app.image_state {
        let image_widget = StatefulImage::default();
        let inner_area = cover_block.inner(left_chunks[0]);
        frame.render_widget(cover_block, left_chunks[0]);

        let mut target_area = inner_area;
        if let (Some(cw), Some(ch)) = (app.cover_width, app.cover_height) {
            let img_aspect = cw as f32 / ch as f32;
            let term_aspect = (inner_area.width as f32 * 0.5) / inner_area.height as f32; // Assuming ~2:1 char aspect ratio
            let mut final_w = inner_area.width;
            let mut final_h = inner_area.height;
            if img_aspect > term_aspect {
                final_h = (inner_area.width as f32 * 0.5 / img_aspect).ceil() as u16;
            } else {
                final_w = (inner_area.height as f32 * 2.0 * img_aspect).ceil() as u16;
            }
            if final_w < inner_area.width {
                target_area.x += (inner_area.width - final_w) / 2;
                target_area.width = final_w;
            }
            if final_h < inner_area.height {
                target_area.y += (inner_area.height - final_h) / 2;
                target_area.height = final_h;
            }
        }

        frame.render_stateful_widget(image_widget, target_area, image_state);
    } else {
        let content = Paragraph::new("\n\n                [ LOADING COVER... ]")
            .style(Style::default().fg(muted_border()))
            .block(cover_block);
        frame.render_widget(content, left_chunks[0]);
    }

    // Info pane
    let info_block = dark_block("Information", app.tick_count, app.glitch_mode, 15)
        .border_type(ratatui::widgets::BorderType::Rounded);
    if let Some(manga) = &app.selected_manga {
        let info_text = format!(
            "Status: {}\nType: {}\nYear: {}\n\n★ Favorite: {}  ·  Rating: {}/5\nCollection: {}\nTags: {}\nNotes: {}\n\n{}",
            manga.status,
            manga.manga_type,
            manga.year,
            if app.current_profile.favorite {
                "Yes"
            } else {
                "No"
            },
            app.current_profile.rating,
            if app.current_profile.collection.is_empty() {
                "None"
            } else {
                &app.current_profile.collection
            },
            if app.current_profile.tags.is_empty() {
                "None"
            } else {
                &app.current_profile.tags
            },
            if app.current_profile.notes.is_empty() {
                "None"
            } else {
                &app.current_profile.notes
            },
            manga.description
        );
        let info_p = Paragraph::new(info_text)
            .style(Style::default().fg(fg_color()))
            .block(info_block)
            .wrap(ratatui::widgets::Wrap { trim: true });
        frame.render_widget(info_p, left_chunks[1]);
    } else {
        let content = Paragraph::new("Loading metadata...")
            .style(Style::default().fg(muted_border()))
            .block(info_block);
        frame.render_widget(content, left_chunks[1]);
    }

    // Chapters pane
    let chapters_block = dark_block("Chapters", app.tick_count, app.glitch_mode, 70)
        .border_type(ratatui::widgets::BorderType::Rounded);
    let mut chapter_items = vec![];
    if app.chapters.is_empty() {
        chapter_items.push(ratatui::widgets::ListItem::new("Loading chapters..."));
    } else {
        let selected_idx = app.chapter_list_state.selected().unwrap_or(0);
        let v_start = app.visual_selection_start;

        for (i, chapter) in app.chapters.iter().enumerate() {
            let is_read = app.read_chapters.contains(&chapter.id);
            let check = if is_read { "[x]" } else { "[ ]" };
            let is_downloaded = app.downloaded_chapters.contains(&chapter.title);
            let dl_mark = if is_downloaded { " [⬇]" } else { "" };
            let ch_title = &chapter.title;
            let text = format!("{}{} {}", check, dl_mark, ch_title);

            let is_visual_selected = if let Some(start) = v_start {
                let min = std::cmp::min(start, selected_idx);
                let max = std::cmp::max(start, selected_idx);
                i >= min && i <= max
            } else {
                false
            };

            let mut style = Style::default();
            if is_visual_selected {
                style = style.bg(Color::Rgb(100, 100, 100)).fg(Color::Black); // Visible visual selection
            } else if is_read && is_downloaded {
                style = style.fg(title_color());
            } else if is_read {
                style = style.fg(Color::Rgb(150, 150, 150)); // Grey for read chapters
            } else {
                style = style.fg(fg_color());
            }

            let item = ratatui::widgets::ListItem::new(text).style(style);
            chapter_items.push(item);
        }
    }

    let chapters_list = ratatui::widgets::List::new(chapter_items)
        .block(chapters_block)
        .highlight_style(
            Style::default()
                .bg(get_highlight_bg(app.tick_count))
                .fg(fg_color())
                .add_modifier(Modifier::BOLD),
        );
    frame.render_stateful_widget(chapters_list, main_chunks[1], &mut app.chapter_list_state);

    let footer_block = dark_block("", app.tick_count, app.glitch_mode, 14);

    let mut footer_text = if let Some(status) = &app.download_status {
        format!(
            " [j/k] Scroll  [v] Select  [m] Mark Read  [d] Download  [Enter] Read  [q] Back | ⟳ {} ",
            status
        )
    } else {
        " [j/k] Chapters  [c] Resume  [Enter] Read  [m] Mark  [d] Download  [T/C/N] Edit profile  [F/R] Favorite/Rate  [q] Back "
            .to_string()
    };

    if app.reader_loading {
        footer_text = format!("{} | ⟳ LOADING READER... ", footer_text);
    }

    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(fg_color()))
        .alignment(ratatui::layout::Alignment::Center)
        .block(footer_block);
    frame.render_widget(footer, chunks[2]);

    if let Some(msg) = &app.popup_message {
        let popup_area = centered_rect(60, 20, frame.area());
        frame.render_widget(Clear, popup_area);
        let popup_block = dark_block("Notice", app.tick_count, app.glitch_mode, 126)
            .border_style(Style::default().fg(title_color()));
        let popup_text = Paragraph::new(format!("\n\n   {}", msg))
            .style(Style::default().fg(accent_color()))
            .block(popup_block)
            .alignment(ratatui::layout::Alignment::Center);
        frame.render_widget(popup_text, popup_area);
    }
    if let Some(field) = &app.profile_edit_field {
        let edit_area = centered_rect(70, 22, frame.area());
        frame.render_widget(Clear, edit_area);
        let edit_title = format!("Edit {field}");
        let block = dark_block(&edit_title, app.tick_count, false, 2);
        frame.render_widget(
            Paragraph::new(format!(
                "{}█\n[Enter] Save  [Esc] Cancel",
                app.profile_edit_value
            ))
            .block(block)
            .style(Style::default().fg(fg_color()))
            .wrap(ratatui::widgets::Wrap { trim: false }),
            edit_area,
        );
    }
}

// Helper function to render a centered rectangle for popups
fn centered_rect(
    percent_x: u16,
    percent_y: u16,
    r: ratatui::layout::Rect,
) -> ratatui::layout::Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn render_reader_screen(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let reader_background = match app.config.reader_background.as_str() {
        "black" => Color::Black,
        "gray" => Color::Rgb(38, 38, 38),
        "paper" => Color::Rgb(229, 223, 207),
        _ => bg_color(),
    };
    let reader_foreground = if app.config.reader_background == "paper" {
        Color::Black
    } else {
        fg_color()
    };
    let hud_visible = !app.zen_mode
        && (app.config.auto_hide_hud_secs == 0
            || app.tick_count.saturating_sub(app.last_input_tick)
                < app.config.auto_hide_hud_secs.saturating_mul(20));
    let chapter_title_str = app.reader_chapter_title.as_deref().unwrap_or("");
    let displayed_page = if app.reader_pages.is_empty() {
        0
    } else {
        app.current_page + 1
    };
    let title = format!(
        "Reading: {} — Page {}/{} — Zoom: {:.1}x — [f] Mode [+/-] Zoom",
        chapter_title_str,
        displayed_page,
        app.reader_pages.len(),
        app.reader_zoom,
    );
    let block = if !hud_visible {
        Block::default().style(Style::default().bg(reader_background))
    } else {
        dark_block(&title, app.tick_count, app.glitch_mode, 42)
            .style(Style::default().bg(reader_background).fg(reader_foreground))
    };

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let current_image = app
        .reader_images
        .get(app.current_page)
        .and_then(|x| x.as_ref());
    if app.reader_loading || current_image.is_none() {
        let message = if app.page_error == Some(app.current_page) {
            "\n\n     Page failed to load. Press [r] to retry.".to_string()
        } else {
            format!(
                "\n\n                [ {} LOADING PAGE... ]",
                loading_symbol(app)
            )
        };
        let content = Paragraph::new(message)
            .style(Style::default().fg(get_border_active(app.tick_count, 22)));
        frame.render_widget(content, inner);

        // Show loading progress bar even while loading
        if hud_visible {
            let chapter_label = app.reader_chapter_title.as_deref().unwrap_or("");
            let loading_label = Paragraph::new(if app.page_error == Some(app.current_page) {
                format!(" {} · Page failed · [r] Retry", chapter_label)
            } else {
                format!(" {} {} Loading...", loading_symbol(app), chapter_label)
            })
            .style(
                Style::default()
                    .fg(accent_color())
                    .add_modifier(Modifier::BOLD),
            );
            let mut label_area = area;
            label_area.y = area.y + area.height.saturating_sub(1);
            label_area.height = 1;
            frame.render_widget(loading_label, label_area);
        }
    }

    if let Some(img) = current_image {
        let cw = app.picker.font_size().width as f32;
        let ch = app.picker.font_size().height as f32;
        let term_w = inner.width as f32 * cw;
        let term_h = inner.height as f32 * ch;

        if term_w == 0.0 || term_h == 0.0 {
            return;
        }

        let zoom = app.reader_zoom;
        let iw = img.width() as f32;
        let ih = img.height() as f32;
        let is_double_page = iw > ih * 1.2;

        let mut crop_w;
        let mut crop_h;

        if app.config.view_mode == "width" {
            crop_w = iw / zoom;
            crop_h = crop_w * (term_h / term_w);
        } else {
            // "fit" mode with zoom
            let img_aspect = iw / ih;
            let term_aspect = term_w / term_h;

            if img_aspect > term_aspect {
                crop_w = iw / zoom;
                crop_h = crop_w * (term_h / term_w);
            } else {
                crop_h = ih / zoom;
                crop_w = crop_h * (term_w / term_h);
            }
        }

        if crop_w > iw {
            crop_w = iw;
        }
        if crop_h > ih {
            crop_h = ih;
        }
        if crop_w < 1.0 {
            crop_w = 1.0;
        }
        if crop_h < 1.0 {
            crop_h = 1.0;
        }

        let crop_x = (iw - crop_w) / 2.0;
        let mut crop_y = app.reader_scroll_y as f32;

        if crop_y + crop_h > ih {
            crop_y = ih - crop_h;
        }
        if crop_y < 0.0 {
            crop_y = 0.0;
        }

        // Save clamped scroll back
        app.reader_scroll_y = crop_y as u32;

        let cell_w = crop_w / cw;
        let cell_h = crop_h / ch;

        let scale_w = inner.width as f32 / cell_w;
        let scale_h = inner.height as f32 / cell_h;
        let scale = if app.config.view_mode == "width" {
            scale_w
        } else {
            scale_w.min(scale_h)
        };

        let final_w = (cell_w * scale).floor() as u16;
        let final_h = (cell_h * scale).floor() as u16;

        let x_margin = (inner.width.saturating_sub(final_w)) / 2;
        let y_margin = (inner.height.saturating_sub(final_h)) / 2;

        let v_layout = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Vertical)
            .constraints([
                ratatui::layout::Constraint::Length(y_margin),
                ratatui::layout::Constraint::Length(final_h),
                ratatui::layout::Constraint::Min(0),
            ])
            .split(inner);

        let h_layout = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Horizontal)
            .constraints([
                ratatui::layout::Constraint::Length(x_margin),
                ratatui::layout::Constraint::Length(final_w),
                ratatui::layout::Constraint::Min(0),
            ])
            .split(v_layout[1]);

        let centered_inner = h_layout[1];

        let cache_key = (
            final_w,
            final_h,
            crop_y as u32,
            app.reader_zoom,
            app.current_page.to_string(),
            app.night_mode,
        );

        if app.processed_image_cache.is_none()
            || app.processed_image_cache.as_ref().unwrap().0 != cache_key.0
            || app.processed_image_cache.as_ref().unwrap().1 != cache_key.1
            || app.processed_image_cache.as_ref().unwrap().2 != cache_key.2
            || app.processed_image_cache.as_ref().unwrap().3 != cache_key.3
            || app.processed_image_cache.as_ref().unwrap().4 != cache_key.4
            || app.processed_image_cache.as_ref().unwrap().5 != app.glitch_mode
        {
            // Crop the image
            let cropped = image::imageops::crop_imm(
                img,
                crop_x as u32,
                crop_y as u32,
                crop_w as u32,
                crop_h as u32,
            )
            .to_image();

            // Manually resize to EXACT pixel dimensions to force 1:1 cell mapping
            let target_pixel_w = (final_w as f32 * cw).max(1.0) as u32;
            let target_pixel_h = (final_h as f32 * ch).max(1.0) as u32;

            let resized = image::imageops::resize(
                &cropped,
                target_pixel_w,
                target_pixel_h,
                image::imageops::FilterType::Triangle,
            );

            let mut final_img = resized;
            if app.night_mode {
                image::imageops::colorops::brighten_in_place(&mut final_img, -60);
            }
            if app.glitch_mode {
                for y in 0..final_img.height() {
                    for x in 0..final_img.width() {
                        if y % 3 == 0 && x > 2 {
                            let px = final_img.get_pixel(x - 2, y).clone();
                            final_img.put_pixel(x, y, px);
                        }
                        if y % 5 == 0 {
                            let mut px = final_img.get_pixel(x, y).clone();
                            px[0] = px[0].saturating_add(50);
                            px[2] = px[2].saturating_sub(20);
                            final_img.put_pixel(x, y, px);
                        }
                    }
                }
            }

            let mut dyn_img = image::DynamicImage::ImageRgba8(final_img);
            if app.config.brightness != 0 {
                dyn_img = dyn_img.brighten(app.config.brightness);
            }
            if app.config.contrast.abs() > f32::EPSILON {
                dyn_img = dyn_img.adjust_contrast(app.config.contrast);
            }
            if app.config.sharpness > 0.0 {
                dyn_img = dyn_img.unsharpen(app.config.sharpness, 1);
            }
            let image_state = app.picker.new_resize_protocol(dyn_img);

            app.processed_image_cache = Some((
                cache_key.0,
                cache_key.1,
                cache_key.2,
                cache_key.3,
                cache_key.4,
                app.glitch_mode,
                image_state,
            ));
        }

        let image_widget = ratatui_image::StatefulImage::default();
        if let Some(ref mut cache) = app.processed_image_cache {
            frame.render_stateful_widget(image_widget, centered_inner, &mut cache.6);
        }

        if hud_visible {
            let progress = if app.reader_pages.is_empty() {
                0.0
            } else {
                (app.current_page as f64) / (app.reader_pages.len().saturating_sub(1).max(1) as f64)
            };
            let pct_val = (progress * 100.0) as u16;

            // HUD area (bottom 2 rows)
            let mut hud_area = area;
            hud_area.y = area.y + area.height.saturating_sub(2);
            hud_area.height = 2;

            let hud_chunks = ratatui::layout::Layout::default()
                .direction(ratatui::layout::Direction::Vertical)
                .constraints([
                    ratatui::layout::Constraint::Length(1),
                    ratatui::layout::Constraint::Length(1),
                ])
                .split(hud_area);

            // Info text on the top row
            let mut info_parts = Vec::new();

            let chapter_label = app.reader_chapter_title.as_deref().unwrap_or("");
            if !chapter_label.is_empty() {
                info_parts.push(chapter_label.to_string());
            }

            info_parts.push(format!(
                "Page {}/{}",
                app.current_page + 1,
                app.reader_pages.len()
            ));

            if is_double_page {
                info_parts.push("[Double]".to_string());
            }

            // Preloading indicator on the right
            if app.next_chapter_preloading {
                info_parts.push(format!("{} Preloading next...", loading_symbol(app)));
            } else if app.next_chapter_images.is_some() {
                info_parts.push("✓ Next ready".to_string());
            }

            let info_text = info_parts.join("  │  ");
            let info_widget = Paragraph::new(info_text)
                .style(
                    Style::default()
                        .fg(Color::Rgb(220, 220, 220))
                        .add_modifier(Modifier::BOLD),
                )
                .alignment(ratatui::layout::Alignment::Center)
                .block(Block::default().bg(Color::Rgb(15, 12, 22)));
            frame.render_widget(info_widget, hud_chunks[0]);

            // High-res LineGauge on the bottom row
            let gauge = ratatui::widgets::LineGauge::default()
                .block(Block::default().bg(Color::Rgb(15, 12, 22)))
                .filled_style(
                    Style::default()
                        .fg(accent_color())
                        .bg(Color::Rgb(30, 25, 45)),
                )
                .ratio(progress.clamp(0.0, 1.0))
                .label(format!("{}%", pct_val));
            frame.render_widget(gauge, hud_chunks[1]);
        }
    }

    if app.thumbnail_open {
        render_thumbnail_scrubber(frame, app);
    }

    if app.chapter_end_open {
        let popup_area = centered_rect(64, 26, frame.area());
        frame.render_widget(Clear, popup_area);
        let next = if app.chapter_list_state.selected() == Some(0) {
            "Finish manga"
        } else {
            "Next chapter"
        };
        let block = dark_block("Chapter complete", app.tick_count, false, 12);
        frame.render_widget(
            Paragraph::new(format!(
                "\n  ✓ {}\n\n  [Enter] {}    [b] Back to chapters    [r] Reread",
                app.reader_chapter_title.as_deref().unwrap_or("Chapter"),
                next
            ))
            .style(Style::default().fg(fg_color()))
            .block(block)
            .alignment(ratatui::layout::Alignment::Center),
            popup_area,
        );
    }

    // Compact toast: keeps the page visible and only appears for real notifications.
    if let Some(msg) = &app.popup_message {
        if app.current_screen == CurrentScreen::Reader {
            let toast_width = (msg.chars().count() as u16 + 6)
                .clamp(28, frame.area().width.saturating_sub(4).max(28));
            let popup_area = ratatui::layout::Rect::new(
                frame.area().x + frame.area().width.saturating_sub(toast_width) / 2,
                frame.area().y + 1,
                toast_width.min(frame.area().width),
                3.min(frame.area().height),
            );
            frame.render_widget(Clear, popup_area);
            let popup_block = dark_block("Chapter update", app.tick_count, app.glitch_mode, 126)
                .border_style(Style::default().fg(accent_color()));
            let popup_text = Paragraph::new(msg.as_str())
                .style(
                    Style::default()
                        .fg(accent_color())
                        .add_modifier(Modifier::BOLD),
                )
                .block(popup_block)
                .alignment(ratatui::layout::Alignment::Center);
            frame.render_widget(popup_text, popup_area);
        }
    }
}

fn render_thumbnail_scrubber(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    if area.width < 30 || area.height < 10 {
        return;
    }
    let height = (area.height / 3).max(7);
    let tray = ratatui::layout::Rect::new(
        area.x + 1,
        area.bottom().saturating_sub(height + 2),
        area.width.saturating_sub(2),
        height,
    );
    frame.render_widget(Clear, tray);
    let block = dark_block(
        "Page thumbnails · [←/→] Jump  [t/Enter] Close",
        app.tick_count,
        false,
        0,
    );
    let inner = block.inner(tray);
    frame.render_widget(block, tray);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let count = 5.min(app.reader_pages.len());
    if count == 0 {
        return;
    }
    let first = app
        .current_page
        .saturating_sub(count / 2)
        .min(app.reader_pages.len().saturating_sub(count));
    let cell_width = inner.width / count as u16;
    for offset in 0..count {
        let index = first + offset;
        let cell = ratatui::layout::Rect::new(
            inner.x + offset as u16 * cell_width,
            inner.y,
            cell_width,
            inner.height,
        );
        let cell_block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if index == app.current_page {
                title_color()
            } else {
                muted_border()
            }));
        let image_area = cell_block.inner(cell);
        frame.render_widget(cell_block, cell);
        if let Some(Some(protocol)) = app.reader_thumbnails.get_mut(index) {
            if image_area.width > 0 && image_area.height > 1 {
                let img_area = ratatui::layout::Rect::new(
                    image_area.x,
                    image_area.y,
                    image_area.width,
                    image_area.height - 1,
                );
                frame.render_stateful_widget(StatefulImage::default(), img_area, protocol);
            }
        }
        if image_area.height > 0 {
            frame.render_widget(
                Paragraph::new(format!("{}", index + 1))
                    .alignment(ratatui::layout::Alignment::Center)
                    .style(Style::default().fg(accent_color())),
                ratatui::layout::Rect::new(
                    image_area.x,
                    image_area.bottom() - 1,
                    image_area.width,
                    1,
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_terminal_uses_safe_fallback() {
        let backend = ratatui::backend::TestBackend::new(20, 8);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        let (sender, _) = tokio::sync::mpsc::channel(1);
        let mut app = App::new(sender);
        app.current_screen = CurrentScreen::Main;
        terminal.draw(|frame| render(frame, &mut app)).unwrap();
    }

    #[test]
    fn main_tabs_render_at_compact_widths() {
        for (width, height) in [(35, 12), (60, 18), (100, 30)] {
            let backend = ratatui::backend::TestBackend::new(width, height);
            let mut terminal = ratatui::Terminal::new(backend).unwrap();
            let (sender, _) = tokio::sync::mpsc::channel(1);
            let mut app = App::new(sender);
            app.current_screen = CurrentScreen::Main;
            for tab in 0..5 {
                app.main_tab = tab;
                app.active_pane = 2;
                terminal.draw(|frame| render(frame, &mut app)).unwrap();
            }
        }
    }

    #[test]
    fn details_and_reader_render_at_compact_widths() {
        for (width, height) in [(35, 12), (60, 18)] {
            let backend = ratatui::backend::TestBackend::new(width, height);
            let mut terminal = ratatui::Terminal::new(backend).unwrap();
            let (sender, _) = tokio::sync::mpsc::channel(1);
            let mut app = App::new(sender);
            for screen in [CurrentScreen::MangaDetails, CurrentScreen::Reader] {
                app.current_screen = screen;
                terminal.draw(|frame| render(frame, &mut app)).unwrap();
            }
        }
    }
}
