# ✧ Komical ✧

Komical is a highly customized, ultra-fast, native terminal manga reader built in Rust. It utilizes a zero-latency multi-threaded engine to pull chapters from the Mangapill API, featuring a stunning "Anime Night Sky" terminal user interface, dynamic atmospheric audio, and flawless image scaling.

## 🌸 Features

- **Blazing Fast Networking**: Uses asynchronous `tokio` multi-threading with batch pre-caching so pages load instantly as you read.
- **Native TUI Rendering**: Renders manga directly inside your terminal using `ratatui` and native cell-based protocols.
- **Anime Night Aesthetic**: Beautiful deep indigo and soft sakura pink styling, complete with a sparse, drifting petal animation that makes the terminal feel alive.
- **Atmospheric Audio**: Uses `rodio` to dynamically synthesize pentatonic wind chimes, hopeful arpeggios, and soft UI blips depending on your actions.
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
```

The database (`komical.db`) and downloads directory (`downloads/`) will also be created automatically where the binary is run.

## 🎮 Controls

### Global Navigation
- `[1]`, `[2]`, `[3]` - Switch between Library, Search, and Settings tabs.
- `[j]` / `[k]` or `Up/Down Arrows` - Scroll through lists.
- `[q]` - Go back / Exit current screen.

### Search Tab
- `[i]` - Enter text input mode.
- `[Enter]` - Search.
- `[Esc]` - Exit input mode.
- `[v]` - Select a manga and view details.

### Manga Details / Library
- `[b]` - Add/Remove from Bookmarks.
- `[d]` - Download a chapter for offline reading.
- `[m]` - Mark a chapter as Read.
- `[Enter]` - Open the Chapter Reader.

### Reader Screen
- `[Space]` - Scroll down intelligently. At the very bottom, it automatically loads the next page.
- `[Right Arrow]` - Force next page.
- `[Left Arrow]` - Force previous page.
- `[f]` - Toggle between `width` (normal) and `fit` view modes.
- `[+]` / `[-]` - Zoom in and out.
- `[q]` - Return to chapter list.

---

*Enjoy your reading!*
