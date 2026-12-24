use std::path::PathBuf;

use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Button, CheckButton, DropDown, Entry, FileChooserAction,
    FileChooserNative, Grid, Label, Notebook, Orientation, SpinButton,
};
use raven_settings::AppSettings;

const APP_ID: &str = "io.github.dex0o0.raventranslate.settings";

const LANGUAGES: &[(&str, &str)] = &[
    ("English", "en"),
    ("Persian", "fa"),
    ("Arabic", "ar"),
    ("Bengali", "bn"),
    ("Bulgarian", "bg"),
    ("Chinese", "zh"),
    ("Croatian", "hr"),
    ("Czech", "cs"),
    ("Danish", "da"),
    ("Dutch", "nl"),
    ("Finnish", "fi"),
    ("French", "fr"),
    ("German", "de"),
    ("Greek", "el"),
    ("Hebrew", "he"),
    ("Hindi", "hi"),
    ("Hungarian", "hu"),
    ("Indonesian", "id"),
    ("Italian", "it"),
    ("Japanese", "ja"),
    ("Korean", "ko"),
    ("Malay", "ms"),
    ("Norwegian", "no"),
    ("Polish", "pl"),
    ("Portuguese", "pt"),
    ("Romanian", "ro"),
    ("Russian", "ru"),
    ("Serbian", "sr"),
    ("Spanish", "es"),
    ("Swahili", "sw"),
    ("Swedish", "sv"),
    ("Tamil", "ta"),
    ("Thai", "th"),
    ("Turkish", "tr"),
    ("Ukrainian", "uk"),
    ("Urdu", "ur"),
    ("Vietnamese", "vi"),
];

const CSS: &str = r#"
window { background: #0b1220; color: #e5edf8; }
label { color: #d5e2f2; }
entry, dropdown, spinbutton {
    background: #121f31; color: #eaf5ff;
    border: 1px solid #31445e; border-radius: 7px;
    min-height: 28px; padding: 3px 7px;
}
button {
    background: #1b2b41; color: #e5edf8;
    border: 1px solid #344d69; border-radius: 7px;
    min-height: 30px; padding: 5px 12px;
}
button:hover { background: #25415b; }
notebook > header { background: #101a2a; }
notebook tab { padding: 9px 16px; }
checkbutton { color: #e5edf8; }
.status { color: #8dd7c7; }
"#;

#[derive(Clone)]
struct Fields {
    engine: DropDown,
    source: DropDown,
    target: DropDown,
    english: CheckButton,
    persian: CheckButton,
    ocr_mode: DropDown,
    argos_dir: Entry,
    server_url: Entry,
    python: Entry,
    bridge: Entry,
    overlay: CheckButton,
    width: SpinButton,
    height: SpinButton,
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    load_css();

    let settings = AppSettings::load_default().unwrap_or_default();
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Raven Translate — Settings")
        .default_width(720)
        .default_height(560)
        .resizable(true)
        .build();

    let root = gtk::Box::new(Orientation::Vertical, 14);
    root.set_margin_top(18);
    root.set_margin_bottom(16);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let heading = Label::new(None);
    heading.set_markup("<span size='x-large' weight='bold' foreground='#67e8f9'>RAVEN</span> <span size='x-large' weight='bold'>TRANSLATE</span>");
    heading.set_halign(gtk::Align::Start);
    root.append(&heading);

    let notebook = Notebook::new();
    notebook.set_vexpand(true);
    notebook.set_tab_pos(gtk::PositionType::Top);

    let engine_options = vec![
        "Argos · Offline".to_owned(),
        "LibreTranslate · Server".to_owned(),
    ];
    let source_options = language_options(&settings.source_language, true);
    let target_options = language_options(&settings.target_language, false);
    let ocr_options = vec![
        "Auto (recommended)".to_owned(),
        "Block".to_owned(),
        "Line".to_owned(),
    ];

    let engine = dropdown(
        &engine_options,
        if settings.translation_engine == "libretranslate" {
            1
        } else {
            0
        },
    );
    let source = dropdown(
        &source_options,
        selected_language_index(&source_options, &settings.source_language),
    );
    let target = dropdown(
        &target_options,
        selected_language_index(&target_options, &settings.target_language),
    );
    let english = CheckButton::with_label("English");
    english.set_active(settings.ocr_languages.iter().any(|v| v == "eng"));
    let persian = CheckButton::with_label("Persian");
    persian.set_active(settings.ocr_languages.iter().any(|v| v == "fas"));
    let ocr_mode = dropdown(
        &ocr_options,
        match settings.ocr_mode.as_str() {
            "block" => 1,
            "line" => 2,
            _ => 0,
        },
    );

    let argos_dir = Entry::new();
    argos_dir.set_text(
        &settings
            .argos_dir
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let server_url = Entry::new();
    server_url.set_text(settings.libretranslate_url.as_deref().unwrap_or_default());
    let python = Entry::new();
    python.set_text(&settings.argos_python.to_string_lossy());
    let bridge = Entry::new();
    bridge.set_text(
        &settings
            .argos_bridge
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let overlay = CheckButton::with_label("Show translation overlay");
    overlay.set_active(settings.show_overlay);
    let width = SpinButton::with_range(1.0, 4096.0, 1.0);
    width.set_value(settings.overlay_width as f64);
    let height = SpinButton::with_range(1.0, 4096.0, 1.0);
    height.set_value(settings.overlay_height as f64);

    let translation_page = page();
    add_row(&translation_page, 0, "Translation engine", &engine);
    add_row(&translation_page, 1, "Source language", &source);
    add_row(&translation_page, 2, "Target language", &target);
    notebook.append_page(&translation_page, Some(&Label::new(Some("Translation"))));

    let ocr_page = page();
    let languages = gtk::Box::new(Orientation::Horizontal, 18);
    languages.append(&english);
    languages.append(&persian);
    add_row(&ocr_page, 0, "Recognition languages", &languages);
    add_row(&ocr_page, 1, "OCR mode", &ocr_mode);
    notebook.append_page(&ocr_page, Some(&Label::new(Some("OCR"))));

    let backend_page = page();
    add_path_row(
        &backend_page,
        0,
        "Argos model folder",
        &argos_dir,
        FileChooserAction::SelectFolder,
        &window,
    );
    add_row(&backend_page, 1, "LibreTranslate server URL", &server_url);
    add_row(&backend_page, 2, "Python interpreter", &python);
    add_path_row(
        &backend_page,
        3,
        "External bridge script",
        &bridge,
        FileChooserAction::Open,
        &window,
    );
    notebook.append_page(&backend_page, Some(&Label::new(Some("Backend"))));

    let overlay_page = page();
    overlay_page.attach(&overlay, 0, 0, 2, 1);
    add_row(&overlay_page, 1, "Overlay width (px)", &width);
    add_row(&overlay_page, 2, "Overlay height (px)", &height);
    notebook.append_page(&overlay_page, Some(&Label::new(Some("Overlay"))));

    root.append(&notebook);

    let status = Label::new(Some("Changes are applied only after Save."));
    status.add_css_class("status");
    status.set_halign(gtk::Align::Start);
    root.append(&status);

    let actions = gtk::Box::new(Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    let cancel = Button::with_label("Cancel");
    let reset = Button::with_label("Restore defaults");
    let save = Button::with_label("Save changes");
    save.add_css_class("suggested-action");
    actions.append(&cancel);
    actions.append(&reset);
    actions.append(&save);
    root.append(&actions);

    window.set_child(Some(&root));

    let fields = Fields {
        engine,
        source,
        target,
        english,
        persian,
        ocr_mode,
        argos_dir,
        server_url,
        python,
        bridge,
        overlay,
        width,
        height,
    };

    let fields_for_reset = fields.clone();
    let status_for_reset = status.clone();
    reset.connect_clicked(move |_| {
        reset_fields(&fields_for_reset);
        status_for_reset.set_text("Defaults restored in the form. Save to write them.");
    });

    let fields_for_save = fields.clone();
    let status_for_save = status.clone();
    save.connect_clicked(move |_| {
        match collect_settings(&fields_for_save)
            .and_then(|value| value.save_default().map_err(|e| e.to_string()))
        {
            Ok(()) => status_for_save.set_text("Settings saved successfully."),
            Err(error) => status_for_save.set_text(&format!("Could not save settings: {error}")),
        }
    });

    let app_for_cancel = app.clone();
    cancel.connect_clicked(move |_| app_for_cancel.quit());

    window.present();
}

fn page() -> Grid {
    let grid = Grid::new();
    grid.set_row_spacing(16);
    grid.set_column_spacing(18);
    grid.set_margin_top(24);
    grid.set_margin_bottom(20);
    grid.set_margin_start(12);
    grid.set_margin_end(12);
    grid.set_column_homogeneous(false);
    grid
}

fn add_row<W: IsA<gtk::Widget>>(grid: &Grid, row: i32, title: &str, widget: &W) {
    let label = Label::new(Some(title));
    label.set_halign(gtk::Align::Start);
    label.set_valign(gtk::Align::Center);
    grid.attach(&label, 0, row, 1, 1);
    widget.set_hexpand(true);
    grid.attach(widget, 1, row, 1, 1);
}

fn add_path_row(
    grid: &Grid,
    row: i32,
    title: &str,
    entry: &Entry,
    action: FileChooserAction,
    parent: &ApplicationWindow,
) {
    let field = gtk::Box::new(Orientation::Horizontal, 8);
    entry.set_hexpand(true);
    field.append(entry);
    let browse = Button::with_label("Browse…");
    let entry_for_dialog = entry.clone();
    let parent_for_dialog = parent.clone();
    browse.connect_clicked(move |_| {
        let dialog = FileChooserNative::builder()
            .title(if action == FileChooserAction::SelectFolder {
                "Choose a folder"
            } else {
                "Choose a file"
            })
            .transient_for(&parent_for_dialog)
            .action(action)
            .accept_label("Select")
            .cancel_label("Cancel")
            .build();
        let entry_for_response = entry_for_dialog.clone();
        dialog.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                if let Some(path) = dialog.file().and_then(|file| file.path()) {
                    entry_for_response.set_text(&path.to_string_lossy());
                }
            }
            dialog.destroy();
        });
        dialog.show();
    });
    field.append(&browse);
    add_row(grid, row, title, &field);
}

fn dropdown(options: &[String], selected: u32) -> DropDown {
    let refs = options.iter().map(String::as_str).collect::<Vec<_>>();
    let widget = DropDown::from_strings(&refs);
    widget.set_selected(selected.min(options.len().saturating_sub(1) as u32));
    widget.set_hexpand(true);
    widget
}

fn language_options(code: &str, allow_auto: bool) -> Vec<String> {
    let normalized = normalize_language_code(code);
    let mut options = Vec::new();
    if allow_auto {
        options.push("Detect automatically (auto)".to_owned());
    }
    options.extend(
        LANGUAGES
            .iter()
            .map(|(name, value)| format!("{name} ({value})")),
    );
    if !options
        .iter()
        .any(|value| value.ends_with(&format!("({normalized})")))
        && normalized != "auto"
    {
        options.insert(0, format!("Other ({normalized})"));
    }
    options
}

fn selected_language_index(options: &[String], code: &str) -> u32 {
    let normalized = normalize_language_code(code);
    let selected = if normalized == "auto" {
        "Detect automatically (auto)".to_owned()
    } else {
        language_label(&normalized)
    };
    options
        .iter()
        .position(|value| value == &selected)
        .unwrap_or(0) as u32
}

fn language_label(code: &str) -> String {
    LANGUAGES
        .iter()
        .find(|(_, value)| *value == code)
        .map(|(name, value)| format!("{name} ({value})"))
        .unwrap_or_else(|| format!("Other ({code})"))
}

fn normalize_language_code(code: &str) -> String {
    match code.trim().to_ascii_lowercase().as_str() {
        "eng" => "en".to_owned(),
        "fas" => "fa".to_owned(),
        value => value.to_owned(),
    }
}

fn selected_text(dropdown: &DropDown) -> Result<String, String> {
    dropdown
        .selected_item()
        .and_then(|item| item.downcast::<gtk::StringObject>().ok())
        .map(|item| item.string().to_string())
        .ok_or_else(|| "Choose a value from each dropdown.".to_owned())
}

fn parse_language(value: &str) -> Result<String, String> {
    if value == "Detect automatically (auto)" {
        return Ok("auto".to_owned());
    }
    let (_, code) = value
        .rsplit_once('(')
        .ok_or_else(|| "Invalid language selection.".to_owned())?;
    Ok(code
        .strip_suffix(')')
        .ok_or_else(|| "Invalid language selection.".to_owned())?
        .trim()
        .to_owned())
}

fn collect_settings(fields: &Fields) -> Result<AppSettings, String> {
    let translation_engine = match selected_text(&fields.engine)?.as_str() {
        "Argos · Offline" => "argos",
        "LibreTranslate · Server" => "libretranslate",
        _ => return Err("Choose a translation engine.".to_owned()),
    }
    .to_owned();

    let source_language = parse_language(&selected_text(&fields.source)?)?;
    let target_language = parse_language(&selected_text(&fields.target)?)?;
    if target_language == "auto" {
        return Err("Target language cannot use automatic detection.".to_owned());
    }
    if translation_engine == "argos" && source_language == "auto" {
        return Err("Argos does not support automatic source detection.".to_owned());
    }

    let mut ocr_languages = Vec::new();
    if fields.english.is_active() {
        ocr_languages.push("eng".to_owned());
    }
    if fields.persian.is_active() {
        ocr_languages.push("fas".to_owned());
    }
    if ocr_languages.is_empty() {
        return Err("Select at least one OCR language.".to_owned());
    }

    let ocr_mode = match selected_text(&fields.ocr_mode)?.as_str() {
        "Auto (recommended)" => "auto",
        "Block" => "block",
        "Line" => "line",
        _ => return Err("Choose an OCR mode.".to_owned()),
    }
    .to_owned();

    let python = fields.python.text().trim().to_owned();
    if python.is_empty() {
        return Err("Python interpreter cannot be empty.".to_owned());
    }

    Ok(AppSettings {
        translation_engine,
        source_language,
        target_language,
        ocr_languages,
        ocr_mode,
        argos_dir: optional_path(&fields.argos_dir.text()),
        libretranslate_url: optional_string(&fields.server_url.text()),
        argos_python: PathBuf::from(python),
        argos_bridge: optional_path(&fields.bridge.text()),
        show_overlay: fields.overlay.is_active(),
        overlay_width: fields.width.value_as_int().clamp(1, 4096) as u32,
        overlay_height: fields.height.value_as_int().clamp(1, 4096) as u32,
    })
}

fn optional_path(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

fn optional_string(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn reset_fields(fields: &Fields) {
    let defaults = AppSettings::default();
    fields
        .engine
        .set_selected(if defaults.translation_engine == "libretranslate" {
            1
        } else {
            0
        });

    let source = language_options(&defaults.source_language, true);
    fields.source.set_model(Some(&gtk::StringList::new(
        &source.iter().map(String::as_str).collect::<Vec<_>>(),
    )));
    fields
        .source
        .set_selected(selected_language_index(&source, &defaults.source_language));

    let target = language_options(&defaults.target_language, false);
    fields.target.set_model(Some(&gtk::StringList::new(
        &target.iter().map(String::as_str).collect::<Vec<_>>(),
    )));
    fields
        .target
        .set_selected(selected_language_index(&target, &defaults.target_language));

    fields
        .english
        .set_active(defaults.ocr_languages.iter().any(|v| v == "eng"));
    fields
        .persian
        .set_active(defaults.ocr_languages.iter().any(|v| v == "fas"));
    fields
        .ocr_mode
        .set_selected(match defaults.ocr_mode.as_str() {
            "block" => 1,
            "line" => 2,
            _ => 0,
        });
    fields.argos_dir.set_text(
        &defaults
            .argos_dir
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    fields
        .server_url
        .set_text(defaults.libretranslate_url.as_deref().unwrap_or_default());
    fields
        .python
        .set_text(&defaults.argos_python.to_string_lossy());
    fields.bridge.set_text(
        &defaults
            .argos_bridge
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    fields.overlay.set_active(defaults.show_overlay);
    fields.width.set_value(defaults.overlay_width as f64);
    fields.height.set_value(defaults.overlay_height as f64);
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
