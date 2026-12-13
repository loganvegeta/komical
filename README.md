# ✧ Komical ✧

Komical is a terminal manga reader built in Rust. It browses Mangapill, tracks your library and reading progress locally, and supports offline chapters.

## 🌸 Features

- **Paged discovery**: Browse beyond the first 50 results with genre, status, type, and year filters.
- **Latest chapters**: See unread chapters for bookmarked titles and a Continue Reading shelf.
- **Reader progress**: Resume chapter, page, scroll, zoom, and view mode; use thumbnails and a chapter-end card.
- **Library organization**: Cover grid/list, sort, fuzzy search, unread counts, tags, collections, notes, ratings, and favorites.
- **Data controls**: JSON backup/import, cache quota and cleanup, diagnostics export, and theme presets.
- **Native TUI Rendering**: Renders manga directly inside your terminal using `ratatui` and native cell-based protocols.
- **Adaptable appearance**: Sakura, high-contrast, and color-blind-friendly themes; compact layouts for smaller terminals.
- **Optional audio**: Plays a local music file when configured.
- **Local Library**: Fully integrated offline downloading. Read offline, track your read history, and bookmark series in your library backed by SQLite.
- **Smart Image Scaling**: "Width" mode seamlessly centers and maps images to the screen width, while "Fit" mode perfectly shrinks full pages to stay in bounds, bypassing alignment issues.

## ⚙️ Installation

1. Ensure you have Rust installed (`cargo`).
2. You will need a terminal emulator that supports advanced graphics (like Kitty or WezTerm, though standard ones will fall back to half-blocks).
3. **Fonts**: Since this is a TUI app, to fully enjoy the anime aesthetic, configure your terminal to use a Japanese Nerd Font (e.g., `Sazanami`, `Cozette`, or `FiraCode`).
4. Clone the repository and build:
   ```bash
   cargo build --release
   ```
5. Run the application:
   ```bash
   cargo run
   ```
   Or use the included Makefile: `make run`

## 🛠️ Configuration

When you first launch the app, a `komical.toml` file will automatically be generated in the root directory. You can tweak it to change the application's behavior:

```toml
concurrent_downloads = 3       # How many pages to precache at once
throttle_ms = 50              # Delay between API requests to prevent rate-limiting
view_mode = "width"           # Set to "width" or "fit"
preload_ahead = 5             # Pages to fetch ahead of the current page
cache_limit_mb = 512          # Cache quota
theme = "sakura"             # Or high-contrast / colorblind; custom themes in themes/*.toml
reduced_motion = false
```

The database (`komical.db`) and downloads directory (`downloads/`) will also be created automatically where the binary is run.

## 🎮 Controls

### Global Navigation
- `[1]`–`[5]` - Latest, Library, History, Discover, Settings.
- `[j]` / `[k]` or `Up/Down Arrows` - Scroll through lists.
- `[q]` - Go back / Exit current screen.
- `[Tab]` - Swap panes where available.

### Discover and Library
- `[/]` - Search Discover or fuzzy-filter Library and History.
- `[Enter]` - Apply a filter or open the selected title.
- `[n]` / `[p]` - Open the next / previous Discover page (50 results per page).
- `[V]` / `[O]` - Toggle Library grid/list or cycle sort.
- `[u]` / `[w]` - Filter Library to unread or downloaded titles.
- `[R]` - Refresh bookmarked-title chapter updates.
- `[c]` - Resume the most recent reading position from Latest.
- `[E]` / `[I]` - Export/import `komical-backup.json`.

### Manga Details / Library
- `[b]` - Add/Remove from Bookmarks.
- `[d]` - Download a chapter for offline reading.
- `[m]` - Mark a chapter as Read.
- `[Enter]` - Open the Chapter Reader.
- `[F]` / `[R]` - Toggle favorite / cycle rating.
- `[T]` / `[C]` / `[N]` - Edit tags / collection / notes.

### Reader Screen
- `[Space]` - Scroll down intelligently. At the very bottom, it automatically loads the next page.
- `[Right Arrow]` - Force next page.
- `[Left Arrow]` - Force previous page.
- `[f]` - Toggle between `width` (normal) and `fit` view modes.
- `[+]` / `[-]` - Zoom in and out.
- `[q]` - Return to chapter list.
- `[t]` - Toggle the page-thumbnail scrubber.
- `[` / `]` - Adjust brightness; `;` / `'` - Adjust contrast; `u` / `U` - Adjust sharpness; `0` - Reset image controls.
- `[B]` - Cycle reader background (theme, black, gray, paper).
- At the chapter end, `[Enter]` opens the next chapter, `[b]` returns to chapters, and `[r]` rereads.

Settings: `[t]` cycles themes, `[a]` toggles reduced motion, `[+/-]` changes the cache quota, and `[D]` exports redacted diagnostics.

---

*Enjoy your reading!*
