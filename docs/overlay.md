# Translation overlay

The **raven-overlay** crate presents translated text in a native GTK4 window. The default window is compact and resizable, with a scrollable read-only text view, Copy and Close actions, and an automatic timeout.

## Requirements

GTK4 development libraries are required to build **raven-overlay** and the application binary. YAD is not used by the current overlay implementation.

The window runs as a native GTK application on Wayland or X11. The full screen-capture-to-translation workflow still uses the Wayland-specific **slurp** and **grim** capture backend.

## Basic usage

~~~rust
use raven_overlay::show_overlay;

// result is a RegionTranslationResult from raven_core::translate_region.
show_overlay(
    &result.translation.translated_text,
    &result.region_geometry,
)?;
~~~

The default window is 480 × 160 pixels. The text view wraps long lines and scrolls when the translated text is longer than the available space. Copy places the complete translated text on the desktop clipboard. Close dismisses the window immediately.

The CLI exposes **--overlay-width** and **--overlay-height** to change the initial window dimensions. The default timeout is eight seconds.

## Wayland positioning and stacking

The **region_geometry** argument remains part of the public function signature for compatibility, but the GTK4 overlay currently does not use it to position the window.

On Wayland, clients cannot place top-level windows at arbitrary screen coordinates or reliably request always-on-top stacking. The compositor decides where the window appears and how it is stacked. The overlay therefore does not promise to appear directly below the selected region or above every other window.

This is a Wayland platform constraint, not a missing GTK setting. The same GTK4 window can run under X11, but the current implementation does not add a separate X11 positioning backend.

## Customization

~~~rust
use raven_overlay::{OverlayConfig, show_overlay_with_config};

let config = OverlayConfig::new()
    .with_size(560, 180)
    .with_timeout_seconds(12);

show_overlay_with_config(
    &result.translation.translated_text,
    &result.region_geometry,
    &config,
)?;
~~~

**with_size** changes the initial dimensions. **with_timeout_seconds** changes how long the window remains open. Both values are clamped to at least one.

The display function runs the GTK application loop and returns after the window closes or the timeout expires. Empty or whitespace-only text is rejected before GTK is initialized and returned as **OverlayError::EmptyText**.

## CLI behavior

The overlay is enabled according to the saved application settings. Use **--no-overlay** to suppress it for one run, or **--overlay** to enable it for one run. The CLI supports custom initial dimensions with **--overlay-width** and **--overlay-height**.

## Testing

Configuration defaults, positive-dimension and timeout clamping, and empty-text validation are unit-tested without opening a desktop window. A manual visual check still requires a GTK desktop session.
