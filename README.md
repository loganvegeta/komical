# Komical 📚

Komical is a high-performance, terminal-based manga reader written in Rust. It utilizes the Kitty Graphics Protocol to natively render high-resolution manga pages right in your terminal window, providing a beautiful and seamless reading experience without relying on ASCII approximations.

## Features (In Progress)
- 🚀 **Terminal Native Graphics**: Renders high-quality images directly in the terminal via the Kitty Graphics Protocol.
- ⚡ **Asynchronous Core**: Built on Tokio to ensure the UI remains buttery smooth at 60 FPS while downloading images.
- 🔍 **MangaDex Integration**: Search and read mangas directly from free APIs.
- 🔖 **Library & Bookmarking**: Save your favorite mangas to your local database (SQLite).
- 💾 **Concurrent Downloading**: Download whole chapters in the background.

## Requirements

To run this application, you must use a terminal emulator that supports the **Kitty Graphics Protocol**.
Highly recommended options:
- [Ghostty](https://github.com/ghostty-org/ghostty)
- [Kitty](https://sw.kovidgoyal.net/kitty/)

You will also need [Rust and Cargo](https://rustup.rs/) installed to build the project.

## Installation

1. Clone the repository:
```bash
git clone https://github.com/yourusername/komical.git
cd komical
```

2. Build and run the project:
```bash
cargo run --release
```

## Shortcuts & Keymaps

Komical is designed to be fully keyboard-driven with intuitive Vim-style and modern bindings.

### Global Shortcuts
| Key | Action |
| --- | --- |
| `q`, `Ctrl+c` | Quit application / Return to Previous Menu |
| `s` | Open Settings |
| `?` | Open Help Menu |

### Main Menu & Library
| Key | Action |
| --- | --- |
| `Type any key` | Automatically focuses the Search Bar and types |
| `Backspace` | Deletes a character in the Search Bar |
| `Enter` | Select manga / Read chapter |
| `↑` / `k` | Move up |
| `↓` / `j` | Move down |
| `b` | Bookmark the selected manga |
| `d` | Download selected chapter |
| `r` | Enter Reader Mode (Temporary shortcut) |

### Reader Mode
| Key | Action |
| --- | --- |
| `←` / `h` | Previous Page |
| `→` / `l` | Next Page |
| `f` | Toggle Fit (Width/Height) |
| `q` / `Esc` | Back to Main Menu |

---
*Inspired by manga-tui, but powered by the Kitty Protocol for high-fidelity images.*
