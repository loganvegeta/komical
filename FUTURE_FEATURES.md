# Komical - Future Features Roadmap 🚀

Here is a brainstormed list of potential features to make Komical the ultimate TUI manga reader:

## 🌐 Integrations & Sync
* **AniList / MyAnimeList Sync:** Automatically sync reading progress, ratings, and plan-to-read lists with external tracking services.
* **Discord Rich Presence:** Show off what manga you're currently reading to your friends on Discord ("Reading *Berserk* - Chapter 364 on Komical").
* **Multi-Source Scraping:** Expand the search API to query multiple manga sites (MangaDex, MangaNato, etc.) simultaneously and aggregate the results.

## 🎨 UI & Customization
* **Dynamic Theme Engine:** Move the hardcoded Cyberpunk/Noir colors into `config.toml`, allowing users to create, save, and load their own custom `.json` themes.
* **Terminal Graphics Protocols:** Implement Sixels or the Kitty Graphics Protocol to render ultra-high-resolution, true-color manga pages directly in the terminal, bypassing standard half-block rendering.
* **TUI Audio Visualizer:** Add a real-time frequency spectrum visualizer (bars bouncing to the music) at the bottom of the screen when local music is playing.

## 📖 Reader Enhancements
* **Double Page Spreads:** Intelligently detect wide images and format them correctly for horizontal landscape viewing.
* **Pre-fetching / Caching:** Silently download the *next* chapter in the background while the user is reading the current one for zero-latency page turns.
* **Vim-like Keybindings:** Full support for `h`, `j`, `k`, `l` navigation and command-mode (`:wq`) for power users.

## 💾 Offline & System
* **Advanced Download Manager:** A dedicated background queue for downloading entire volumes for offline reading, complete with TUI progress bars.
* **Local Manga Library:** Support for reading `.cbz`, `.cbr`, and `.zip` manga archives stored locally on the user's hard drive.
