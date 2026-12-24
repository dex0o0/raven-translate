# Translation overlay

The `raven-overlay` crate presents translated text in a small, always-on-top
window using YAD (Yet Another Dialog). It positions the window below the
selected screen region using the geometry retained by `raven-capture` and
returned from `raven-core`.

## Runtime requirement

Install the `yad` executable and ensure it is available in `PATH`. The Rust
crate intentionally delegates window creation to YAD instead of introducing a
large GUI toolkit dependency.

## Basic usage

```rust
use raven_overlay::show_overlay;

// `result` is a RegionTranslationResult from raven_core::translate_region.
show_overlay(
    &result.translation.translated_text,
    &result.region_geometry,
)?;
```

The default overlay is 960×640 pixels, appears 12 pixels below the selected
region where the window system permits client positioning, stays above other
windows, and closes after eight seconds. The CLI exposes `--overlay-width` and
`--overlay-height` to adjust these dimensions per run.

The implementation uses YAD's separate `--width`, `--height`, `--posx`, and
`--posy` options. The older `--geometry` option is obsolete in GTK3 builds.
Closing the overlay with Escape or the window controls (YAD exit status 252),
or letting its timeout expire (status 70), is treated as normal completion.

## Customization

```rust
use raven_overlay::{OverlayConfig, show_overlay_with_config};

let config = OverlayConfig::new("yad")
    .with_size(560, 180)
    .with_timeout_seconds(12)
    .with_vertical_offset(16);

show_overlay_with_config(
    &result.translation.translated_text,
    &result.region_geometry,
    &config,
)?;
```

The display call waits until YAD exits or the timeout expires. Invalid geometry, empty text, process-start failures, and unexpected YAD
exit statuses are returned as `OverlayError` values.

## Testing

Geometry parsing and configuration behavior are unit-tested without starting a
Wayland session or requiring YAD to be installed.
