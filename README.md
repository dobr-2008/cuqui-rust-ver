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
├── src/input.rs            # winit -> Servo input conversions
├── src/bangs.rs            # !bang search catalogue and smart input handling
├── src/spaces.rs           # Spaces (Personal/Studio/Roam) and tab sessions
├── src/start_page.rs       # renders the start page as a data: URL
├── rust-toolchain.toml      # pinned Rust toolchain (matches Servo 0.9.0)
└── servo-v0.9.0/           # prebuilt Servo browser (servoshell), NOT tracked by git
```

`servo-v0.9.0/` is the official Windows release of Servo (servoshell.exe plus its DLLs and
resources). It is useful to try the engine without compiling anything, but it is ignored by git
because of its size.

## Features ported from cuqui (rewritten in Rust)

| Feature | Status |
| --- | --- |
| **Themes / Theme Studio** | Full model in `cuqui-core` (presets, draft editing, apply/reset, JSON export/import). Live start-page theming with `--theme <id>` or `F6`; the choice is persisted. |
| **Widgets** | `HomeLayout` grid with Clock, Quick links, Notes and Typing test widgets, rendered into the start page by Rust. |
| **Onboarding** | First-run welcome card driven by a Rust state machine; finishes on the first navigation and is remembered in the prefs file. |
| **Tab bar / Spaces** | Space/tab session model wired to keyboard shortcuts (`Ctrl+T/W/Tab/1-3`). A visual tab bar needs a chrome layer. |
| **Quick-search palette** | Ranking engine for actions, tabs, history and websites in `cuqui-core`; palette UI pending. |
| **Keyboard sounds** | Sound pack catalogue + settings + `SoundPlayer` trait; audio backend pending. |
| **Browser effects** | Per-effect settings model; playback pending with the audio backend. |
| **Split view** | Layout model (orientation, ratio, active pane). Rendering two live pages side by side is not supported by the current WebView API - it needs two windows or upstream support. |

The native chrome (tab bar, palette window, settings UI) is the next milestone; it will be an
egui layer on top of the Servo rendering context, mirroring how servoshell builds its own UI.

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
| `Ctrl+K` (start page) | Focus the search box |

## Notes

- cuqui currently renders a single WebView; tabs are remembered sessions that load when
  activated, ready for a future tab bar or split view.
- Servo's own repo has a strict "No AI" contribution policy; this project is independent and
  does not submit AI-generated code upstream.
