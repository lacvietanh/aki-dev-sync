//! A unit test's own temp folder, removed when the test ends, pass or fail.

use std::path::{Path, PathBuf};

pub(crate) struct TestDir(PathBuf);

impl TestDir {
    /// `<temp>/aki-<area>-test-<tag>-<pid>`: the tag keeps tests apart, the pid keeps runs apart.
    pub(crate) fn path_for(area: &str, tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aki-{}-test-{}-{}",
            area,
            tag.replace('/', "_"),
            std::process::id()
        ))
    }

    /// Creates the folder empty, clearing what a killed run left there.
    pub(crate) fn new(area: &str, tag: &str) -> Self {
        let dir = Self::path_for(area, tag);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TestDir(dir)
    }

    /// The folder as the string path the app's own functions take.
    pub(crate) fn path(&self) -> String {
        self.0.to_string_lossy().to_string()
    }
}

impl std::ops::Deref for TestDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
