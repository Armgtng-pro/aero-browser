# Aero Browser (Rust + WebView2)

Browser Windows super ringan yang ditulis dengan **Rust** (`tao` + `wry`), memakai **WebView2** bawaan Windows 10/11, dan menjadikan **Google** sebagai mesin pencari default.

## Fitur Utama
- **Multi-tab & Smart Omnibox** — ketik URL langsung buka, ketik kata kunci otomatis mencari di Google (atau engine pilihanmu).
- **Homepage Metaphor bawaan** — ter-embed langsung ke `.exe` (load instan offline).
- **Custom Theme (Upload HTML)** — upload / drag-and-drop file `.html` sendiri di `aero://settings` untuk langsung mengganti homepage.
- **Keyboard Shortcut ala Chrome** — `Ctrl+T`, `Ctrl+W`, `Ctrl+L`, `Ctrl+R`/`F5`, `Alt+←`/`Alt+→`, `Alt+Home`, `Ctrl+D`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+,` — semuanya bisa direkam ulang sesuai selera.
- **Extension Manager** — mendukung pemuatan ekstensi unpacked **Chrome / Opera** (Chromium MV2/MV3) dan **Firefox** (WebExtension compat `content_scripts`).
- **Pengaturan Lengkap** — Search Engine, Startup Mode, Zoom Default (`50%–200%`), Adblock & Tracker ringan, Auto-Sleep Tab (hemat RAM), Do Not Track, Hardware Acceleration, Bookmark Bar.
- **Remote Config / OTA (`ota-template/`)** — arahkan ke `manifest.json` di GitHub Raw / GitHub Pages milikmu supaya tema & konfigurasi bisa diperbarui tanpa install ulang `.exe`.
- **Ikon resmi transparan** (`assets/icon.ico` & `assets/icon.png`) otomatis ditanamkan ke `aero-browser.exe` lewat `build.rs` + `assets/aero.rc`.

## Test Core Logic (Lintas Platform)
```bash
cargo test --lib --no-default-features
```

## Build `.exe` di Windows
Pastikan Rust & MSVC Build Tools terinstall, lalu jalankan:
```bash
cargo build --release
```
Hasilnya ada di `target/release/aero-browser.exe` (tanpa window CMD hitam).

Atau push repo ini ke **GitHub** — workflow `.github/workflows/build-windows.yml` akan otomatis membangun dan mengunggah `aero-browser.exe` sebagai artifact!
