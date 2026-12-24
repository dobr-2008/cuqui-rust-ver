# cuqui-rust-ver

**cuqui but rust** - a small browser shell built on the [Servo](https://servo.org) web engine.

This is a Rust rewrite of [cuqui](https://github.com/TheDerpyMit/cuqui) that embeds Servo
through its Rust embedding API ([`servo`](https://crates.io/crates/servo) 0.9.0) and opens a
native window with [`winit`](https://crates.io/crates/winit). The window/event-loop entry point
is adapted from Servo's official
[`winit_minimal`](https://github.com/servo/servo/blob/main/components/servo/examples/winit_minimal.rs)
example.

## Layout

```
.
├── Cargo.toml              # cuqui binary crate (workspace root)
├── assets/start.html       # bundled start page
├── crates/cuqui-core/      # dependency-free feature models, fast to test
│   └── src/
│       ├── theme.rs        # themes + Theme Studio (edit, apply, export/import)
│       ├── palette.rs      # quick-search ranking for the command palette
│       ├── sounds.rs       # keyboard sound packs and settings
│       ├── effects.rs      # browser sound-effect settings
│       ├── widgets.rs      # start-page widget layout + HTML rendering
│       ├── onboarding.rs   # first-run onboarding state machine
│       ├── split_view.rs   # split-view layout model
│       ├── prefs.rs        # key=value preferences store
│       └── json.rs         # minimal JSON for theme import/export
├── src/main.rs             # window + WebView + event loop wiring
├── src/chrome.rs           # egui chrome: tab strip, toolbar, palette, settings
├── src/input.rs            # winit -> Servo input conversions
├── src/bangs.rs            # !bang search catalogue and smart input handling
├── src/spaces.rs           # Spaces (Personal/Studio/Roam) and tab sessions
├── src/start_page.rs       # renders the start page as a data: URL
├── rust-toolchain.toml      # pinned Rust toolchain (matches Servo 0.9.0)
├── patches/
│   └── servo-script-bindings/  # vendored copy with one patch (see below)
└── servo-v0.9.0/           # prebuilt Servo browser (servoshell), NOT tracked by git
```

Servo patch: `servo-script-bindings`' `cross_origin_property_fallback` now returns
`undefined` for properties that don't exist on a cross-origin window (matching
Chrome/Firefox) instead of always throwing `SecurityError` — the latter breaks sites
such as Google Search that probe `frame.google` / `frame.WIZ_global_data` on
cross-origin iframes. Wired in via `[patch.crates-io]` in the root `Cargo.toml`.

`servo-v0.9.0/` is the official Windows release of Servo (servoshell.exe plus its DLLs and
resources). It is useful to try the engine without compiling anything, but it is ignored by git
because of its size.

## Features ported from cuqui (rewritten in Rust)

| Feature | Status |
| --- | --- |
| **Themes / Theme Studio** | Model in `cuqui-core` (presets, draft editing, apply/reset, JSON export/import) plus a full Studio UI in Settings → Appearance. `--theme <id>` or `F6` cycles themes; the choice is persisted. |
| **Widgets** | `HomeLayout` grid with Clock, Quick links, Notes and Typing test widgets rendered into the start page by Rust; toggled in Settings → Widgets. |
| **Onboarding** | First-run welcome card driven by a Rust state machine; finishes on the first navigation and is remembered in the prefs file. |
| **Tab bar / Spaces** | Visible egui tab strip with Spaces (Personal / Studio / Roam), per-tab close buttons and `Ctrl+T/W/Tab/1-3` shortcuts. |
| **Quick-search palette** | Ranking engine in `cuqui-core` plus a working palette window (`Ctrl+K`) over actions, tabs and history. |
| **Keyboard sounds** | Sound pack catalogue + settings + `SoundPlayer` trait, configured in Settings → Sounds; audio backend pending. |
| **Browser effects** | Per-effect settings in Settings → Effects; playback pending with the audio backend. |
| **Split view** | Layout model (orientation, ratio, active pane) persisted by Settings → Split view. Rendering two live pages side by side still needs a second WebView surface. |

The page is rendered by Servo into an offscreen rendering context and composited under the
egui chrome by a paint callback - the same architecture servoshell uses for its own UI.

## Requirements

- Rust (installed via [rustup](https://rustup.rs)); the pinned version is in
  `rust-toolchain.toml`.
- On Windows: Visual Studio 2022 C++ build tools, the Windows 10/11 SDK, and C++ ATL.
- Several GB of free disk space and patience: the first build of Servo takes a long time.

## Build and run

```sh
cargo run --release -- https://example.com
cargo run --release -- rust web engine      # searches the web
cargo run --release -- "!yt lofi beats"     # searches YouTube
cargo run --release -- --theme midnight     # start page with the Midnight theme
```

With no argument, cuqui opens its bundled start page. The start page also accepts URLs,
plain searches and bangs, and `Tab` completes a bang (`!y` -> `!yt `).

The build compiles the Servo engine from crates.io sources. Expect the first
`cargo build` to take a very long time.

The `cuqui-core` models can be tested on their own in seconds:

```sh
cargo test -p cuqui-core
```

## What works

- Rendering and painting of web content in a native window
- Mouse: movement, clicks, scrolling (with Shift for horizontal scroll)
- Keyboard input forwarded to the page (typing, forms, shortcuts)
- IME commit events
- Window focus, resize, HiDPI scale changes, page-driven cursor changes
- Page title reflected in the window title
- Smart input: URLs, bare domains, plain searches and `!bangs`
- Bundled start page: clock, search with bang hints, quick links, notes, typing test
- Themes via `--theme <id>` / `F6`, persisted in `%APPDATA%\cuqui\prefs.txt`
- Spaces (Personal / Studio / Roam) with per-Space tab sessions
- egui browser chrome: tab strip, address bar with navigation buttons, quick-search
  palette (`Ctrl+K`) and a settings window (themes, widgets, sounds, effects, split view)

### Themes

Built-in presets: `cuqui`, `midnight`, `sakura`, `forest`, `ocean`, `mono`.

### Browser shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt+Left` / mouse back button | Back |
| `Alt+Right` / mouse forward button | Forward |
| `F5` / `Ctrl+R` | Reload |
| `F6` | Cycle themes |
| `Alt+Home` | Go to the start page |
| `Ctrl+T` | New tab (start page) |
| `Ctrl+W` | Close tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Ctrl+1` / `Ctrl+2` / `Ctrl+3` | Switch Space |
| `Ctrl+K` | Toggle the quick-search palette |
| `Ctrl+L` | Focus the address bar |
| `Ctrl+K` (start page, when unfocused) | Focus the page search box |

## Notes

- cuqui renders a single WebView; tabs are remembered sessions that load when activated.
  Split view is modeled but not rendered yet.
- Debug aids: `CUQUI_SCREENSHOT=<path>` writes the composed frame to a PNG and exits,
  `CUQUI_DEBUG_UI=settings|palette` opens that window on startup.
- Servo's own repo has a strict "No AI" contribution policy; this project is independent and
  does not submit AI-generated code upstream.
