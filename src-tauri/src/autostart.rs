//! Launching Portelo when the user logs in.
//!
//! On Linux this is an XDG autostart entry (`~/.config/autostart`), or a
//! request to the Background portal inside a Flatpak, which cannot write
//! there. Portelo then starts hidden in the tray (`--hidden`) when the
//! desktop shows one.

use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Command-line flag of a launch at login: start in the tray.
pub const HIDDEN_ARG: &str = "--hidden";
pub const ENTRY_FILE: &str = "portelo.desktop";

/// Where the autostart entry lives; tests point it at a temporary folder.
pub struct Autostart {
    dir: Option<PathBuf>,
}

impl Autostart {
    /// `$XDG_CONFIG_HOME/autostart`, or `~/.config/autostart`.
    pub fn from_env() -> Self {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".config")));
        Self {
            dir: config.map(|c| c.join("autostart")),
        }
    }

    #[cfg(test)]
    pub fn in_dir(dir: PathBuf) -> Self {
        Self { dir: Some(dir) }
    }

    pub fn entry_path(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(ENTRY_FILE))
    }

    /// Creates (or refreshes, the program may have moved) or removes the
    /// launch at login.
    pub fn set(&self, enabled: bool) -> AppResult<()> {
        if cfg!(not(target_os = "linux")) {
            // TODO(windows, macos): registry Run key / login item.
            return if enabled {
                Err(AppError::Unsupported)
            } else {
                Ok(())
            };
        }
        if std::env::var_os("FLATPAK_ID").is_some() {
            return request_background(enabled);
        }
        let path = self
            .entry_path()
            .ok_or_else(|| AppError::Autostart("no home folder".to_string()))?;
        let failed = |e: std::io::Error| AppError::Autostart(e.to_string());
        if enabled {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(failed)?;
            }
            std::fs::write(&path, desktop_entry(&launch_command())).map_err(failed)?;
        } else if path.exists() {
            std::fs::remove_file(&path).map_err(failed)?;
        }
        Ok(())
    }
}

/// What the autostart entry runs: the AppImage file rather than its
/// temporary mount, the snap command, or this executable.
fn launch_command() -> String {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return quote(&appimage.to_string_lossy());
    }
    if let Some(snap) = std::env::var_os("SNAP_NAME") {
        return quote(&snap.to_string_lossy());
    }
    std::env::current_exe()
        .map(|exe| quote(&exe.to_string_lossy()))
        .unwrap_or_else(|_| "portelo".to_string())
}

/// Quotes an argument of an `Exec` key (Desktop Entry Specification).
fn quote(arg: &str) -> String {
    let safe = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c));
    if safe {
        return arg.to_string();
    }
    let mut quoted = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    // The key's value is itself unescaped once more: double the backslashes.
    quoted.replace('\\', "\\\\")
}

fn desktop_entry(command: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Portelo\n\
         Comment=Your web services, in a single window\n\
         Exec={command} {HIDDEN_ARG}\n\
         Icon=portelo\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

/// Asks the Background portal to launch the Flatpak at login (or not).
#[cfg(target_os = "linux")]
fn request_background(enabled: bool) -> AppResult<()> {
    use gtk::{gio, glib, prelude::*};
    let failed = |e: glib::Error| AppError::Autostart(e.to_string());
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(failed)?;
    let options = glib::VariantDict::new(None);
    options.insert("reason", "Open Portelo when you log in");
    options.insert("autostart", enabled);
    options.insert(
        "commandline",
        vec!["portelo".to_string(), HIDDEN_ARG.to_string()],
    );
    options.insert("dbus-activatable", false);
    bus.call_sync(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Background",
        "RequestBackground",
        Some(&("", options.end()).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        gio::Cancellable::NONE,
    )
    .map_err(failed)?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn request_background(_enabled: bool) -> AppResult<()> {
    Err(AppError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_exec_arguments() {
        assert_eq!(quote("/usr/bin/portelo"), "/usr/bin/portelo");
        assert_eq!(
            quote("/home/ana/Apps/Portelo 0.2.AppImage"),
            "\"/home/ana/Apps/Portelo 0.2.AppImage\""
        );
        assert_eq!(quote("/tmp/a$b"), "\"/tmp/a\\\\$b\"");
    }

    #[test]
    fn entry_starts_hidden() {
        let entry = desktop_entry("/usr/bin/portelo");
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nExec=/usr/bin/portelo --hidden\n"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn creates_and_removes_the_entry() {
        let dir = std::env::temp_dir().join(format!("portelo-autostart-{}", uuid::Uuid::new_v4()));
        let autostart = Autostart::in_dir(dir.join("autostart"));
        let path = autostart.entry_path().unwrap();
        autostart.set(true).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("--hidden"));
        autostart.set(true).unwrap();
        autostart.set(false).unwrap();
        assert!(!path.exists());
        autostart.set(false).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
}
