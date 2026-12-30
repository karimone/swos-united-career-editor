use crate::database::{Database, FILENAME, URL};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 32 * 1024 * 1024;
const APP_NAME: &str = "swos-united-career-editor";

pub enum Action {
    Auto,
    Refresh,
    Import(PathBuf),
}
pub struct Loaded {
    pub database: Database,
    pub path: PathBuf,
    pub source: &'static str,
}

pub fn folder() -> Result<PathBuf, String> {
    if let Some(custom) = std::env::var_os("SWOS_EDITOR_CACHE_DIR").filter(|s| !s.is_empty()) {
        return Ok(PathBuf::from(custom));
    }
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Caches"));
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("AppData/Local"))
        });
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")));
    let folder = base
        .ok_or("Cannot locate user cache folder")?
        .join(APP_NAME);
    #[cfg(target_os = "windows")]
    let folder = folder.join("cache");
    Ok(folder)
}

// Validate the complete workbook in a temporary file before replacing the cache.
// A timeout, truncated download, HTTP error or invalid workbook never replaces a valid file.
fn install(mut input: impl Read, path: &Path) -> Result<Database, String> {
    let parent = path.parent().ok_or("Invalid cache path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temp = parent.join(format!(".database-{}-{nonce}.xlsx", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        let bytes = io::copy(&mut input.by_ref().take(MAX_BYTES + 1), &mut file)
            .map_err(|e| e.to_string())?;
        if bytes > MAX_BYTES || bytes == 0 {
            return Err("Workbook is empty or larger than 32 MiB".into());
        }
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        let db = Database::open(&temp)?;
        fs::rename(&temp, path).map_err(|e| format!("Unable to replace database cache: {e}"))?;
        Ok(db)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

// Standard HTTPS-specific proxy takes precedence over a generic ALL_PROXY.
// Respect explicit NO_PROXY entries for the fixed official download host.
fn download_proxy() -> Result<Option<ureq::Proxy>, String> {
    let no_proxy = std::env::var("no_proxy")
        .or_else(|_| std::env::var("NO_PROXY"))
        .unwrap_or_default();
    let host = "swosunited.com";
    if no_proxy.split(',').map(str::trim).any(|entry| {
        let entry = entry
            .trim_end_matches(":443")
            .trim_start_matches("*.")
            .trim_start_matches('.')
            .to_ascii_lowercase();
        entry == "*" || entry == host || (!entry.is_empty() && host.ends_with(&format!(".{entry}")))
    }) {
        return Ok(None);
    }
    if let Some(value) = ["https_proxy", "HTTPS_PROXY"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|v| !v.trim().is_empty()))
    {
        return ureq::Proxy::new(&value)
            .map(Some)
            .map_err(|_| "Invalid HTTPS proxy configuration".into());
    }
    Ok(ureq::Proxy::try_from_env())
}

// Ring provides conventional authenticated TLS without a CMake/AWS-LC build dependency.
#[allow(deprecated)]
fn download(path: &Path) -> Result<Database, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .proxy(download_proxy()?)
        .timeout_global(Some(Duration::from_secs(60)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .unversioned_rustls_crypto_provider(Arc::new(
                    rustls::crypto::ring::default_provider(),
                ))
                .build(),
        )
        .build()
        .into();
    let mut response = agent
        .get(URL)
        .header(
            "User-Agent",
            concat!("SWOS-United-Career-Editor/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| format!("Official database download failed: {e}"))?;
    install(response.body_mut().as_reader(), path)
}

pub fn load(action: Action) -> Result<Loaded, String> {
    load_at(&folder()?, action)
}
fn load_at(folder: &Path, action: Action) -> Result<Loaded, String> {
    let path = folder.join(FILENAME);
    let (database, source) = match action {
        Action::Auto => match Database::open(&path) {
            Ok(db) => (db, "Loaded from cache"),
            Err(_) => (download(&path)?, "Downloaded and cached"),
        },
        Action::Refresh => (download(&path)?, "Refreshed from SWOS United"),
        Action::Import(file) => {
            let input = File::open(file).map_err(|e| e.to_string())?;
            (install(input, &path)?, "Imported and cached")
        }
    };
    Ok(Loaded {
        database,
        path,
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "swos-db-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn invalid_workbook_does_not_replace_previous_cache() {
        let root = scratch();
        let path = root.join(FILENAME);
        fs::write(&path, b"previous bytes").unwrap();
        assert!(install(&b"not a workbook"[..], &path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"previous bytes");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn real_workbook_persists_and_reloads_if_provided() {
        let Some(source) = std::env::var_os("SWOS_TEST_DB") else {
            return;
        };
        let root = scratch();
        let first = load_at(&root, Action::Import(PathBuf::from(source))).unwrap();
        let second = load_at(&root, Action::Auto).unwrap();
        assert_eq!(second.source, "Loaded from cache");
        assert_eq!(first.database.count, second.database.count);
        assert!(second.database.count > 50_000);
        fs::remove_dir_all(root).unwrap();
    }
}
