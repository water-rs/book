# WaterUI Tutorial Book

[![License: CC BY 4.0](https://img.shields.io/badge/License-CC%20BY%204.0-lightgrey.svg)](http://creativecommons.org/licenses/by/4.0/)

Tutorial and reference book for building cross-platform applications with [WaterUI](https://github.com/water-rs/waterui) in Rust.

Read it online at [book.waterui.dev](https://book.waterui.dev).

## What the book covers

- **Getting started**: installing the `water` CLI, creating a project, understanding `Water.toml`, and choosing backends.
- **Core concepts**: views, fine-grained reactive state (`Binding`, `Computed`, signals), `Environment`, and `ViewExt` modifiers.
- **UI building blocks**: typography, layout, controls, forms, lists, conditional rendering, navigation, windows, menus, overlays, theming, and icons.
- **Rich content and graphics**: assets, media, maps, WebView, barcodes, charts, canvas drawing, `GpuView`, shaders, filters, particles, and gradients.
- **Advanced patterns and tooling**: animations, gestures, focus, drag and drop, suspense, error handling, accessibility, internationalization, plugins, TypeScript views, widgets, previews, UI testing, benchmarks, the inspector, and MCP automation.
- **Internals**: rendering, the layout engine, backend architecture, and library authoring.

## Prerequisites

You should be comfortable with basic Rust (ownership, borrowing, traits, and generics) and the command line. If you are new to Rust, start with [The Rust Programming Language](https://doc.rust-lang.org/book/).

## Building and testing locally

This book is built with [mdBook](https://rust-lang.github.io/mdBook/) and pins the upstream WaterUI repository as a git submodule under `waterui/`. Clone recursively so the pinned source is available for the version preprocessor and code checks.

```bash
# Clone with submodules
git clone --recurse-submodules https://github.com/water-rs/book.git
cd book

# Or initialize the submodule in an existing clone
git submodule update --init --recursive

# Install mdBook
cargo install mdbook

# Build the HTML book into book/
mdbook build

# Serve locally with live reload
mdbook serve --open
```

To verify the example crates, chapter code fences, and visual links against the pinned `waterui/` commit:

```bash
cargo test --workspace
scripts/check-book-code
```

## Contributing

Bug reports, API corrections, and chapter improvements are welcome.

1. Fork the repository and create a branch.
2. Make your edits under `src/` (never edit files inside the `waterui/` submodule).
3. Run `scripts/check-book-code` to verify every compiled code block, link, and rule check passes.
4. Update `src/SUMMARY.md` if you add or retitle a chapter.
5. Open a pull request.

See [AGENTS.md](AGENTS.md) for authoring conventions and the submodule-sync workflow.

## License

This work is licensed under a [Creative Commons Attribution 4.0 International License](http://creativecommons.org/licenses/by/4.0/).

Copyright (c) 2025 Lexo Liu

You are free to share and adapt this material for any purpose, including commercial use, with attribution.

## Links

- [Online Book](https://book.waterui.dev)
- [WaterUI Repository](https://github.com/water-rs/waterui)
- [WaterUI Website](https://waterui.dev)
- [Book Issues](https://github.com/water-rs/book/issues)
- [Discussions](https://github.com/water-rs/waterui/discussions)
