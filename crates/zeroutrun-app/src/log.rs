// SPDX-License-Identifier: MIT
//! The log of the app: `~/.local/share/zeroutrun/zeroutrun.log`, truncated at each start. The Gh0st OS shell keeps stderr and
//! no journal can be read over `ssh`, so this file is how anyone learns what the app did.

use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

pub struct Log {
    file: Option<File>,
    start: Instant,
}

impl Log {
    pub fn open(path: Option<PathBuf>) -> Self {
        let file = path.and_then(|p| {
            if let Some(dir) = p.parent() {
                fs::create_dir_all(dir).ok()?;
            }
            File::create(p).ok()
        });
        Self { file, start: Instant::now() }
    }

    /// One line, with the seconds since the start. Also on stderr.
    pub fn line(&mut self, text: &str) {
        let line = format!("[{:8.2}] {text}", self.start.elapsed().as_secs_f32());
        eprintln!("zeroutrun: {line}");
        if let Some(f) = &mut self.file {
            let _ = writeln!(f, "{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_go_to_the_file_and_the_file_is_new_each_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b/log.txt");
        let mut log = Log::open(Some(path.clone()));
        log.line("first");
        log.line("second");
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("] first") && text.contains("] second"));
        let mut again = Log::open(Some(path.clone()));
        again.line("third");
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 1, "truncated at each start");
        Log::open(None).line("no file: only stderr");
    }
}
