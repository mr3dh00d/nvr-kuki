//! Integración: `FsConfigStorage` sobre un directorio temporal.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nvr_domain::ports::ConfigStorage;
use nvr_infra::fs::FsConfigStorage;

/// 2024-03-09T14:30:00Z.
const FIXED_UNIX_SECS: u64 = 1_709_994_600;

/// Directorio temporal propio de cada test, borrado al soltarlo.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("nvr-kuki-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn file_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn storage_in(dir: &TempDir) -> FsConfigStorage {
    let at = UNIX_EPOCH + Duration::from_secs(FIXED_UNIX_SECS);
    FsConfigStorage::with_clock(
        dir.0.join("cameras.json"),
        Box::new(move || -> SystemTime { at }),
    )
}

#[test]
fn write_atomic_leaves_the_new_content_and_no_tmp_file() {
    let dir = TempDir::new("write-atomic");
    let storage = storage_in(&dir);
    assert_eq!(storage.read(), Ok(None));

    storage
        .write_atomic("{\"version\":1,\"viejo\":true}")
        .unwrap();
    storage
        .write_atomic("{\"version\":1,\"nuevo\":true}")
        .unwrap();

    assert_eq!(
        storage.read(),
        Ok(Some("{\"version\":1,\"nuevo\":true}".to_string()))
    );
    assert_eq!(dir.file_names(), ["cameras.json"]);
}

#[test]
fn quarantine_renames_the_file_with_a_utc_timestamp() {
    let dir = TempDir::new("quarantine");
    let storage = storage_in(&dir);
    storage.write_atomic("{ roto").unwrap();

    storage.quarantine_corrupt().unwrap();

    assert_eq!(dir.file_names(), ["cameras.json.bak-20240309-143000"]);
    assert_eq!(storage.read(), Ok(None));
    let kept = fs::read_to_string(dir.0.join("cameras.json.bak-20240309-143000")).unwrap();
    assert_eq!(kept, "{ roto");
}
