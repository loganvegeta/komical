import re
with open('src/ui.rs', 'r') as f:
    content = f.read()

content = content.replace('fn dark_block(title: &str) -> Block<\'_> {', 'fn dark_block(title: &str, tick: u64) -> Block<\'_> {')
content = content.replace('.border_style(Style::default().fg(BORDER_INACTIVE))', '.border_style(Style::default().fg(get_border_active(tick)))')
content = re.sub(r'dark_block\((.*?)\)', r'dark_block(\1, app.tick_count)', content)
# Fix the double tick_count if dark_block was already updated
content = re.sub(r', app.tick_count, app.tick_count\)', r', app.tick_count)', content)

with open('src/ui.rs', 'w') as f:
    f.write(content)
