use crate::app::{App, CurrentScreen};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use ratatui_image::StatefulImage;

const BG_COLOR: Color = Color::Rgb(10, 8, 18); // Deep Void Violet
const FG_COLOR: Color = Color::Rgb(240, 240, 245); // Soft Off-White
const TITLE_COLOR: Color = Color::Rgb(255, 154, 162); // Sakura Pink
const BORDER_ACTIVE: Color = Color::Rgb(255, 154, 162); // Sakura Pink
const BORDER_INACTIVE: Color = Color::Rgb(45, 40, 60); // Muted Purple
const ACCENT_CYAN: Color = Color::Rgb(0, 242, 254); // Neon Cyan
const PROGRESS_BAR_COLOR: Color = Color::Rgb(0, 242, 254); // Neon Cyan
const PANEL_ALT: Color = Color::Rgb(16, 13, 27);
const PANEL_ALT_2: Color = Color::Rgb(20, 16, 34);
fn get_border_active(_tick: u64, _offset: u64) -> Color {
    BORDER_ACTIVE // No more blinking
}

fn get_highlight_bg(_tick: u64) -> Color {
    Color::Rgb(45, 25, 55) // Subtle warm violet for highlights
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

fn dark_block(title: &str, tick: u64, glitch: bool, offset: u64) -> Block<'_> {
    let mut display_title = if title.is_empty() {
        String::new()
    } else {
        format!("「 {} 」", title)
    };
    if glitch && tick % 10 < 3 && !title.is_empty() {
        let chars = ['@', '#', '$', '%', '&', '*', '!', '?'];
        let char_idx = (tick + offset) as usize % chars.len();
        display_title = format!("「 {} {} 」", chars[char_idx], title);
    }

    Block::default()
        .title(Line::from(Span::styled(
            display_title,
            Style::default()
                .fg(TITLE_COLOR)
                .add_modifier(Modifier::BOLD),
        )))
        .title_alignment(ratatui::layout::Alignment::Center)
        .borders(Borders::ALL)
        .border_type(if glitch {
            ratatui::widgets::BorderType::Double
        } else {
            ratatui::widgets::BorderType::Thick
        })
        .border_style(
            Style::default()
                .fg(get_border_active(tick, offset))
                .bg(BG_COLOR),
        )
        .style(Style::default().bg(BG_COLOR).fg(FG_COLOR))
}

fn render_splash_screen(frame: &mut Frame, _app: &mut App) {
    let area = frame.area();
    let text = "
        ██╗  ██╗ ██████╗ ███╗   ███╗██╗ ██████╗ █████╗ ██╗     
        ██║ ██╔╝██╔═══██╗████╗ ████║██║██╔════╝██╔══██╗██║     
        █████╔╝ ██║   ██║██╔████╔██║██║██║     ███████║██║     
        ██╔═██╗ ██║   ██║██║╚██╔╝██║██║██║     ██╔══██║██║     
        ██║  ██╗╚██████╔╝██║ ╚═╝ ██║██║╚██████╗██║  ██║███████╗
        ╚═╝  ╚═╝ ╚═════╝ ╚═╝     ╚═╝╚═╝ ╚═════╝╚═╝  ╚═╝╚══════╝

        ✧ ─── ･ ｡ﾟ★: *.☪ .* :☆ﾟ. ─── ✧

               「 Anime Style Reader 」
               Press any key to start...
";
    let block = Block::default().style(Style::default().bg(BG_COLOR));
    let paragraph = Paragraph::new(text)
        .style(
            Style::default()
                .fg(TITLE_COLOR)
                .add_modifier(Modifier::BOLD),
        )
        .alignment(ratatui::layout::Alignment::Center)
        .block(block);

    let popup_area = centered_rect(60, 40, area);
    frame.render_widget(Clear, popup_area);
    frame.render_widget(paragraph, popup_area);
}

pub fn render(frame: &mut Frame, app: &mut App) {
    let background = Block::default().style(Style::default().bg(BG_COLOR));
    frame.render_widget(background, frame.area());
    match app.current_screen {
        CurrentScreen::Splash => render_splash_screen(frame, app),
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

    let titles = vec![" 1 Library ", " 2 History ", " 3 Discover ", " 4 Settings "]
        .into_iter()
        .map(|t| Line::from(Span::styled(t, Style::default().fg(FG_COLOR))))
        .collect::<Vec<_>>();
    let tabs = ratatui::widgets::Tabs::new(titles)
        .block(dark_block("Komical ✧", app.tick_count, app.glitch_mode, 91))
        .select(app.main_tab)
        .highlight_style(
            Style::default()
                .fg(TITLE_COLOR)
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
        );
    frame.render_widget(tabs, chunks[0]);

    if app.main_tab == 2 {
        let search_title = if app.input_mode == crate::app::InputMode::Editing {
            " Search (Active) "
        } else {
            " Search "
        };
        let search_block = dark_block(search_title, app.tick_count, app.glitch_mode, 84)
            .border_style(if app.input_mode == crate::app::InputMode::Editing {
                Style::default().fg(get_border_active(app.tick_count, 0))
            } else {
                Style::default().fg(BORDER_INACTIVE)
            });

        let search_text = if app.input_mode == crate::app::InputMode::Editing {
            format!("{}█", app.search_query)
        } else {
            app.search_query.clone()
        };
        let search = Paragraph::new(search_text)
            .block(search_block)
            .style(Style::default().fg(FG_COLOR));
        frame.render_widget(search, chunks[1]);

        let search_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(25), Constraint::Percentage(75)])
            .split(chunks[2]);

        let filter_block = dark_block("Filter", app.tick_count, app.glitch_mode, 0).border_style(
            if app.active_pane == 1 {
                Style::default().fg(get_border_active(app.tick_count, 77))
            } else {
                Style::default().fg(BORDER_INACTIVE)
            },
        );
        let filters = vec!["Any", "Action", "Romance", "Fantasy", "Sci-Fi", "Horror"];
        let mut filter_items = vec![];
        for (i, f) in filters.iter().enumerate() {
            let bg = if i % 2 == 0 { PANEL_ALT } else { PANEL_ALT_2 };
            let prefix = if *f == app.search_filter {
                "◆ "
            } else {
                "  "
            };
            filter_items.push(
                ratatui::widgets::ListItem::new(format!("{}{}", prefix, f))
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
                    .fg(FG_COLOR)
                    .add_modifier(Modifier::BOLD),
            );
        }
        frame.render_stateful_widget(filter_list, search_layout[0], &mut app.filter_list_state);

        let title = if app.search_query.is_empty() {
            format!("Latest Updates ({})", app.search_filter)
        } else {
            format!("Search Results ({})", app.search_filter)
        };
        let content_block = dark_block(&title, app.tick_count, app.glitch_mode, 539).border_style(
            if app.active_pane == 2 {
                Style::default().fg(get_border_active(app.tick_count, 133))
            } else {
                Style::default().fg(BORDER_INACTIVE)
            },
        );
        let mut results_items = vec![];
        if app.is_searching {
            results_items.push(ratatui::widgets::ListItem::new("Searching..."));
        } else if app.search_results.is_empty() {
            results_items.push(ratatui::widgets::ListItem::new(
                "No results yet. Press '/' to search.",
            ));
        } else {
            for (i, manga) in app.search_results.iter().enumerate() {
                results_items.push(ratatui::widgets::ListItem::new(format!(
                    "[{}] {}",
                    i + 1,
                    manga.title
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
                    .fg(FG_COLOR)
                    .add_modifier(Modifier::BOLD),
            );
        }
        frame.render_stateful_widget(content, search_layout[1], &mut app.search_list_state);
    } else if app.main_tab == 1 {
        let title = "Recently Read";
        let content_block = dark_block(&title, app.tick_count, app.glitch_mode, 111)
            .border_style(Style::default().fg(get_border_active(app.tick_count, 77)));
        let mut results_items = vec![];
        if app.history.is_empty() {
            results_items.push(ratatui::widgets::ListItem::new("No reading history yet."));
        } else {
            for (i, bookmark) in app.history.iter().enumerate() {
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
                    .fg(FG_COLOR)
                    .add_modifier(Modifier::BOLD),
            );
        frame.render_stateful_widget(content, chunks[2], &mut app.history_list_state);
    } else if app.main_tab == 0 {
        let library_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[2]);

        let mut bmark_items = vec![];
        if app.bookmarks.is_empty() {
            bmark_items.push(ratatui::widgets::ListItem::new(
                "  No bookmarks yet. Press 'b' in a Manga.",
            ));
        } else {
            for (i, bmark) in app.bookmarks.iter().enumerate() {
                let bg = if i % 2 == 0 { PANEL_ALT } else { PANEL_ALT_2 };
                let item = ratatui::widgets::ListItem::new(format!(" {}", bmark.title))
                    .style(Style::default().bg(bg));
                bmark_items.push(item);
            }
        }
        let b_color = if app.active_pane == 1 {
            get_border_active(app.tick_count, 77)
        } else {
            BORDER_INACTIVE
        };
        let library_block = dark_block("Bookmarks", app.tick_count, app.glitch_mode, 77)
            .border_style(Style::default().fg(b_color));
        let mut menu = ratatui::widgets::List::new(bmark_items)
            .block(library_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 200)));
        if app.active_pane == 1 {
            menu = menu.highlight_style(
                Style::default()
                    .bg(get_highlight_bg(app.tick_count))
                    .fg(FG_COLOR)
                    .add_modifier(Modifier::BOLD),
            );
        }
        frame.render_stateful_widget(menu, library_layout[0], &mut app.library_list_state);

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
            for (i, file) in app.downloaded_files.iter().enumerate() {
                let bg = if i % 2 == 0 { PANEL_ALT } else { PANEL_ALT_2 };
                let item = ratatui::widgets::ListItem::new(format!(" {}", file))
                    .style(Style::default().bg(bg));
                download_items.push(item);
            }
        }
        let d_color = if app.active_pane == 2 {
            get_border_active(app.tick_count, 133)
        } else {
            BORDER_INACTIVE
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
                    .fg(FG_COLOR)
                    .add_modifier(Modifier::BOLD),
            );
        }
        frame.render_stateful_widget(
            downloads_menu,
            library_layout[1],
            &mut app.downloads_list_state,
        );
    } else {
        let settings_block = dark_block("Settings", app.tick_count, app.glitch_mode, 70);
        let inner = settings_block.inner(chunks[2]);
        frame.render_widget(settings_block, chunks[2]);

        let layout = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Horizontal)
            .constraints([
                ratatui::layout::Constraint::Percentage(35),
                ratatui::layout::Constraint::Percentage(65),
            ])
            .split(inner);

        let anime_ascii = "
         ✩°｡⋆⸜ 🎧 ✮
      (ﾉ◕ヮ◕)ﾉ*:･ﾟ✧
        ";

        let stats_text = format!(
            "{}\n\n  「 Otaku Profile 」\n  Chapters Read: {}\n  Pet Level: {}\n\n  「 Configuration 」\n  Download Path: {}\n  Local Music: {}",
            anime_ascii,
            app.total_chapters_read,
            app.pet_level,
            app.config.base_path,
            if app.config.local_music_path.is_empty() {
                "None (komical.toml)"
            } else {
                &app.config.local_music_path
            }
        );
        frame.render_widget(
            Paragraph::new(stats_text).style(Style::default().fg(ACCENT_CYAN)),
            layout[0],
        );

        use ratatui::widgets::{List, ListItem};

        let shortcut_items = vec![
            ListItem::new("「 Global Navigation 」").style(
                Style::default()
                    .fg(TITLE_COLOR)
                    .add_modifier(Modifier::BOLD),
            ),
            ListItem::new(Line::from(vec![
                Span::styled(" [1-4]   ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Switch tabs (Library, History, Discover, Settings)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Tab]   ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Switch focus between Panes"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [q/Esc] ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Go Back or Quit"),
            ])),
            ListItem::new(""),
            ListItem::new("「 Library & Search 」").style(
                Style::default()
                    .fg(TITLE_COLOR)
                    .add_modifier(Modifier::BOLD),
            ),
            ListItem::new(Line::from(vec![
                Span::styled(" [/]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Focus search bar"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [j/k]   ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Scroll lists"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Enter] ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Select item / Read chapter"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [b]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Bookmark Manga"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [d]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Download Chapter"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [X]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Delete Download"),
            ])),
            ListItem::new(""),
            ListItem::new("「 Reading & Tracking 」").style(
                Style::default()
                    .fg(TITLE_COLOR)
                    .add_modifier(Modifier::BOLD),
            ),
            ListItem::new(Line::from(vec![
                Span::styled(" [Space] ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Next Page (Smart scroll)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Right] ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Next Page"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [Left]  ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Previous Page"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [c]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Continue Reading (Earliest unread)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [m]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Toggle Read Status"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [M]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Mark chapter & ALL PREVIOUS as read"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [v]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Visual Select (Bulk actions)"),
            ])),
            ListItem::new(Line::from(vec![
                Span::styled(" [f]     ", Style::default().fg(ACCENT_CYAN)),
                Span::raw("Toggle view mode (Fit / Width)"),
            ])),
        ];

        let shortcuts_list = List::new(shortcut_items)
            .block(Block::default().padding(ratatui::widgets::Padding::new(2, 2, 1, 1)))
            .style(Style::default().fg(FG_COLOR));

        frame.render_widget(shortcuts_list, layout[1]);
    }

    let footer_block = dark_block("", app.tick_count, app.glitch_mode, 14)
        .border_type(ratatui::widgets::BorderType::Plain);
    let mut footer_text = if app.input_mode == crate::app::InputMode::Editing {
        " [Enter] Search  [Esc] Cancel ".to_string()
    } else if app.input_mode == crate::app::InputMode::Command {
        format!(":{}█", app.command_input)
    } else {
        " [1-4] Tabs  [Tab] Focus  [/] Search  [j/k] Navigate  [Enter] Open  [:] Commands  [q] Quit ".to_string()
    };

    if app.is_music_playing {
        let title = std::path::Path::new(&app.config.local_music_path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let viz = get_audio_visualizer(app.tick_count);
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
            spinner(app.tick_count)
        );
    }
    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(FG_COLOR))
        .alignment(ratatui::layout::Alignment::Center)
        .block(footer_block);
    frame.render_widget(footer, chunks[3]);

    // Keep the mascot from covering controls in narrow terminals.
    if chunks[3].width >= 110 {
        let pet_anim = if app.tick_count % 20 < 10 {
            "(◕‿◕✿)"
        } else {
            "(✯◡✯)"
        };
        let pet_text = if app.pet_level > 10 {
            "(ﾉ◕ヮ◕)ﾉ*:･ﾟ✧"
        } else if app.pet_level > 5 {
            "(¬‿¬)"
        } else {
            pet_anim
        };
        let pet_widget = Paragraph::new(format!(" Lv.{} {} ", app.pet_level, pet_text)).style(
            Style::default()
                .fg(Color::Rgb(255, 255, 255))
                .add_modifier(Modifier::BOLD),
        );
        let mut pet_area = chunks[3];
        pet_area.x += pet_area.width.saturating_sub(18);
        pet_area.width = 18;
        frame.render_widget(pet_widget, pet_area);
    }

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
            .style(Style::default().fg(ACCENT_CYAN))
            .alignment(ratatui::layout::Alignment::Center)
            .block(block);

        frame.render_widget(paragraph, popup_area);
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
        Span::styled("[q] Back", Style::default().fg(TITLE_COLOR)),
    ]))
    .style(Style::default().fg(FG_COLOR))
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
            .style(Style::default().fg(BORDER_INACTIVE))
            .block(cover_block);
        frame.render_widget(content, left_chunks[0]);
    }

    // Info pane
    let info_block = dark_block("Information", app.tick_count, app.glitch_mode, 15)
        .border_type(ratatui::widgets::BorderType::Rounded);
    if let Some(manga) = &app.selected_manga {
        let info_text = format!(
            "Status: {}\nType: {}\nYear: {}\n\n{}",
            manga.status, manga.manga_type, manga.year, manga.description
        );
        let info_p = Paragraph::new(info_text)
            .style(Style::default().fg(FG_COLOR))
            .block(info_block)
            .wrap(ratatui::widgets::Wrap { trim: true });
        frame.render_widget(info_p, left_chunks[1]);
    } else {
        let content = Paragraph::new("Loading metadata...")
            .style(Style::default().fg(BORDER_INACTIVE))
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
                style = style.fg(TITLE_COLOR);
            } else if is_read {
                style = style.fg(Color::Rgb(150, 150, 150)); // Grey for read chapters
            } else {
                style = style.fg(FG_COLOR);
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
                .fg(FG_COLOR)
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
        " [j/k] Scroll  [v] Select  [m] Mark Read  [d] Download  [Enter] Read  [q] Back "
            .to_string()
    };

    if app.reader_loading {
        footer_text = format!("{} | ⟳ LOADING READER... ", footer_text);
    }

    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(FG_COLOR))
        .alignment(ratatui::layout::Alignment::Center)
        .block(footer_block);
    frame.render_widget(footer, chunks[2]);

    if let Some(msg) = &app.popup_message {
        let popup_area = centered_rect(60, 20, frame.area());
        frame.render_widget(Clear, popup_area);
        let popup_block = dark_block("✧ Notification ✧", app.tick_count, app.glitch_mode, 126)
            .border_style(Style::default().fg(TITLE_COLOR));
        let popup_text = Paragraph::new(format!("\n\n   {}", msg))
            .style(Style::default().fg(ACCENT_CYAN))
            .block(popup_block)
            .alignment(ratatui::layout::Alignment::Center);
        frame.render_widget(popup_text, popup_area);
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
    let block = if app.zen_mode {
        Block::default().style(Style::default().bg(BG_COLOR))
    } else {
        dark_block(&title, app.tick_count, app.glitch_mode, 42)
    };

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let current_image = app
        .reader_images
        .get(app.current_page)
        .and_then(|x| x.as_ref());
    if app.reader_loading || current_image.is_none() {
        let content = Paragraph::new(format!(
            "\n\n                [ {} LOADING PAGE... ]",
            spinner(app.tick_count)
        ))
        .style(Style::default().fg(get_border_active(app.tick_count, 22)));
        frame.render_widget(content, inner);

        // Show loading progress bar even while loading
        if !app.zen_mode {
            let chapter_label = app.reader_chapter_title.as_deref().unwrap_or("");
            let loading_label = Paragraph::new(format!(
                " {} {} Loading...",
                spinner(app.tick_count),
                chapter_label
            ))
            .style(
                Style::default()
                    .fg(ACCENT_CYAN)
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

            let dyn_img = image::DynamicImage::ImageRgba8(final_img);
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

        if !app.zen_mode {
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
                info_parts.push(format!("「 {} 」", chapter_label));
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
                info_parts.push(format!("{} Preloading next...", spinner(app.tick_count)));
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
                        .fg(PROGRESS_BAR_COLOR)
                        .bg(Color::Rgb(30, 25, 45)),
                )
                .ratio(progress.clamp(0.0, 1.0))
                .label(format!("{}%", pct_val));
            frame.render_widget(gauge, hud_chunks[1]);
        }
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
                .border_style(Style::default().fg(ACCENT_CYAN));
            let popup_text = Paragraph::new(msg.as_str())
                .style(
                    Style::default()
                        .fg(ACCENT_CYAN)
                        .add_modifier(Modifier::BOLD),
                )
                .block(popup_block)
                .alignment(ratatui::layout::Alignment::Center);
            frame.render_widget(popup_text, popup_area);
        }
    }
}
