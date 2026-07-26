use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Style, Modifier},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Clear},
    Frame,
};
use crate::app::{App, CurrentScreen};
use ratatui_image::StatefulImage;

// ═══════════════════════════════════════════════════════
//  Anime Night Sky Theme — 夜の桜
// ═══════════════════════════════════════════════════════
const BG_COLOR: Color = Color::Rgb(0, 0, 0);          // Pure black
const FG_COLOR: Color = Color::Rgb(230, 230, 230);
const TITLE_COLOR: Color = Color::Rgb(255, 255, 255);
const BORDER_INACTIVE: Color = Color::Rgb(55, 55, 55);
const ACCENT_GOLD: Color = Color::Rgb(255, 200, 100);   // Warm lantern gold

fn get_border_active(_tick: u64, offset: u64) -> Color {
    let colors = [
        (80, 100, 120),  // Muted Slate Gray
        (60, 160, 160),  // Soft Teal
        (100, 90, 140),  // Muted Indigo
        (120, 130, 140), // Steel Gray
    ];
    let (r, g, b) = colors[(offset as usize) % colors.len()];
    Color::Rgb(r, g, b)
}

fn get_highlight_bg(tick: u64) -> Color {
    let t = (tick % 80) as f32 / 80.0 * 3.14159 * 2.0;
    let factor = (t.sin() + 1.0) / 2.0;
    Color::Rgb(30 + (20.0 * factor) as u8, 30 + (20.0 * factor) as u8, 40 + (20.0 * factor) as u8)
}

fn spinner(tick: u64) -> char {
    let frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    frames[(tick as usize / 2) % frames.len()]
}

fn dark_block(title: &str, tick: u64, offset: u64) -> Block<'_> {
    Block::default()
        .title(Line::from(Span::styled(
            format!(" {} ", title),
            Style::default().fg(TITLE_COLOR).add_modifier(Modifier::BOLD)
        )))
        .title_alignment(ratatui::layout::Alignment::Center)
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Thick)
        .border_style(Style::default().fg(get_border_active(tick, offset)).bg(BG_COLOR))
        .style(Style::default().bg(BG_COLOR).fg(FG_COLOR))
}

pub fn render(frame: &mut Frame, app: &mut App) {
    let background = Block::default().style(Style::default().bg(BG_COLOR));
    frame.render_widget(background, frame.area());
    
    // Draw particles
    let area = frame.area();
    let buf = frame.buffer_mut();
    for p in &app.particles {
        let x = p.x.round() as i32;
        let y = p.y.round() as i32;
        if x >= area.x as i32 && x < (area.x + area.width) as i32 &&
           y >= area.y as i32 && y < (area.y + area.height) as i32 {
            let color = if p.char == '✿' { Color::Rgb(255, 180, 200) } else { Color::Rgb(255, 140, 180) };
            buf.set_string(x as u16, y as u16, p.char.to_string(), Style::default().fg(color).bg(BG_COLOR));
        }
    }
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

    let titles = vec![" ✿ Library ", " ✿ Search ", " ✿ Settings "]
        .into_iter()
        .map(|t| Line::from(Span::styled(t, Style::default().fg(FG_COLOR))))
        .collect::<Vec<_>>();
    let tabs = ratatui::widgets::Tabs::new(titles)
        .block(dark_block("✧ Komical ✧", app.tick_count, 91))
        .select(app.main_tab)
        .highlight_style(Style::default().fg(TITLE_COLOR).add_modifier(Modifier::BOLD).add_modifier(Modifier::REVERSED));
    frame.render_widget(tabs, chunks[0]);

    if app.main_tab == 1 {
        let search_title = if app.input_mode == crate::app::InputMode::Editing { " Search (Active) " } else { " Search " };
        let search_block = dark_block(search_title, app.tick_count, 84)
            .border_style(if app.input_mode == crate::app::InputMode::Editing { Style::default().fg(get_border_active(app.tick_count, 0)) } else { Style::default().fg(BORDER_INACTIVE) });
        
        let search_text = if app.input_mode == crate::app::InputMode::Editing {
            format!("{}█", app.search_query)
        } else {
            app.search_query.clone()
        };
        let search = Paragraph::new(search_text).block(search_block).style(Style::default().fg(FG_COLOR));
        frame.render_widget(search, chunks[1]);

        let title = if app.search_query.is_empty() {
            format!("Latest Updates - Filter: {}", app.search_filter)
        } else {
            format!("Search Results - Filter: {}", app.search_filter)
        };
        let content_block = dark_block(&title, app.tick_count, 539);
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
        let mut content = ratatui::widgets::List::new(results_items)
            .block(content_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 220)));
        if app.active_pane == 2 {
            content = content.highlight_style(Style::default().bg(get_highlight_bg(app.tick_count)).fg(FG_COLOR).add_modifier(Modifier::BOLD));
        }
        frame.render_stateful_widget(content, chunks[2], &mut app.search_list_state);
    } else if app.main_tab == 0 {
        let library_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[2]);
            
        let mut bmark_items = vec![];
        if app.bookmarks.is_empty() {
            bmark_items.push(ratatui::widgets::ListItem::new("  No bookmarks yet. Press 'b' in a Manga."));
        } else {
            for (i, bmark) in app.bookmarks.iter().enumerate() {
                let bg = if i % 2 == 0 { Color::Rgb(15, 15, 15) } else { Color::Rgb(5, 5, 5) };
                let item = ratatui::widgets::ListItem::new(format!(" {}", bmark.title)).style(Style::default().bg(bg));
                bmark_items.push(item);
            }
        }
        let b_color = if app.active_pane == 1 { get_border_active(app.tick_count, 77) } else { BORDER_INACTIVE };
        let library_block = dark_block("Bookmarks", app.tick_count, 77).border_style(Style::default().fg(b_color));
        let mut menu = ratatui::widgets::List::new(bmark_items)
            .block(library_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 220)));
        if app.active_pane == 1 {
            menu = menu.highlight_style(Style::default().bg(get_highlight_bg(app.tick_count)).fg(FG_COLOR).add_modifier(Modifier::BOLD));
        }
        frame.render_stateful_widget(menu, library_layout[0], &mut app.library_list_state);

        let mut download_items = vec![];
        if app.downloaded_files.is_empty() {
            download_items.push(ratatui::widgets::ListItem::new("  No downloaded chapters."));
        } else {
            for (i, file) in app.downloaded_files.iter().enumerate() {
                let bg = if i % 2 == 0 { Color::Rgb(15, 15, 15) } else { Color::Rgb(5, 5, 5) };
                let item = ratatui::widgets::ListItem::new(format!(" {}", file)).style(Style::default().bg(bg));
                download_items.push(item);
            }
        }
        let d_color = if app.active_pane == 2 { get_border_active(app.tick_count, 133) } else { BORDER_INACTIVE };
        let downloads_block = dark_block("Offline Downloads", app.tick_count, 133).border_style(Style::default().fg(d_color));
        let mut downloads_menu = ratatui::widgets::List::new(download_items)
            .block(downloads_block)
            .style(Style::default().fg(Color::Rgb(200, 200, 220)));
        if app.active_pane == 2 {
            downloads_menu = downloads_menu.highlight_style(Style::default().bg(get_highlight_bg(app.tick_count)).fg(FG_COLOR).add_modifier(Modifier::BOLD));
        }
        frame.render_stateful_widget(downloads_menu, library_layout[1], &mut app.downloads_list_state);
    } else {
        let settings_block = dark_block("Settings", app.tick_count, 70);
        
        use ratatui::widgets::{Table, Row};
        use ratatui::layout::{Layout, Direction, Constraint};

        let rows = vec![
            Row::new(vec!["[1], [2], [3]", "Switch between Library, Search, and Settings tabs"]),
            Row::new(vec!["[Tab]", "Switch focus between Bookmarks and Downloads"]),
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
            .header(Row::new(vec!["Hotkey", "Action"]).style(Style::default().add_modifier(Modifier::BOLD).fg(TITLE_COLOR)))
            .block(Block::default().padding(ratatui::widgets::Padding::new(2, 2, 1, 1)))
            .column_spacing(2);

        let settings_block = dark_block("Settings", app.tick_count, 70);
        let inner = settings_block.inner(chunks[2]);
        frame.render_widget(settings_block, chunks[2]);

        let layout = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Vertical)
            .constraints([ratatui::layout::Constraint::Length(4), ratatui::layout::Constraint::Min(0)])
            .split(inner);
            
        let path_text = format!(" Download Path: {} ", app.config.base_path);
        frame.render_widget(Paragraph::new(path_text).style(Style::default().fg(get_border_active(app.tick_count, 11))), layout[0]);
        frame.render_widget(table, layout[1]);
    }

    let footer_block = dark_block("", app.tick_count, 14).border_type(ratatui::widgets::BorderType::Plain);
    let mut footer_text = if app.input_mode == crate::app::InputMode::Editing {
        " [Enter] Search  [Esc] Cancel ".to_string()
    } else {
        " [1/2/3] Tabs  [Tab] Panes  [/] Search  [↑/↓/←/→] Nav  [Enter] View  [f] Filter  [b] Bookmark  [X] Del  [q] Quit ".to_string()
    };
    
    if app.reader_loading {
        footer_text = format!("{} | {} LOADING READER... ", footer_text, spinner(app.tick_count));
    }
    let footer = Paragraph::new(footer_text)
        .style(Style::default().fg(FG_COLOR))
        .alignment(ratatui::layout::Alignment::Center)
        .block(footer_block);
    frame.render_widget(footer, chunks[3]);

    // Draw the Pet
    let pet_anim = if app.tick_count % 20 < 10 { "(^-^)" } else { "(>_<)" };
    let pet_text = if app.pet_level > 10 { "ʕ•ᴥ•ʔ" } else if app.pet_level > 5 { "[o_o]" } else { pet_anim };
    let pet_widget = Paragraph::new(format!(" Lv.{} {} ", app.pet_level, pet_text))
        .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
    let mut pet_area = chunks[3];
    pet_area.x = pet_area.width.saturating_sub(18);
    pet_area.width = 18;
    frame.render_widget(pet_widget, pet_area);

    if app.filter_popup_open {
        let area = frame.area();
        let popup_width = 30;
        let popup_height = 8;
        let popup_x = area.x + (area.width.saturating_sub(popup_width)) / 2;
        let popup_y = area.y + (area.height.saturating_sub(popup_height)) / 2;
        let popup_area = ratatui::layout::Rect::new(popup_x, popup_y, popup_width, popup_height);
        
        frame.render_widget(Clear, popup_area);
        
        let block = dark_block("Filter Genre", app.tick_count, 0)
            .border_type(ratatui::widgets::BorderType::Double);
            
        let filters = vec!["Any (New Releases)", "Action", "Romance", "Fantasy", "Sci-Fi", "Horror"];
        let mut items = vec![];
        for (i, f) in filters.iter().enumerate() {
            let style = if i == app.filter_popup_selected {
                Style::default().bg(Color::Rgb(100, 100, 150)).fg(Color::Black).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            let prefix = if i == app.filter_popup_selected { "> " } else { "  " };
            items.push(ratatui::widgets::ListItem::new(format!("{}{}", prefix, f)).style(style));
        }
        
        let list = ratatui::widgets::List::new(items).block(block);
        frame.render_widget(list, popup_area);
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

    let manga_title = app.selected_manga.as_ref()
        .map(|m| format!("{} ({})", m.title.as_str(), m.year.as_str()))
        .unwrap_or("Manga Details".to_string());

    let header_block = dark_block(&manga_title, app.tick_count, 84);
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
    let cover_block = dark_block("Cover Art", app.tick_count, 77).border_type(ratatui::widgets::BorderType::Rounded);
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
    let info_block = dark_block("Information", app.tick_count, 15).border_type(ratatui::widgets::BorderType::Rounded);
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
    let chapters_block = dark_block("Chapters", app.tick_count, 70).border_type(ratatui::widgets::BorderType::Rounded);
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
                style = style.bg(Color::Rgb(91, 96, 120)).fg(Color::White); // Visible visual selection
            } else if is_read && is_downloaded {
                style = style.fg(TITLE_COLOR);
            } else if is_read {
                style = style.fg(Color::Rgb(130, 110, 180)); // Brighter soft violet for read chapters
            } else {
                style = style.fg(FG_COLOR);
            }
            
            let item = ratatui::widgets::ListItem::new(text).style(style);
            chapter_items.push(item);
        }
    }

    let chapters_list = ratatui::widgets::List::new(chapter_items).block(chapters_block)
        .highlight_style(Style::default().bg(get_highlight_bg(app.tick_count)).fg(FG_COLOR).add_modifier(Modifier::BOLD));
    frame.render_stateful_widget(chapters_list, main_chunks[1], &mut app.chapter_list_state);

    let footer_block = dark_block("", app.tick_count, 14);
    
    let mut footer_text = if let Some(status) = &app.download_status {
        format!(" [j/k] Scroll  [v] Select  [m] Mark Read  [d] Download  [Enter] Read  [q] Back | ⟳ {} ", status)
    } else {
        " [j/k] Scroll  [v] Select  [m] Mark Read  [d] Download  [Enter] Read  [q] Back ".to_string()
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
        let popup_block = dark_block("✧ Notification ✧", app.tick_count, 126).border_style(Style::default().fg(TITLE_COLOR));
        let popup_text = Paragraph::new(format!("\n\n   {}", msg))
            .style(Style::default().fg(ACCENT_GOLD))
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
    let area = frame.area();
    let title = format!("Reader (Page {}/{}) - Zoom: {:.1}x - Mode: {} - [f] Toggle Mode [+/-] Zoom", 
        app.current_page + 1, 
        app.reader_pages.len(),
        app.reader_zoom,
        app.config.view_mode
    );
    let block = if app.zen_mode {
        Block::default().style(Style::default().bg(BG_COLOR))
    } else {
        dark_block(&title, app.tick_count, 42)
    };
    
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let current_image = app.reader_images.get(app.current_page).and_then(|x| x.as_ref());
    if app.reader_loading || current_image.is_none() {
        let content = Paragraph::new(format!("\n\n                [ {} LOADING PAGE... ]", spinner(app.tick_count)))
            .style(Style::default().fg(get_border_active(app.tick_count, 22)));
        frame.render_widget(content, inner);
        return;
    }

    if let Some(img) = current_image {
        let cw = app.picker.font_size().width as f32;
        let ch = app.picker.font_size().height as f32;
        let term_w = inner.width as f32 * cw;
        let term_h = inner.height as f32 * ch;

        if term_w == 0.0 || term_h == 0.0 { return; }

        let zoom = app.reader_zoom;
        let iw = img.width() as f32;
        let ih = img.height() as f32;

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

        if crop_w > iw { crop_w = iw; }
        if crop_h > ih { crop_h = ih; }
        if crop_w < 1.0 { crop_w = 1.0; }
        if crop_h < 1.0 { crop_h = 1.0; }

        let crop_x = (iw - crop_w) / 2.0;
        let mut crop_y = app.reader_scroll_y as f32;

        if crop_y + crop_h > ih {
            crop_y = ih - crop_h;
        }
        if crop_y < 0.0 { crop_y = 0.0; }
        
        // Save clamped scroll back
        app.reader_scroll_y = crop_y as u32;

        let cell_w = crop_w / cw;
        let cell_h = crop_h / ch;

        let scale_w = inner.width as f32 / cell_w;
        let scale_h = inner.height as f32 / cell_h;
        let scale = if app.config.view_mode == "width" { scale_w } else { scale_w.min(scale_h) };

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

        if app.processed_image_cache.is_none() || 
           app.processed_image_cache.as_ref().unwrap().0 != cache_key.0 ||
           app.processed_image_cache.as_ref().unwrap().1 != cache_key.1 ||
           app.processed_image_cache.as_ref().unwrap().2 != cache_key.2 ||
           app.processed_image_cache.as_ref().unwrap().3 != cache_key.3 ||
           app.processed_image_cache.as_ref().unwrap().4 != cache_key.4 ||
           app.processed_image_cache.as_ref().unwrap().5 != cache_key.5 {
               
            // Crop the image
            let cropped = image::imageops::crop_imm(
                img, 
                crop_x as u32, 
                crop_y as u32, 
                crop_w as u32, 
                crop_h as u32
            ).to_image();
            
            // Manually resize to EXACT pixel dimensions to force 1:1 cell mapping
            let target_pixel_w = (final_w as f32 * cw).max(1.0) as u32;
            let target_pixel_h = (final_h as f32 * ch).max(1.0) as u32;
            
            let resized = image::imageops::resize(
                &cropped,
                target_pixel_w,
                target_pixel_h,
                image::imageops::FilterType::Triangle
            );

            let mut final_img = resized;
            if app.night_mode {
                image::imageops::colorops::brighten_in_place(&mut final_img, -60);
            }

            let dyn_img = image::DynamicImage::ImageRgba8(final_img);
            let image_state = app.picker.new_resize_protocol(dyn_img);
            
            app.processed_image_cache = Some((
                cache_key.0,
                cache_key.1,
                cache_key.2,
                cache_key.3,
                cache_key.4,
                cache_key.5,
                image_state
            ));
        }

        let image_widget = ratatui_image::StatefulImage::default();
        if let Some(ref mut cache) = app.processed_image_cache {
            frame.render_stateful_widget(image_widget, centered_inner, &mut cache.6);
        }
        
        if !app.zen_mode {
            let progress = if app.reader_pages.is_empty() { 0.0 } else { (app.current_page as f64) / (app.reader_pages.len().saturating_sub(1).max(1) as f64) };
            let gauge = ratatui::widgets::Gauge::default()
                .block(Block::default().borders(Borders::NONE))
                .gauge_style(Style::default().fg(Color::Rgb(100, 200, 200)).bg(Color::Rgb(30, 30, 30)))
                .ratio(progress)
                .label(format!("{:.0}%", progress * 100.0));
            let mut gauge_area = area;
            gauge_area.y = area.y + area.height.saturating_sub(1);
            gauge_area.height = 1;
            frame.render_widget(gauge, gauge_area);
        }
    }
}
