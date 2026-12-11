//! Launching Portelo when the user logs in.
//!
//! - Linux: an XDG autostart entry (`~/.config/autostart`), or a request to
//!   the Background portal inside a Flatpak, which cannot write there.
//! - Windows: a value in the user's `Run` registry key.
//! - macOS: a launch agent in `~/Library/LaunchAgents`.
//!
//! Portelo then starts hidden in the tray (`--hidden`) when the desktop shows
//! one.

#[cfg(any(test, not(target_os = "windows")))]
use std::path::Path;
use std::path::PathBuf;

use crate::error::{AppError, AppResult};

/// Command-line flag of a launch at login: start in the tray.
pub const HIDDEN_ARG: &str = "--hidden";
#[cfg(target_os = "linux")]
pub const ENTRY_FILE: &str = "portelo.desktop";
/// The launch agent's label and file name: the app's bundle identifier.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const AGENT_LABEL: &str = "app.portelo.desktop";
/// The user's registry key of programs started at login.
#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Windows records that the user turned a `Run` entry off (Task Manager,
/// Settings → Apps → Startup).
#[cfg(target_os = "windows")]
const STARTUP_APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(target_os = "windows")]
const RUN_VALUE: &str = "Portelo";

/// Where the launch at login lives; tests point it at a temporary place.
pub struct Autostart {
    /// Linux: the autostart folder. macOS: the launch agents folder.
    /// Windows: the registry key under `HKEY_CURRENT_USER`.
    location: Option<PathBuf>,
}

impl Autostart {
    /// `$XDG_CONFIG_HOME/autostart`, or `~/.config/autostart`.
    #[cfg(target_os = "linux")]
    pub fn from_env() -> Self {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".config")));
        Self {
            location: config.map(|c| c.join("autostart")),
        }
    }

    /// `~/Library/LaunchAgents`.
    #[cfg(target_os = "macos")]
    pub fn from_env() -> Self {
        Self {
            location: std::env::var_os("HOME")
                .map(|home| Path::new(&home).join("Library").join("LaunchAgents")),
        }
    }

    #[cfg(target_os = "windows")]
    pub fn from_env() -> Self {
        Self {
            location: Some(PathBuf::from(RUN_KEY)),
        }
    }

    #[cfg(test)]
    pub fn at(location: PathBuf) -> Self {
        Self {
            location: Some(location),
        }
    }

    /// A launch at login of the tests, which never touches the user's:
    /// inside `dir`, or a registry key of its own on Windows.
    #[cfg(test)]
    pub fn for_tests(dir: &Path) -> Self {
        if cfg!(target_os = "windows") {
            let _ = dir;
            Self::at(PathBuf::from(format!(
                r"Software\Portelo-test-{}\Run",
                uuid::Uuid::new_v4()
            )))
        } else {
            Self::at(dir.join("autostart"))
        }
    }

    /// Whether the launch at login is set (tests).
    #[cfg(test)]
    pub fn is_set(&self) -> bool {
        #[cfg(target_os = "windows")]
        return self.location.as_ref().is_some_and(|key| {
            registry::get_string(&key.to_string_lossy(), RUN_VALUE)
                .is_some_and(|command| command.ends_with(HIDDEN_ARG))
        });
        #[cfg(not(target_os = "windows"))]
        self.entry_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .is_some_and(|entry| entry.contains(HIDDEN_ARG))
    }

    /// Removes what the tests created outside their folder.
    #[cfg(test)]
    pub fn clean_up_tests(&self) {
        #[cfg(target_os = "windows")]
        if let Some(key) = &self.location {
            registry::delete_key(key.to_string_lossy().trim_end_matches(r"\Run"));
        }
    }

    #[cfg(target_os = "linux")]
    pub fn entry_path(&self) -> Option<PathBuf> {
        self.location.as_ref().map(|d| d.join(ENTRY_FILE))
    }

    #[cfg(target_os = "macos")]
    pub fn entry_path(&self) -> Option<PathBuf> {
        self.location
            .as_ref()
            .map(|d| d.join(format!("{AGENT_LABEL}.plist")))
    }

    /// Creates (or refreshes, the program may have moved) or removes the
    /// launch at login.
    #[cfg(target_os = "linux")]
    pub fn set(&self, enabled: bool) -> AppResult<()> {
        if std::env::var_os("FLATPAK_ID").is_some() {
            return request_background(enabled);
        }
        let path = self
            .entry_path()
            .ok_or_else(|| AppError::Autostart("no home folder".to_string()))?;
        write_or_remove(&path, enabled.then(|| desktop_entry(&launch_command())))
    }

    #[cfg(target_os = "macos")]
    pub fn set(&self, enabled: bool) -> AppResult<()> {
        let path = self
            .entry_path()
            .ok_or_else(|| AppError::Autostart("no home folder".to_string()))?;
        let program = std::env::current_exe().map_err(|e| AppError::Autostart(e.to_string()))?;
        write_or_remove(
            &path,
            enabled.then(|| launch_agent(&program.to_string_lossy())),
        )
    }

    #[cfg(target_os = "windows")]
    pub fn set(&self, enabled: bool) -> AppResult<()> {
        self.write_run_value(enabled)?;
        // Turning it on in Portelo overrides an earlier "off" in Windows' own
        // startup list, which would otherwise keep it from running.
        if enabled && self.location.as_deref() == Some(std::path::Path::new(RUN_KEY)) {
            registry::delete_value(STARTUP_APPROVED_KEY, RUN_VALUE)?;
        }
        Ok(())
    }

    /// Points the launch at login at this program again (it may have
    /// moved), keeping what the user chose in Windows' startup list.
    #[cfg(target_os = "windows")]
    pub fn refresh(&self) -> AppResult<()> {
        self.write_run_value(true)
    }

    #[cfg(not(target_os = "windows"))]
    pub fn refresh(&self) -> AppResult<()> {
        self.set(true)
    }

    #[cfg(target_os = "windows")]
    fn write_run_value(&self, enabled: bool) -> AppResult<()> {
        let key = self
            .location
            .as_ref()
            .ok_or_else(|| AppError::Autostart("no registry key".to_string()))?
            .to_string_lossy()
            .into_owned();
        if enabled {
            let program =
                std::env::current_exe().map_err(|e| AppError::Autostart(e.to_string()))?;
            registry::set_string(&key, RUN_VALUE, &run_command(&program.to_string_lossy()))
        } else {
            registry::delete_value(&key, RUN_VALUE)
        }
    }
}

/// Writes `contents` to `path` (creating its folder), or removes the file
/// when there is nothing to write.
#[cfg(not(target_os = "windows"))]
fn write_or_remove(path: &Path, contents: Option<String>) -> AppResult<()> {
    let failed = |e: std::io::Error| AppError::Autostart(e.to_string());
    match contents {
        Some(contents) => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(failed)?;
            }
            std::fs::write(path, contents).map_err(failed)
        }
        None if path.exists() => std::fs::remove_file(path).map_err(failed),
        None => Ok(()),
    }
}

/// What the autostart entry runs: the AppImage file rather than its
/// temporary mount, the snap command, or this executable.
#[cfg(target_os = "linux")]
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
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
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

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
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

/// The launch agent that opens `program` (the executable inside the app
/// bundle) at login. `AssociatedBundleIdentifiers` makes *Login Items* in
/// System Settings name it after Portelo.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn launch_agent(program: &str) -> String {
    let label = AGENT_LABEL;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \t<key>Label</key>\n\
         \t<string>{label}</string>\n\
         \t<key>AssociatedBundleIdentifiers</key>\n\
         \t<string>{label}</string>\n\
         \t<key>ProgramArguments</key>\n\
         \t<array>\n\
         \t\t<string>{}</string>\n\
         \t\t<string>{HIDDEN_ARG}</string>\n\
         \t</array>\n\
         \t<key>RunAtLoad</key>\n\
         \t<true/>\n\
         \t<key>ProcessType</key>\n\
         \t<string>Interactive</string>\n\
         </dict>\n\
         </plist>\n",
        xml_escape(program)
    )
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The command line of the `Run` value: the quoted program and the flag.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn run_command(program: &str) -> String {
    format!("\"{program}\" {HIDDEN_ARG}")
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

/// String values under `HKEY_CURRENT_USER`.
#[cfg(target_os = "windows")]
mod registry {
    use windows::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR},
        System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ},
    };
    use windows_core::HSTRING;

    use crate::error::{AppError, AppResult};

    fn check(status: WIN32_ERROR) -> AppResult<()> {
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(AppError::Autostart(
                windows_core::Error::from(status.to_hresult()).message(),
            ))
        }
    }

    /// Creates the key if needed and sets the value.
    pub fn set_string(key: &str, name: &str, value: &str) -> AppResult<()> {
        // REG_SZ data is the UTF-16 text with its terminating null.
        let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                &HSTRING::from(name),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        };
        check(status)
    }

    /// Reads a value; `None` when it (or its key) does not exist.
    #[cfg(test)]
    pub fn get_string(key: &str, name: &str) -> Option<String> {
        use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
        let mut size = 0u32;
        let (key, name) = (HSTRING::from(key), HSTRING::from(name));
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let mut data = vec![0u16; (size as usize).div_ceil(2)];
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                RRF_RT_REG_SZ,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        (status == ERROR_SUCCESS).then(|| {
            let end = data.iter().position(|&c| c == 0).unwrap_or(data.len());
            String::from_utf16_lossy(&data[..end])
        })
    }

    /// Removes a value; one that does not exist is not an error.
    pub fn delete_value(key: &str, name: &str) -> AppResult<()> {
        let status = unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name))
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status)
    }

    /// Removes a whole key of the tests.
    #[cfg(test)]
    pub fn delete_key(key: &str) {
        use windows::Win32::System::Registry::RegDeleteTreeW;
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key));
        }
    }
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

    #[test]
    fn launch_agent_runs_the_program_hidden() {
        let agent = launch_agent("/Applications/Tom & Jerry.app/Contents/MacOS/portelo");
        assert!(agent.contains("<key>Label</key>\n\t<string>app.portelo.desktop</string>"));
        assert!(agent.contains(
            "<string>/Applications/Tom &amp; Jerry.app/Contents/MacOS/portelo</string>\n\
             \t\t<string>--hidden</string>"
        ));
        assert!(agent.contains("<key>RunAtLoad</key>\n\t<true/>"));
    }

    #[test]
    fn run_command_quotes_the_program() {
        assert_eq!(
            run_command(r"C:\Users\Ana Pérez\AppData\Local\Portelo\portelo.exe"),
            r#""C:\Users\Ana Pérez\AppData\Local\Portelo\portelo.exe" --hidden"#
        );
    }

    #[test]
    fn creates_and_removes_the_launch_at_login() {
        let dir = std::env::temp_dir().join(format!("portelo-autostart-{}", uuid::Uuid::new_v4()));
        let autostart = Autostart::for_tests(&dir);
        autostart.set(true).unwrap();
        assert!(autostart.is_set());
        autostart.set(true).unwrap();
        autostart.set(false).unwrap();
        assert!(!autostart.is_set());
        autostart.set(false).unwrap();
        autostart.clean_up_tests();
        let _ = std::fs::remove_dir_all(dir);
    }
}
