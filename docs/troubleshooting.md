# Troubleshooting

This guide covers common setup and runtime problems in Raven Translate. For API and configuration details, see the [Development guide](development.md), [Persistent settings](settings.md), and [Overlay](overlay.md).

## Build fails while compiling GTK4

The application and overlay crates depend on GTK4. Install the GTK4 development package and the build tools required by your distribution.

On Arch Linux, the common packages are:

~~~bash
sudo pacman -S --needed gtk4 pkgconf base-devel
~~~

Check that pkg-config can find GTK4:

~~~bash
pkg-config --modversion gtk4
~~~

If the command cannot find the package, verify that the development files are installed and that pkg-config is available in PATH. Then retry the build:

~~~bash
cargo check --workspace --all-targets
~~~

## Region selection or screenshot capture does not start

The current capture backend uses **slurp** to select a region and **grim** to capture it. Both commands must be available in PATH, and the capture workflow requires a Wayland session.

Check the tools and session type:

~~~bash
command -v slurp
command -v grim
printf '%s\n' "$XDG_SESSION_TYPE"
~~~

The session type should be **wayland**. If either executable is missing, install it with your distribution's package manager. A native GTK4 settings window can run under X11, but that does not make the current screen-capture backend work on X11.

## Tesseract reports that a language is unavailable

The current application configuration supports English (**eng**) and Persian (**fas**) OCR. Tesseract also needs the matching trained data files installed.

List the language data visible to Tesseract:

~~~bash
tesseract --list-langs
~~~

Make sure the output includes every language requested by the OCR setting. For a mixed English/Persian run, the expected language list is **eng** and **fas**. If a language is missing, install the corresponding Tesseract language-data package for your distribution, then run the command again.

You can test OCR independently of Raven Translate:

~~~bash
tesseract /path/to/image.png stdout -l eng+fas --psm 3
~~~

## Argos cannot import argostranslate

The Python interpreter selected in Raven Translate must be the same environment where the **argostranslate** package is installed. Installing the package into the system Python does not make it available to a separate virtual environment, and the reverse is also true.

Test the exact interpreter configured in **raven-config → Backend → Python interpreter**:

~~~bash
/path/to/python -c 'import argostranslate.translate; print("Argos OK")'
~~~

The executable should normally be the environment's **bin/python**, not a shell activation script or a wrapper that only activates the environment. You can also set **RAVEN_ARGOS_PYTHON** to that executable path.

The CLI runs this import check before opening the region selector. When it fails, configure the correct interpreter and rerun the command.

## Argos reports that a translation model is not installed

The Argos data directory and the Python environment are separate settings. The data directory is passed as **--argos-dir** or **RAVEN_ARGOS_DIR**; the interpreter is selected separately.

Check that the configured Argos data root is the one containing the installed Argos runtime data. The engine uses **data**, **cache**, and **config** subdirectories beneath that root. Also verify that a model for the requested source-to-target language pair has been installed.

Argos currently requires an explicit source language. Automatic source detection is available only with backends that support it, such as a suitably configured LibreTranslate server.

## LibreTranslate cannot be reached

Check that the configured URL is the server's base URL and that the server is reachable from the machine running Raven Translate. The engine sends translation requests to the server's **/translate** route.

The URL can be set in **raven-config → Backend → LibreTranslate URL**, with **--libretranslate-url**, or through **RAVEN_LIBRETRANSLATE_URL**.

When the server requires authentication, provide **RAVEN_LIBRETRANSLATE_API_KEY** in the process environment. API keys are deliberately not stored in the settings file or passed as command-line arguments.

## The overlay does not appear below the selected region

The GTK4 overlay retains the selected region geometry in its public API for compatibility, but it does not use those coordinates to position its top-level window.

Wayland compositors control top-level window placement and stacking. Clients cannot request arbitrary screen coordinates or guarantee always-on-top behavior. The compositor may place the overlay somewhere other than directly below the selected region.

This is a platform constraint, not a missing setting. See [Overlay positioning and stacking](overlay.md#wayland-positioning-and-stacking).

## The overlay is not shown

The overlay visibility preference is stored in the shared settings file. The CLI can override it for one run:

~~~bash
raven-translate --no-overlay
raven-translate --overlay
~~~

The first command suppresses the overlay; the second requests it even when saved settings have it disabled. Both commands still require the normal capture, OCR, and translation dependencies unless the operation exits earlier.

The overlay also requires an active graphical desktop session. Workspace tests do not open a window, so they can run without a live desktop session.

## Settings cannot be loaded

A missing settings file is treated as a fresh configuration and defaults are used. Malformed JSON or invalid setting values return an error instead of being silently replaced.

The normal settings path is:

- **$XDG_CONFIG_HOME/raven-translate/settings.json**, when XDG_CONFIG_HOME is an absolute path.
- Otherwise, **~/.config/raven-translate/settings.json**.

You can check whether the file contains valid JSON with Python:

~~~bash
python -m json.tool ~/.config/raven-translate/settings.json
~~~

If you use a custom **XDG_CONFIG_HOME**, run the command against that path instead. Back up the file before editing it manually. The graphical editor can also be used to restore and save the default preferences.

## Still failing?

When reporting an issue, include the command you ran, the relevant error output, your Linux distribution, whether the session is Wayland or X11, and which translation backend you selected. Do not include API keys, access tokens, or other secrets in logs or issue reports.
