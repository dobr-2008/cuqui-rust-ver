# cuqui-rust-ver

**cuqui but rust** - a small browser shell built on the [Servo](https://servo.org) web engine.

This is a Rust rewrite of cuqui that embeds Servo through its Rust embedding API
([`servo`](https://crates.io/crates/servo) 0.9.0) and opens a native window with
[`winit`](https://crates.io/crates/winit). The entry point is adapted from Servo's official
[`winit_minimal`](https://github.com/servo/servo/blob/main/components/servo/examples/winit_minimal.rs)
example.

## Layout

```
.
├── Cargo.toml         # cuqui binary crate, depends on servo 0.9.0
├── src/main.rs        # window + WebView + event loop wiring
├── rust-toolchain.toml # pinned Rust toolchain (matches Servo 0.9.0)
└── servo-v0.9.0/      # prebuilt Servo browser (servoshell), NOT tracked by git
```

`servo-v0.9.0/` is the official Windows release of Servo (servoshell.exe plus its DLLs and
resources). It is useful to try the engine without compiling anything, but it is ignored by git
because of its size.

## Requirements

- Rust (installed via [rustup](https://rustup.rs)); the pinned version is in
  `rust-toolchain.toml`.
- On Windows: Visual Studio 2022 C++ build tools, the Windows 10/11 SDK, and C++ ATL.
- Several GB of free disk space and patience: the first build of Servo takes a long time.

## Build and run

```sh
cargo run --release -- https://example.com
```

Without a URL argument it opens `https://servo.org`.

The build compiles the Servo engine from crates.io sources. Expect the first
`cargo build` to take a very long time.

## What works

- Rendering and painting of web content in a native window
- Mouse: movement, clicks, scrolling (with Shift for horizontal scroll)
- Keyboard input forwarded to the page (typing, forms, shortcuts)
- IME commit events
- Window focus, resize, HiDPI scale changes, page-driven cursor changes
- Page title reflected in the window title

### Browser shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt+Left` / mouse back button | Back |
| `Alt+Right` / mouse forward button | Forward |
| `F5` / `Ctrl+R` | Reload |
| `Alt+Home` | Go to the start page |

## Notes

- Servo's own repo has a strict "No AI" contribution policy; this project is independent and
  does not submit AI-generated code upstream.
