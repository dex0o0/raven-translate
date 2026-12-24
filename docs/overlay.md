# Translation overlay

The `raven-overlay` crate presents translated text in a native GTK4 window.
The compact default window includes a scrollable, read-only translation view
and Copy and Close actions. It closes automatically after eight seconds.

## Runtime requirement

GTK4 development libraries are required to build the application. YAD is no
longer used by the translation overlay.

## Basic usage

```rust
use raven_overlay::show_overlay;

// `result` is a RegionTranslationResult from raven_core::translate_region.
show_overlay(
    &result.translation.translated_text,
    &result.region_geometry,
)?;
```

The default window is 480×160 pixels and can be resized while open. The CLI
exposes `--overlay-width` and `--overlay-height` to change its initial size.
The Copy action writes the complete translated text to the desktop clipboard.

## Wayland positioning and stacking

The geometry argument remains part of the public function signature for
compatibility, but GTK4 does not use it to position the window. On Wayland,
clients cannot place top-level windows at arbitrary screen coordinates or
reliably request always-on-top stacking. The compositor decides where the
window appears and how it is stacked. This is a Wayland platform constraint,
not a missing GTK setting.

## Customization

```rust
use raven_overlay::{OverlayConfig, show_overlay_with_config};

let config = OverlayConfig::new()
    .with_size(560, 180)
    .with_timeout_seconds(12);

show_overlay_with_config(
    &result.translation.translated_text,
    &result.region_geometry,
    &config,
)?;
```

The display call runs the GTK application loop and returns after the window
closes or its timeout expires. Empty translation text is rejected before GTK
is initialized.

## Testing

Configuration defaults, positive-dimension/timeout clamping, and empty-text
validation are unit-tested without opening a desktop window.
