# SimpleMusicSync

SimpleMusicSync is a cross-platform desktop application designed to be your all-in-one music player and library-to-device synchronizer. Built with a robust Rust backend and a sleek, vanilla JavaScript frontend, it offers blazing-fast performance, deep OS integration, and a premium user experience.

If anyone has a better name than "SimpleMusicSync", feel free to let me know ;)
## Features

- **Advanced Library Management:** Recursively scan folders, read metadata from various audio formats (MP3, FLAC, WAV, AAC, OGG, M4A), and manage your library efficiently using SQLite.
- **Smart Duplicate Detection:** Automatically finds duplicate tracks across different formats using SHA-256 fingerprinting, fuzzy filename matching, and duration proximity.
- **Cross-Platform Audio Engine:** Powered by `rodio` and `symphonia` for gapless playback with full queue management, shuffle, and repeat modes.
- **Native Media Controls:** Integrates directly with your OS (SMTC on Windows, MPRIS on Linux) so you can control playback using your keyboard's media keys.
- **Seamless Device Sync:** Detects USB and MTP devices (like Android phones). Selects the highest quality format for duplicate tracks and transfers them safely to your device.
- **Premium UI:** A custom, framework-free design system featuring dark mode, glassmorphism, virtual scrolling for huge libraries, and fluid micro-animations.

## Technology Stack

- **Backend:** Rust, SQLite (`rusqlite`), Tauri 2.0
- **Audio & Metadata:** `rodio`, `lofty`, `symphonia`
- **OS Integration:** `souvlaki` (media controls), Windows WPD COM API / Linux `gio` (MTP support)
- **Frontend:** Pure HTML, Vanilla JavaScript, CSS Variables (No frameworks)

## How to Build

Since SimpleMusicSync is built using Tauri, you will need both web and system-level dependencies to compile the application.

### Prerequisites

1. **Node.js** (v18 or higher) - For managing frontend dependencies and the Tauri CLI.
2. **Rust** - Install via [rustup.rs](https://rustup.rs/).

*Note: Depending on your OS, you may need additional build tools (like Visual Studio Build Tools for Windows, or `build-essential`, `libwebkit2gtk-4.1-dev`, and `libasound2-dev` for Linux).*

### Build Instructions

1. **Clone the repository and navigate into the directory:**
   ```bash
   cd SimpleMusicSync
   ```

2. **Install frontend dependencies:**
   ```bash
   npm install
   ```

3. **Run in development mode (Live Reload):**
   ```bash
   npm run tauri dev
   ```

4. **Build the production installers:**
   ```bash
   npm run tauri build
   ```
   *The final installers (e.g., `.exe` for Windows, `.deb`/`.AppImage` for Linux) will be located in the `src-tauri/target/release/bundle/` directory.*

## License

This project is licensed under the MIT License.
