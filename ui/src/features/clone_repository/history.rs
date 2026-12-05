use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

const MAX_URLS: usize = 10;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct CloneHistory {
    pub parent: Option<PathBuf>,
    pub urls: Vec<String>,
}

impl CloneHistory {
    pub(super) fn load() -> Self {
        history_file().and_then(|file| Self::read(&file).ok()).unwrap_or_default()
    }

    fn read(file: &Path) -> io::Result<Self> {
        let mut history = match fs::read(file) {
            Ok(contents) => serde_json::from_slice::<Self>(&contents).unwrap_or_default(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error),
        };
        history.urls.truncate(MAX_URLS);
        history.parent = history.parent.filter(|parent| parent.is_absolute());
        Ok(history)
    }

    pub(super) fn remember(url: &str, destination: &Path) {
        if let Some(file) = history_file() {
            let _ = Self::record(&file, url, destination);
        }
    }

    fn record(file: &Path, url: &str, destination: &Path) -> io::Result<()> {
        let dir =
            file.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing config directory"))?;
        fs::create_dir_all(dir)?;
        // Hold the lock across the read and rename so another running copy cannot lose an entry.
        let lock =
            OpenOptions::new().read(true).write(true).create(true).truncate(false).open(file.with_extension("lock"))?;
        lock.lock()?;

        let mut history = Self::read(file)?;
        history.parent = destination.parent().map(Path::to_path_buf);
        history.urls.retain(|entry| entry != url);
        history.urls.insert(0, url.to_owned());
        history.urls.truncate(MAX_URLS);

        let mut temp = NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut temp, &history)?;
        temp.flush()?;
        temp.persist(file)?;
        Ok(())
    }
}

fn history_file() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("gpuide").join("clone-history.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reloads_the_last_parent_and_latest_ten_distinct_urls() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("clone-history.json");
        for index in 0..12 {
            CloneHistory::record(&file, &format!("https://example.test/repo{index}.git"), &temp.path().join("repo"))
                .unwrap();
        }
        let destination = temp.path().join("elsewhere").join("repo");
        let repeated = "https://example.test/repo6.git";
        CloneHistory::record(&file, repeated, &destination).unwrap();

        let history = CloneHistory::read(&file).unwrap();
        assert_eq!(history.parent.as_deref(), destination.parent());
        assert_eq!(history.urls.len(), 10);
        assert_eq!(history.urls[0], repeated);
        assert_eq!(history.urls[1], "https://example.test/repo11.git");
        assert_eq!(history.urls.iter().filter(|&entry| entry == repeated).count(), 1);
        assert!(!history.urls.iter().any(|entry| entry.ends_with("repo1.git")));
    }
}
