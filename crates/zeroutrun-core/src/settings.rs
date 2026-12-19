// SPDX-License-Identifier: MIT
//! What the game remembers: the livery, the statistics line and the best time. A text file of `key=value` lines, written
//! atomically (a file next to it, then a rename) so that a power cut leaves the old one.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::game::PAINTS;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Livery, from 0.
    pub paint: u8,
    /// Show the frame rate and the draw time.
    pub telemetry: bool,
    /// Best race time in milliseconds, 0 for none.
    pub best: u32,
    /// The game is on the external screen of the display kit (the built-in one shows the map).
    pub external: bool,
    /// The owner has seen the picture on the external screen once: the test bands are not shown again.
    pub ext_confirmed: bool,
}

impl Settings {
    /// Reads the text of a settings file. Anything wrong or missing keeps its default.
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "paint" => {
                    if let Ok(v) = value.parse::<u8>() {
                        if v < PAINTS {
                            s.paint = v;
                        }
                    }
                }
                "telemetry" => s.telemetry = value == "1",
                "best_coast" => s.best = value.parse().unwrap_or(0),
                "output" => s.external = value == "external",
                "ext_confirmed" => s.ext_confirmed = value == "1",
                _ => {}
            }
        }
        s
    }

    pub fn render(&self) -> String {
        format!(
            "paint={}\ntelemetry={}\nbest_coast={}\noutput={}\next_confirmed={}\n",
            self.paint,
            u8::from(self.telemetry),
            self.best,
            if self.external { "external" } else { "internal" },
            u8::from(self.ext_confirmed)
        )
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        let mut file = fs::File::create(&tmp)?;
        file.write_all(self.render().as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_round_trips() {
        let s = Settings { paint: 3, telemetry: true, best: 83_450, external: true, ext_confirmed: true };
        assert_eq!(Settings::parse(&s.render()), s);
    }

    #[test]
    fn nonsense_keeps_the_defaults() {
        let s = Settings::parse("paint=99\ntelemetry=maybe\nbest_coast=-4\nunknown=1\nno equal sign\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn a_file_is_written_whole_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/er/settings.ini");
        let s = Settings { paint: 2, telemetry: false, best: 61_230, ..Settings::default() };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        assert!(!path.with_extension("tmp").exists(), "no half-written file is left");
        assert_eq!(Settings::load(&dir.path().join("missing")), Settings::default());
    }
}
