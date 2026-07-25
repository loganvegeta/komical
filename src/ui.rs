use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Clear},
    Frame,
};
use crate::app::{App, CurrentScreen};
use ratatui_image::StatefulImage;

fn dark_block(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .title(format!(" {} ", title))
        .border_style(Style::default().fg(Color::DarkGray))
        .style(Style::default().bg(Color::Rgb(0, 0, 0)).fg(Color::White))
}

pub fn render(frame: &mut Frame, app: &mut App) {
    let background = Block::default().style(Style::default().bg(Color::Rgb(0, 0, 0)).fg(Color::Gray));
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

    let titles = vec![" [1] Library ", " [2] Search ", " [3] Settings "]
        .into_iter()
        .map(|t| Line::from(Span::styled(t, Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))))
        .collect::<Vec<_>>();
    let tabs = ratatui::widgets::Tabs::new(titles)
        .block(dark_block(" Komical v1.0.0 "))
        .select(app.main_tab)
        .highlight_style(Style::default().fg(Color::Yellow).add_modifier(ratatui::style::Modifier::BOLD));
    frame.render_widget(tabs, chunks[0]);

    if app.main_tab == 1 {
        let search_title = if app.input_mode == crate::app::InputMode::Editing { " Search (Active) " } else { " Search " };
    let search_block = dark_block(search_title)
            .border_style(if app.input_mode == crate::app::InputMode::Editing { Style::default().fg(Color::Cyan) } else { Style::default().fg(Color::DarkGray) });
        
        let search_text = if app.input_mode == crate::app::InputMode::Editing {
            format!("{}█", app.search_query)
        } else {
            app.search_query.clone()
        };
        let search = Paragraph::new(search_text).block(search_block);
        frame.render_widget(search, chunks[1]);

        let content_block = dark_block("Search Results");
        let mut results_items = vec![];
        if app.is_searching {
            results_items.push(ratatui::widgets::ListItem::new("Searching..."));
        } else if app.search_results.is_empty() {
            results_items.push(ratatui::widgets::ListItem::new("No results yet. Press '/' to search."));
        } else {
            for (i, manga) in app.search_results.iter().enumerate() {
                results_items.push(ratatui::widgets::ListItem::new(format!("[{}] {}", i + 1, manga.title)));
            }
        }
        let content = ratatui::widgets::List::new(results_items).block(content_block)
            .highlight_style(Style::default().fg(Color::Rgb(0, 0, 0)).bg(Color::White).add_modifier(ratatui::style::Modifier::BOLD));
        frame.render_stateful_widget(content, chunks[2], &mut app.search_list_state);
    } else if app.main_tab == 0 {
        let library_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[2]);
            
        let mut library_items = vec![];
        if app.bookmarks.is_empty() {
            library_items.push(ratatui::widgets::ListItem::new("No bookmarks yet.").style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0))));
        } else {
            for b in &app.bookmarks {
                library_items.push(ratatui::widgets::ListItem::new(format!("🔖 {}", b.title)).style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0))));
            }
        }
        let b_color = if app.active_pane == 1 { Color::Cyan } else { Color::DarkGray };
        let library_block = dark_block("Bookmarks").border_style(Style::default().fg(b_color));
        let menu = ratatui::widgets::List::new(library_items).block(library_block)
            .highlight_style(Style::default().fg(Color::Rgb(0, 0, 0)).bg(Color::White).add_modifier(ratatui::style::Modifier::BOLD));
        frame.render_stateful_widget(menu, library_layout[0], &mut app.library_list_state);

        let mut download_items = vec![];
        if app.downloaded_files.is_empty() {
            download_items.push(ratatui::widgets::ListItem::new("No downloaded chapters.").style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0))));
        } else {
            for file in &app.downloaded_files {
                download_items.push(ratatui::widgets::ListItem::new(format!("💾 {}", file)).style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0))));
            }
        }
        let d_color = if app.active_pane == 2 { Color::Cyan } else { Color::DarkGray };
        let downloads_block = dark_block("Offline Downloads").border_style(Style::default().fg(d_color));
        let downloads_menu = ratatui::widgets::List::new(download_items).block(downloads_block)
            .highlight_style(Style::default().fg(Color::Rgb(0, 0, 0)).bg(Color::White).add_modifier(ratatui::style::Modifier::BOLD));
        frame.render_stateful_widget(downloads_menu, library_layout[1], &mut app.downloads_list_state);
    } else {
        let settings_block = dark_block("Settings");
        
        use ratatui::widgets::{Table, Row};
        use ratatui::layout::{Layout, Direction, Constraint};

        let rows = vec![
            Row::new(vec!["[1], [2], [3]", "Switch between Library, Search, and Settings tabs"]),
            Row::new(vec!["[/]", "Focus the search bar (Press Esc to cancel)"]),
            Row::new(vec!["[j] / [k] (or Up/Down)", "Scroll lists (Manga, Chapters, Search Results)"]),
            Row::new(vec!["[Enter]", "Select Item or Start Reading"]),
            Row::new(vec!["[b]", "Bookmark or un-bookmark a Manga (in Manga Details)"]),
            Row::new(vec!["[d]", "Download selected chapter (in Manga Details)"]),
            Row::new(vec!["[v]", "Start/Stop Visual Selection (for bulk actions)"]),
            Row::new(vec!["[m]", "Mark chapter(s) as Read/Unread (supports visual mode)"]),
            Row::new(vec!["[M] (Shift+M)", "Mark chapter and ALL PREVIOUS as Read"]),
            Row::new(vec!["[c]", "Resume Reading (jumps to earliest unread chapter)"]),
            Row::new(vec!["[Space] / [Right]", "Next Page (in Reader)"]),
            Row::new(vec!["[Left]", "Previous Page (in Reader)"]),
            Row::new(vec!["[g] / [G]", "Jump to Top / Bottom of List"]),
            Row::new(vec!["[PageUp] / [PageDown]", "Fast Scroll"]),
            Row::new(vec!["[f]", "Toggle Image Slicing (Fit-to-Width vs Original)"]),
            Row::new(vec!["[X] (Shift+X)", "Delete Download (in Downloads Tab)"]),
            Row::new(vec!["[A]", "Mark ALL Chapters as Read"]),
            Row::new(vec!["[q] / [Esc]", "Go Back or Quit"]),
        ];

        let table = Table::new(rows, [Constraint::Length(25), Constraint::Min(40)])
            .header(Row::new(vec!["Hotkey", "Action"]).style(Style::default().add_modifier(ratatui::style::Modifier::BOLD).fg(Color::Yellow)))
            .block(Block::default().padding(ratatui::widgets::Padding::new(2, 2, 1, 1)))
            .column_spacing(2);

        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(4), Constraint::Min(0)])
            .split(settings_block.inner(chunks[2]));

        frame.render_widget(settings_block, chunks[2]);
        
        let path_text = format!("\n  \u{1f4c2} Config File: komical.toml\n  \u{1f4c2} Downloads: {}/downloads\n  \u{1f4c2} Database: {}/komical.db\n  \u{1f338} Komical Settings", app.base_path, app.base_path);
        frame.render_widget(Paragraph::new(path_text).style(Style::default().fg(Color::Cyan).bg(Color::Rgb(0, 0, 0))), layout[0]);
        frame.render_widget(table, layout[1]);
    }

    let footer_block = dark_block("");
    let footer_text = if app.input_mode == crate::app::InputMode::Editing {
        "[Enter] Search  [Esc] Cancel"
    } else {
        "[1/2/3] Tabs  [/] Search  [↑/↓/←/→] Nav  [Enter] View  [b] Bookmark  [X] Del  [q] Quit"
    };
    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
        .block(footer_block);
    frame.render_widget(footer, chunks[3]);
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

    let manga_title = app.selected_manga.as_ref()
        .map(|m| format!("{} ({})", m.title.as_str(), m.year.as_str()))
        .unwrap_or("Manga Details".to_string());

    let header_block = dark_block(&manga_title);
    let header = Paragraph::new(Line::from(vec![
        Span::raw("                           "),
        Span::styled("[q] Back", Style::default().fg(Color::Yellow).bg(Color::Rgb(0, 0, 0))),
    ]))
    .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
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
    let cover_block = dark_block("Cover Art");
    if let Some(ref mut image_state) = app.image_state {
        let image_widget = StatefulImage::default();
        let inner_area = cover_block.inner(left_chunks[0]);
        frame.render_widget(cover_block, left_chunks[0]);
        frame.render_stateful_widget(image_widget, inner_area, image_state);
    } else {
        let content = Paragraph::new("\n\n                [ LOADING COVER... ]")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
            .block(cover_block);
        frame.render_widget(content, left_chunks[0]);
    }

    // Info pane
    let info_block = dark_block("Information");
    if let Some(manga) = &app.selected_manga {
        let info_text = format!(
            "Status: {}\nType: {}\nYear: {}\n\n{}",
            manga.status, manga.manga_type, manga.year, manga.description
        );
        let info_p = Paragraph::new(info_text)
            .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
            .block(info_block)
            .wrap(ratatui::widgets::Wrap { trim: true });
        frame.render_widget(info_p, left_chunks[1]);
    } else {
        let content = Paragraph::new("Loading metadata...")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
            .block(info_block);
        frame.render_widget(content, left_chunks[1]);
    }

    // Chapters pane
    let chapters_block = dark_block("Chapters");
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
                style = style.bg(Color::Rgb(60, 60, 100)).fg(Color::White);
            } else if is_read && is_downloaded {
                style = style.fg(Color::Rgb(100, 200, 100));
            } else if is_read {
                style = style.fg(Color::DarkGray);
            }
            
            let item = ratatui::widgets::ListItem::new(text).style(style);
            chapter_items.push(item);
        }
    }

    let chapters_list = ratatui::widgets::List::new(chapter_items).block(chapters_block)
        .highlight_style(Style::default().fg(Color::Rgb(0, 0, 0)).bg(Color::White).add_modifier(ratatui::style::Modifier::BOLD));
    frame.render_stateful_widget(chapters_list, main_chunks[1], &mut app.chapter_list_state);

    let footer_block = dark_block("");
    
    let footer_text = if let Some(status) = &app.download_status {
        format!("[j/k] Scroll  [v] Select  [m] Mark Read  [d] Download  [Enter] Read  [q] Back | STATUS: {}", status)
    } else {
        "[j/k] Scroll  [v] Select  [m] Mark Read  [d] Download  [Enter] Read  [q] Back".to_string()
    };
    
    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
        .block(footer_block);
    frame.render_widget(footer, chunks[2]);

    if let Some(msg) = &app.popup_message {
        let popup_area = centered_rect(60, 20, frame.area());
        frame.render_widget(Clear, popup_area);
        let popup_block = dark_block("Notification").border_style(Style::default().fg(Color::Yellow));
        let popup_text = Paragraph::new(format!("\n\n   {}", msg))
            .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
            .block(popup_block)
            .alignment(ratatui::layout::Alignment::Center);
        frame.render_widget(popup_text, popup_area);
    }
}

// Helper function to render a centered rectangle for popups
fn centered_rect(percent_x: u16, percent_y: u16, r: ratatui::layout::Rect) -> ratatui::layout::Rect {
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
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let header_block = dark_block("Reader Mode");
    
    let ch_title = if let Some(i) = app.chapter_list_state.selected() {
        if let Some(ch) = app.chapters.get(i) {
            ch.title.clone()
        } else { "Loading...".to_string() }
    } else { "Loading...".to_string() };

    let page_info = if !app.reader_pages.is_empty() {
        format!("(Page {}/{})", app.current_page + 1, app.reader_pages.len())
    } else {
        "".to_string()
    };

    let header = Paragraph::new(format!("{} {}", ch_title, page_info))
        .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
        .block(header_block);
    frame.render_widget(header, chunks[0]);

    let content_block = dark_block("").borders(Borders::ALL);
    
    if app.reader_loading {
        let content = Paragraph::new("\n\n\n\n\n                [ DOWNLOADING / LOADING PAGE... ]")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
            .block(content_block);
        frame.render_widget(content, chunks[1]);
    } else if let Some(ref mut image_state) = app.reader_image_state {
        let image_widget = StatefulImage::default();
        let inner_area = content_block.inner(chunks[1]);
        frame.render_widget(content_block, chunks[1]);
        frame.render_stateful_widget(image_widget, inner_area, image_state);
    } else {
        let content = Paragraph::new("\n\n\n\n\n                [ NO IMAGE FOUND ]")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
            .block(content_block);
        frame.render_widget(content, chunks[1]);
    }

    let footer_block = dark_block("").borders(Borders::ALL);
    let mode_indicator = if app.fit_to_width { "FIT" } else { "FULL" };
    let footer = Paragraph::new(format!("[Space/→] Next  [←] Prev  [f] {} Mode  [q] Back", mode_indicator))
        .style(Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 0)))
        .block(footer_block);
    frame.render_widget(footer, chunks[2]);
}
