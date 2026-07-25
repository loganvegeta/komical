# Komical 📚

Komical is a high-performance, terminal-based manga reader written in Rust. It utilizes the Kitty Graphics Protocol to natively render high-resolution manga pages right in your terminal window, providing a beautiful and seamless reading experience without relying on ASCII approximations.

## Features
- 🚀 **Terminal Native Graphics**: Renders high-quality images directly in the terminal via the Kitty Graphics Protocol.
- ⚡ **Asynchronous Core**: Built on Tokio to ensure the UI remains buttery smooth while downloading images concurrently.
- 🔍 **MangaPill Integration**: Search and read mangas directly from free APIs.
- 🔖 **Library & Bookmarking**: Save your favorite mangas to your local SQLite database.
- 💾 **Offline Reading**: Download whole chapters in the background and read them offline.
- 🎨 **True Dark Mode**: Sleek, immersive true-black UI aesthetic.
- ⚙️ **Configurable**: Automatically generated `komical.toml` lets you tweak paths, throttling, and reading modes.

## Requirements

To run this application, you must use a terminal emulator that supports the **Kitty Graphics Protocol**.
Highly recommended options:
- [Ghostty](https://github.com/ghostty-org/ghostty)
- [Kitty](https://sw.kovidgoyal.net/kitty/)

You will also need [Rust and Cargo](https://rustup.rs/) installed to build the project.

## Installation & Running

1. Clone the repository:
```bash
git clone https://github.com/yourusername/komical.git
cd komical
```

2. Build and run the project:
```bash
cargo run --release
```

## Configuration

On first run, Komical will generate a `komical.toml` file in the directory it was launched from.
```toml
base_path = "."
fit_to_width = true
throttle_ms = 10
preload_ahead = 5
```
- `base_path`: Directory where `downloads/` folder and `komical.db` will be stored.
- `fit_to_width`: Slices ultra-tall webtoon pages into readable chunks.
- `throttle_ms`: API delay to prevent rate-limiting. Lower = faster loading.

## Shortcuts & Keymaps

Komical is designed to be fully keyboard-driven.

### Global Tabs
| Key | Action |
| --- | --- |
| `1`, `2`, `3` | Switch between Library, Search, and Settings tabs |
| `/` | Focus the search bar (Press Esc to cancel) |
| `q` / `Esc` | Go Back or Quit |

### Navigation & Actions
| Key | Action |
| --- | --- |
| `j` / `k` (or Up/Down) | Scroll lists (Manga, Chapters, Search Results) |
| `Left` / `Right` | Switch between Bookmarks and Downloads lists in the Library Tab |
| `Enter` | Select Item or Start Reading |
| `b` | Bookmark or un-bookmark a Manga (in Manga Details) |
| `d` | Download selected chapter (in Manga Details) |
| `v` | Start/Stop Visual Selection (for bulk actions) |
| `m` | Mark chapter(s) as Read/Unread |
| `M` (Shift+M) | Mark chapter and ALL PREVIOUS as Read |
| `X` (Shift+X) | Delete a Download (in Downloads list) |

### Reader Mode
| Key | Action |
| --- | --- |
| `Space` / `→` | Next Page |
| `←` | Previous Page |
| `f` | Toggle Fit (Width/Height) |
| `q` / `Esc` | Back to Manga Details |

---
*Inspired by manga-tui, but powered by the Kitty Protocol for high-fidelity images.*
