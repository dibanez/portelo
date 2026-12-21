//! The password that locks Portelo.
//!
//! Its Argon2 hash lives in its own file next to the configuration, so the
//! interface (which receives the configuration) never sees it and an export
//! never carries it. Locking hides every service and the interface shows
//! only the password field; it keeps someone at the computer out, not
//! someone who can read the files: profiles are not encrypted. Deleting
//! the file removes the password.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};

use crate::error::{AppError, AppResult};

const LOCK_FILE: &str = "lock";
pub const MIN_PASSWORD: usize = 4;
pub const MAX_PASSWORD: usize = 128;

/// Whether Portelo is locked now.
pub struct Lock {
    file: PathBuf,
    locked: AtomicBool,
}

impl Lock {
    /// Starts locked when a password is set.
    pub fn new(data_dir: &Path) -> Self {
        let lock = Self {
            file: data_dir.join(LOCK_FILE),
            locked: AtomicBool::new(false),
        };
        lock.locked.store(lock.is_set(), Ordering::Relaxed);
        lock
    }

    pub fn is_set(&self) -> bool {
        self.hash().is_some()
    }

    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::Relaxed)
    }

    fn hash(&self) -> Option<String> {
        fs::read_to_string(&self.file)
            .ok()
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty())
    }

    /// Checks `password` against the stored one; without a password set,
    /// nothing matches.
    pub fn verify(&self, password: &str) -> bool {
        let Some(hash) = self.hash() else {
            return false;
        };
        PasswordHash::new(&hash)
            .map(|parsed| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .is_ok()
            })
            .unwrap_or(false)
    }

    /// Sets or changes the password; changing it needs the current one.
    pub fn set_password(&self, current: Option<&str>, password: &str) -> AppResult<()> {
        if self.is_set() && !current.is_some_and(|c| self.verify(c)) {
            return Err(AppError::LockWrongPassword);
        }
        let length = password.chars().count();
        if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&length) {
            return Err(AppError::LockPasswordLength(MIN_PASSWORD, MAX_PASSWORD));
        }
        // 16 random bytes from the system's generator (what a v4 UUID is).
        let salt = SaltString::encode_b64(uuid::Uuid::new_v4().as_bytes())
            .map_err(|e| AppError::Storage(format!("cannot salt the password: {e}")))?;
        let hash = Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| AppError::Storage(format!("cannot hash the password: {e}")))?
            .to_string();
        write_private(&self.file, &hash)
    }

    /// Removes the password, which needs the current one.
    pub fn remove_password(&self, current: &str) -> AppResult<()> {
        if !self.is_set() {
            return Err(AppError::LockNotSet);
        }
        if !self.verify(current) {
            return Err(AppError::LockWrongPassword);
        }
        fs::remove_file(&self.file)
            .map_err(|e| AppError::Storage(format!("cannot remove the password: {e}")))?;
        self.locked.store(false, Ordering::Relaxed);
        Ok(())
    }

    pub fn lock(&self) -> AppResult<()> {
        if !self.is_set() {
            return Err(AppError::LockNotSet);
        }
        self.locked.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn unlock(&self, password: &str) -> AppResult<()> {
        if !self.verify(password) {
            return Err(AppError::LockWrongPassword);
        }
        self.locked.store(false, Ordering::Relaxed);
        Ok(())
    }
}

/// Writes the file readable by its owner only, replacing it atomically.
pub(crate) fn write_private(path: &Path, contents: &str) -> AppResult<()> {
    let failed =
        |e: std::io::Error| AppError::Storage(format!("cannot write {}: {e}", path.display()));
    let temp = path.with_extension("tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    {
        use std::io::Write;
        let mut file = options.open(&temp).map_err(failed)?;
        file.write_all(contents.as_bytes()).map_err(failed)?;
        file.sync_all().map_err(failed)?;
    }
    fs::rename(&temp, path).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory, removed when the guard drops.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("portelo-lock-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn sets_checks_changes_and_removes_the_password() {
        let dir = TempDir::new();
        let lock = Lock::new(dir.path());
        assert!(!lock.is_set() && !lock.is_locked());
        assert!(matches!(lock.lock(), Err(AppError::LockNotSet)));
        assert!(!lock.verify(""));

        assert!(matches!(
            lock.set_password(None, "abc"),
            Err(AppError::LockPasswordLength(4, 128))
        ));
        lock.set_password(None, "clave secreta").unwrap();
        assert!(lock.is_set());
        let stored = fs::read_to_string(dir.path().join(LOCK_FILE)).unwrap();
        assert!(stored.starts_with("$argon2") && !stored.contains("clave secreta"));
        assert!(lock.verify("clave secreta") && !lock.verify("Clave secreta"));

        // Changing it needs the current one.
        assert!(matches!(
            lock.set_password(None, "otra clave"),
            Err(AppError::LockWrongPassword)
        ));
        assert!(matches!(
            lock.set_password(Some("mal"), "otra clave"),
            Err(AppError::LockWrongPassword)
        ));
        lock.set_password(Some("clave secreta"), "otra clave")
            .unwrap();
        assert!(lock.verify("otra clave") && !lock.verify("clave secreta"));

        lock.lock().unwrap();
        assert!(lock.is_locked());
        assert!(matches!(
            lock.unlock("mal"),
            Err(AppError::LockWrongPassword)
        ));
        assert!(lock.is_locked());
        lock.unlock("otra clave").unwrap();
        assert!(!lock.is_locked());

        assert!(matches!(
            lock.remove_password("mal"),
            Err(AppError::LockWrongPassword)
        ));
        lock.remove_password("otra clave").unwrap();
        assert!(!lock.is_set());
        assert!(matches!(
            lock.remove_password("otra clave"),
            Err(AppError::LockNotSet)
        ));
    }

    #[test]
    fn starts_locked_when_a_password_is_set() {
        let dir = TempDir::new();
        Lock::new(dir.path()).set_password(None, "1234").unwrap();
        let lock = Lock::new(dir.path());
        assert!(lock.is_set() && lock.is_locked());
    }

    #[cfg(unix)]
    #[test]
    fn only_its_owner_can_read_the_hash() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new();
        Lock::new(dir.path()).set_password(None, "1234").unwrap();
        let mode = fs::metadata(dir.path().join(LOCK_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
