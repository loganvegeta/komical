# Komical: Future UI & UX Enhancements

While Komical now features a premium "Midnight Sakura" aesthetic and a high-resolution reader progress HUD, there are several advanced features that could elevate it to a professional-grade manga reading application.

Here is a curated list of future changes that can be made:

## 1. Grid View for Library & Search
- **Current State**: Manga are displayed in a standard vertical text list.
- **Enhancement**: Implement a `Grid` or `Wrap` layout to display thumbnail images (covers) of the manga in the Library and Search tabs, similar to Netflix or Crunchyroll.
- **Why**: Visual browsing is significantly faster and more appealing for media like manga than text-based lists.

## 2. Fuzzy Searching & Smart Filtering
- **Current State**: Search requires exact matches (though handled by the backend) and filtering is limited to basic categories.
- **Enhancement**: Add a local fuzzy finder (like `fzf`) for the Library and downloaded files. Include multi-tag filtering (e.g., "Action + Romance - Harem") to easily sort through large bookmarks.
- **Why**: Makes finding specific titles in a massive library instant and frictionless.

## 3. Smooth UI Animations & Transitions
- **Current State**: Switching tabs or opening popups happens instantly with hard cuts.
- **Enhancement**: Introduce basic easing functions for UI elements. For example, slide-in menus, fading popups, or a soft pulsing glow on the currently selected item.
- **Why**: Micro-animations drastically improve the perceived quality and "premium feel" of an application.

## 4. Advanced Reader HUD Toggle
- **Current State**: The reader HUD (progress bar and chapter info) is visible unless Zen Mode is explicitly triggered, taking up screen space.
- **Enhancement**: Implement an "Auto-Hide HUD" that fades out after 3 seconds of inactivity (no key presses) and reappears instantly when a key is pressed.
- **Why**: Maximizes screen real estate for reading while keeping information accessible.

## 5. Customizable Themes Engine
- **Current State**: The theme is hardcoded to "Midnight Sakura".
- **Enhancement**: Move color definitions (BG_COLOR, TITLE_COLOR, etc.) into the `KomicalConfig` struct. Allow users to load `.toml` theme files (e.g., `synthwave.toml`, `tokyo_night.toml`, `dracula.toml`).
- **Why**: Personalization is highly valued in TUI (Terminal User Interface) applications.

## 6. Dynamic Visualizer for Background Audio
- **Current State**: The audio visualizer in the footer uses a simple math-based sine wave.
- **Enhancement**: Connect the visualizer to the actual FFT (Fast Fourier Transform) audio data of the playing track using a library like `cpal` or `rodio`'s advanced features.
- **Why**: Creates a genuinely reactive aesthetic that matches the music perfectly.

## 7. Command Palette
- **Current State**: Shortcuts are scattered across keys, and users must refer to the settings pane to remember them.
- **Enhancement**: Pressing `Ctrl+P` opens a fuzzy-searchable Command Palette (e.g., `> Mark chapter read`, `> Toggle Zen Mode`, `> Change Theme`) which executes the action.
- **Why**: The modern standard for developer-centric applications, removing the need to memorize complex keybindings.
