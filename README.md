# foren-core

The UI-independent engine core of **Foren**, a from-scratch web browser written in Rust. It has its own URL parser, HTTP/1.1 + TLS client, HTML parser, CSS engine, layout engine and HTML form validation — no `reqwest`, no `html5ever`, no `cssparser`, no `selectors`.

Foren's browser crate ([AxolotOfficialYT/foren](https://github.com/AxolotOfficialYT/foren)) uses this library as `crates/foren-core`; this repository publishes the engine on its own.

## Modules

| Module | What it does |
| --- | --- |
| `url` | URL parsing, joining, normalization, percent-encoding and query helpers |
| `net` | HTTP/1.1 client over `rustls`: chunked/Content-Length bodies, redirects, gzip/deflate/br decompression, charset decoding, cookie jar with SameSite policies, bounded HTTP cache with `ETag`/`Last-Modified` revalidation, cancellation |
| `html` | HTML tokenizer/parser, DOM tree, serialization (entities, raw-text elements, tables/foster parenting) |
| `css` | Stylesheet parser, selectors (`:is`, `:not`, `:where`, `:has`, `:nth-*`, attributes), cascade/specificity, custom properties, `calc()`/`clamp()`/`min`/`max`, `color-mix()`, gradients, `@media`, `@supports`, `@keyframes` animations, 2D transforms, z-index/stacking, opacity, shadows |
| `layout` | Block/inline flow, flexbox, CSS grid, floats/clear, tables, absolute/fixed positioning, margin collapsing, min/max sizing, SVG basics, canvas 2D recording, generated display list, form controls and hit regions; text measurement is injected through `TextMeasurer` |
| `validation` | HTML constraint validation (`required`, `pattern` via a linear-time regex subset, lengths, numeric ranges, `step`, email/url types) shared by CSS `:valid`/`:invalid` matching and the JS runtime |
| `interaction` | Transient page state (hover/focus/active/target) shared between the style engine and the live DOM |

The engine is deliberately UI-independent: fonts, painting and the JavaScript runtime live in the browser crate. Recursive CSS and layout parsing is depth-bounded so hostile stylesheets or documents cannot overflow the stack.

## Building and testing

Requires a stable Rust toolchain.

```bash
cargo build
cargo test          # unit + integration tests (no display or network needed)
```

Two small examples are included:

```bash
cargo run --example ser -- page.html    # parse and re-serialize an HTML file
cargo run --example dump -- https://example.com/   # fetch a page and print layout stats
```

## Versioning

The crate version tracks the Foren browser release it belongs to (currently `0.45.0`). Foren is pre-1.0; `1.0` is reserved for the release where 99.9% of the web works correctly.

## License

This project is source-available under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0/). You may use, modify and share it for any noncommercial purpose; commercial use requires separate permission from the copyright holder. This is not an OSI-approved open-source license.

Copyright (c) 2026 Frisk.
