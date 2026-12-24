use std::time::Duration;

use gtk::prelude::*;

/// Configuration for the native GTK4 translation window.
#[derive(Debug, Clone)]
pub struct OverlayConfig {
    timeout_seconds: u32,
    width: u32,
    height: u32,
}

impl OverlayConfig {
    /// Creates a GTK4 overlay configuration with compact defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets how long the overlay remains visible.
    pub fn with_timeout_seconds(mut self, seconds: u32) -> Self {
        self.timeout_seconds = seconds.max(1);
        self
    }

    /// Sets the initial overlay dimensions.
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width.max(1);
        self.height = height.max(1);
        self
    }
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            timeout_seconds: 8,
            width: 480,
            height: 160,
        }
    }
}

/// Errors returned while displaying translated text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayError {
    EmptyText,
}

impl std::fmt::Display for OverlayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyText => f.write_str("overlay text cannot be empty"),
        }
    }
}

impl std::error::Error for OverlayError {}

/// Displays translated text in a native GTK4 window.
///
/// The geometry argument is retained for API compatibility. GTK4 on Wayland
/// does not permit clients to position top-level windows at arbitrary screen
/// coordinates, so the compositor chooses the window position.
pub fn show_overlay(text: &str, region_geometry: &str) -> Result<(), OverlayError> {
    show_overlay_with_config(text, region_geometry, &OverlayConfig::default())
}

/// Displays translated text with an explicit GTK4 overlay configuration.
///
/// The window is compact by default, resizable, scrollable, and provides Copy
/// and Close actions. It closes automatically after the configured timeout.
pub fn show_overlay_with_config(
    text: &str,
    _region_geometry: &str,
    config: &OverlayConfig,
) -> Result<(), OverlayError> {
    if text.trim().is_empty() {
        return Err(OverlayError::EmptyText);
    }

    let application = gtk::Application::new(
        Some("io.github.dex0o0.raventranslate.overlay"),
        gtk::gio::ApplicationFlags::NON_UNIQUE,
    );
    let translated_text = text.to_owned();
    let config = config.clone();

    application.connect_activate(move |application| {
        load_css();

        let window = gtk::ApplicationWindow::builder()
            .application(application)
            .title("Raven Translate")
            .default_width(config.width as i32)
            .default_height(config.height as i32)
            .resizable(true)
            .decorated(false)
            .build();
        window.add_css_class("raven-overlay");

        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_margin_top(12);
        root.set_margin_bottom(10);
        root.set_margin_start(14);
        root.set_margin_end(14);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some("RAVEN TRANSLATE"));
        title.set_halign(gtk::Align::Start);
        title.set_hexpand(true);
        title.add_css_class("overlay-title");
        header.append(&title);

        let text_view = gtk::TextView::new();
        text_view.set_editable(false);
        text_view.set_cursor_visible(false);
        text_view.set_wrap_mode(gtk::WrapMode::WordChar);
        text_view.set_left_margin(4);
        text_view.set_right_margin(4);
        text_view.set_top_margin(4);
        text_view.set_bottom_margin(4);
        text_view.buffer().set_text(&translated_text);

        let scroller = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .child(&text_view)
            .build();

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_halign(gtk::Align::End);

        let copy = gtk::Button::with_label("Copy");
        let close = gtk::Button::with_label("Close");
        close.add_css_class("suggested-action");

        let text_for_copy = translated_text.clone();
        copy.connect_clicked(move |_| {
            if let Some(display) = gtk::gdk::Display::default() {
                display.clipboard().set_text(&text_for_copy);
            }
        });

        let window_for_close = window.clone();
        close.connect_clicked(move |_| window_for_close.close());

        actions.append(&copy);
        actions.append(&close);

        root.append(&header);
        root.append(&scroller);
        root.append(&actions);
        window.set_child(Some(&root));
        window.present();

        let window_for_timeout = window.clone();
        gtk::glib::timeout_add_local_once(
            Duration::from_secs(config.timeout_seconds.max(1) as u64),
            move || window_for_timeout.close(),
        );
    });

    application.run();
    Ok(())
}

fn load_css() {
    const CSS: &str = r#"
        window.raven-overlay {
            background: #0b1220;
            color: #e5edf8;
            border: 1px solid #344d69;
            border-radius: 12px;
        }
        .raven-overlay label { color: #d5e2f2; }
        .raven-overlay .overlay-title {
            color: #67e8f9;
            font-weight: 700;
            letter-spacing: 1px;
        }
        .raven-overlay textview,
        .raven-overlay textview text {
            background: #101a2a;
            color: #eaf5ff;
        }
        .raven-overlay button {
            background: #1b2b41;
            color: #e5edf8;
            border: 1px solid #344d69;
            border-radius: 7px;
            padding: 5px 14px;
        }
        .raven-overlay button:hover { background: #25415b; }
        .raven-overlay button.suggested-action {
            background: #155e75;
            border-color: #0e7490;
        }
    "#;

    let provider = gtk::CssProvider::new();
    provider.load_from_data(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_use_a_compact_window_and_short_timeout() {
        let config = OverlayConfig::default();

        assert_eq!(config.width, 480);
        assert_eq!(config.height, 160);
        assert_eq!(config.timeout_seconds, 8);
    }

    #[test]
    fn custom_dimensions_and_timeout_are_clamped_to_positive_values() {
        let config = OverlayConfig::new()
            .with_size(0, 0)
            .with_timeout_seconds(0);

        assert_eq!(config.width, 1);
        assert_eq!(config.height, 1);
        assert_eq!(config.timeout_seconds, 1);
    }

    #[test]
    fn rejects_empty_overlay_text_before_initializing_gtk() {
        let error = show_overlay_with_config("  ", "", &OverlayConfig::default()).unwrap_err();

        assert_eq!(error, OverlayError::EmptyText);
    }
}
