import re

with open('src/ui.rs', 'r') as f:
    text = f.read()

# 1. Colors
text = re.sub(r'const BG_COLOR: Color = Color::Rgb\(12, 10, 28\);.*?const ACCENT_GOLD: Color = Color::Rgb\(255, 200, 100\);',
'''const BG_COLOR: Color = Color::Rgb(0, 0, 0);          // Pure black
const FG_COLOR: Color = Color::Rgb(230, 230, 230);
const TITLE_COLOR: Color = Color::Rgb(255, 255, 255);
const BORDER_INACTIVE: Color = Color::Rgb(55, 55, 55);
const ACCENT_GOLD: Color = Color::Rgb(255, 200, 100);''', text, flags=re.DOTALL)

# 2. Border active
text = re.sub(r'fn get_border_active\(tick: u64\) -> Color \{.*?\}',
'''fn get_border_active(tick: u64) -> Color {
    let colors = [
        (0, 150, 200),
        (0, 200, 80),
        (200, 200, 0),
        (200, 40, 40),
        (200, 80, 150),
        (120, 0, 200),
    ];
    let step = (tick / 10) as usize % colors.len();
    let (r, g, b) = colors[step];
    Color::Rgb(r, g, b)
}''', text, flags=re.DOTALL)

# 3. Highlight bg
text = re.sub(r'fn get_highlight_bg\(tick: u64\) -> Color \{.*?\}',
'''fn get_highlight_bg(tick: u64) -> Color {
    let t = (tick % 80) as f32 / 80.0 * 3.14159 * 2.0;
    let factor = (t.sin() + 1.0) / 2.0;
    Color::Rgb(30 + int(20.0 * factor), 30 + int(20.0 * factor), 40 + int(20.0 * factor))
}'''.replace('int(', '(this_is_wrong'), text, flags=re.DOTALL)
text = text.replace('(this_is_wrong', '(')
text = re.sub(r'Color::Rgb\(30 \+ \(20.0 \* factor\), 30 \+ \(20.0 \* factor\), 40 \+ \(20.0 \* factor\)\)', 'Color::Rgb(30 + (20.0 * factor) as u8, 30 + (20.0 * factor) as u8, 40 + (20.0 * factor) as u8)', text)

# 4. Remove sakura
text = re.sub(r'pub fn render\(frame: &mut Frame, app: &mut App\) \{.*match app.current_screen \{',
'''pub fn render(frame: &mut Frame, app: &mut App) {
    let background = Block::default().style(Style::default().bg(BG_COLOR));
    frame.render_widget(background, frame.area());
    match app.current_screen {''', text, flags=re.DOTALL)

# 5. Clean tabs
text = text.replace('let titles = vec![" ✿ Library ", " ✦ Search ", " ✧ Settings "]', 'let titles = vec![" Library ", " Search ", " Settings "]')
text = text.replace('.map(|t| Line::from(Span::styled(t, Style::default().fg(Color::Rgb(255, 182, 193)))))', '.map(|t| Line::from(Span::styled(t, Style::default().fg(FG_COLOR))))')
text = text.replace('.block(dark_block(" ✧･ﾟ: *✧･ﾟ:* Komical *:･ﾟ✧*:･ﾟ✧ ", app.tick_count))', '.block(dark_block(" Komical ", app.tick_count))')
text = text.replace('.highlight_style(Style::default().fg(Color::Rgb(255, 105, 180)).add_modifier(Modifier::BOLD).add_modifier(Modifier::REVERSED))', '.highlight_style(Style::default().fg(TITLE_COLOR).add_modifier(Modifier::BOLD).add_modifier(Modifier::REVERSED))')
text = text.replace('.divider(" 🎀 ");', '.divider("|");')

# 6. Reader Images logic
text = text.replace('''    if app.reader_loading || app.reader_image.is_none() {
        let content = Paragraph::new("\\n\\n                [ LOADING PAGE... ]")
            .style(Style::default().fg(get_border_active(app.tick_count)));
        frame.render_widget(content, inner);
        return;
    }

    if let Some(ref img) = app.reader_image {''', '''    let current_image = app.reader_images.get(app.current_page).and_then(|x| x.as_ref());
    if app.reader_loading || current_image.is_none() {
        let content = Paragraph::new("\\n\\n                [ LOADING PAGE... ]")
            .style(Style::default().fg(get_border_active(app.tick_count)));
        frame.render_widget(content, inner);
        return;
    }

    if let Some(img) = current_image {''')

# 7. Reader Scale logic
text = text.replace('''        let scale_w = inner.width as f32 / cell_w;
        let scale_h = inner.height as f32 / cell_h;
        let scale = scale_w.min(scale_h);''', '''        let scale_w = inner.width as f32 / cell_w;
        let scale_h = inner.height as f32 / cell_h;
        let scale = if app.config.view_mode == "width" { scale_w } else { scale_w.min(scale_h) };''')

with open('src/ui.rs', 'w') as f:
    f.write(text)
