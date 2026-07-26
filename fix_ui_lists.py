import re

with open('src/ui.rs', 'r') as f:
    text = f.read()

# 1. Update get_border_active
text = text.replace('fn get_border_active(tick: u64) -> Color {', 'fn get_border_active(tick: u64, offset: u64) -> Color {')
text = text.replace('let step = (tick / 10) as usize % colors.len();', 'let step = ((tick + offset) / 10) as usize % colors.len();')

# 2. Update dark_block
text = text.replace('fn dark_block(title: &str, tick: u64) -> Block<\'_> {', 'fn dark_block(title: &str, tick: u64, offset: u64) -> Block<\'_> {')
text = text.replace('get_border_active(tick)', 'get_border_active(tick, offset)')

# 3. Update all dark_block calls
# Use different offsets based on the title string length
def repl(m):
    title = m.group(1)
    offset = len(title) * 7
    return f'dark_block({title}, app.tick_count, {offset})'

text = re.sub(r'dark_block\((.*?),\s*app\.tick_count\)', repl, text)

# 4. Remove the separator hacks from bookmarks and downloads
text = re.sub(r'''let text = ratatui::text::Text::from\(vec!\[
\s*Line::from\(format!\(" \{\}", bmark\.title\)\),
\s*Line::from\(Span::styled\("──────────────────────────────────────────────────", Style::default\(\)\.fg\(Color::DarkGray\)\)\),
\s*\]\);
\s*bmark_items\.push\(ratatui::widgets::ListItem::new\(text\)\);''', 'bmark_items.push(ratatui::widgets::ListItem::new(format!(" {}", bmark.title)));', text)

text = re.sub(r'''let text = ratatui::text::Text::from\(vec!\[
\s*Line::from\(format!\(" \{\}", file\)\),
\s*Line::from\(Span::styled\("──────────────────────────────────────────────────", Style::default\(\)\.fg\(Color::DarkGray\)\)\),
\s*\]\);
\s*download_items\.push\(ratatui::widgets::ListItem::new\(text\)\);''', 'download_items.push(ratatui::widgets::ListItem::new(format!(" {}", file)));', text)

# 5. Add alternating backgrounds using enumerate() for bmarks and downloads
# Bookmarks loop
text = re.sub(r'for bmark in &app\.bookmarks \{.*?\}',
'''for (i, bmark) in app.bookmarks.iter().enumerate() {
                let bg = if i % 2 == 0 { Color::Rgb(15, 15, 15) } else { Color::Rgb(5, 5, 5) };
                let item = ratatui::widgets::ListItem::new(format!(" {}", bmark.title)).style(Style::default().bg(bg));
                bmark_items.push(item);
            }''', text, flags=re.DOTALL)

# Downloads loop
text = re.sub(r'for file in &app\.downloaded_files \{.*?\}',
'''for (i, file) in app.downloaded_files.iter().enumerate() {
                let bg = if i % 2 == 0 { Color::Rgb(15, 15, 15) } else { Color::Rgb(5, 5, 5) };
                let item = ratatui::widgets::ListItem::new(format!(" {}", file)).style(Style::default().bg(bg));
                download_items.push(item);
            }''', text, flags=re.DOTALL)

# 6. Anime Animation in Settings
# We'll replace the static rows in the Settings block with a nice layout containing the animation
settings_re = r'''let settings_block = dark_block\("Settings", app\.tick_count, \d+\);.*?frame\.render_stateful_widget\(table, chunks\[2\], &mut app\.settings_list_state\);'''

anime_code = r'''let settings_block = dark_block("Settings", app.tick_count, 8);
        let inner = settings_block.inner(chunks[2]);
        frame.render_widget(settings_block, chunks[2]);
        
        let frames = [
            "\\n\\n      ( ˘ ▽ ˘ ) \\n     /|      |\\ \\n    / |      | \\ \\n      |      |  \\n     /        \\ ",
            "\\n\\n      ( ˘ ▽ ˘ ) \\n    / |      | \\ \\n   /  |      |  \\ \\n      |      |  \\n     /        \\ ",
            "\\n\\n     \\( ˘ ▽ ˘ )/\\n      |      |  \\n      |      |  \\n      |      |  \\n     /        \\ ",
            "\\n\\n      ( ˘ ▽ ˘ ) \\n    / |      | \\ \\n   /  |      |  \\ \\n      |      |  \\n     /        \\ "
        ];
        let f_idx = (app.tick_count / 15) as usize % frames.len();
        
        use ratatui::layout::{Layout, Direction, Constraint};
        let s_layout = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Percentage(50), Constraint::Percentage(50)]).split(inner);
        
        let mut settings_items = vec![];
        let modes = ["fit", "width"];
        for (i, m) in modes.iter().enumerate() {
            let bg = if i % 2 == 0 { Color::Rgb(15, 15, 15) } else { Color::Rgb(5, 5, 5) };
            let prefix = if app.config.view_mode == *m { "[x]" } else { "[ ]" };
            settings_items.push(ratatui::widgets::ListItem::new(format!(" {} View Mode: {}", prefix, m)).style(Style::default().bg(bg)));
        }
        let s_list = ratatui::widgets::List::new(settings_items).highlight_style(Style::default().bg(get_highlight_bg(app.tick_count)).add_modifier(Modifier::BOLD));
        frame.render_stateful_widget(s_list, s_layout[0], &mut app.settings_list_state);
        
        let anim = Paragraph::new(frames[f_idx]).style(Style::default().fg(Color::Rgb(255, 150, 200))).alignment(ratatui::layout::Alignment::Center);
        frame.render_widget(anim, s_layout[1]);'''

text = re.sub(settings_re, anime_code, text, flags=re.DOTALL)

with open('src/ui.rs', 'w') as f:
    f.write(text)
