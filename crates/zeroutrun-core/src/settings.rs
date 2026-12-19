// SPDX-License-Identifier: MIT
//! What the game remembers: the livery, the statistics line and the best time. A text file of `key=value` lines, written
//! atomically (a file next to it, then a rename) so that a power cut leaves the old one.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::course::{Course, COURSES};
use crate::game::PAINTS;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Livery, from 0.
    pub paint: u8,
    /// Show the frame rate and the draw time.
    pub telemetry: bool,
    /// The circuit.
    pub course: Course,
    /// Best race time of each circuit in milliseconds, 0 for none.
    pub best: [u32; COURSES.len()],
    /// The language chosen with F2 (`en`, `fr`, `ja`, `zh`); none: the system's.
    pub lang: Option<String>,
    /// The game is on the external screen of the display kit (the built-in one shows the map).
    pub external: bool,
    /// The owner has seen the picture on the external screen once: the test bands are not shown again.
    pub ext_confirmed: bool,
}

impl Settings {
    /// The best time of the circuit that is chosen.
    pub fn best_here(&self) -> u32 {
        self.best[self.course.index()]
    }

    /// Reads the text of a settings file. Anything wrong or missing keeps its default.
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        // the times of a file without `circuits=2` were made on the flat Sunset Coast of version 0.1.0: they are not kept
        let hills = text.lines().any(|l| l.trim() == "circuits=2");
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
                "course" => {
                    if let Some(c) = COURSES.iter().find(|c| c.id() == value) {
                        s.course = *c;
                    }
                }
                key if hills && key.starts_with("best_") => {
                    if let Some(c) = COURSES.iter().find(|c| c.id() == &key["best_".len()..]) {
                        s.best[c.index()] = value.parse().unwrap_or(0);
                    }
                }
                "lang" => s.lang = ["en", "fr", "ja", "zh"].into_iter().find(|l| *l == value).map(str::to_owned),
                "output" => s.external = value == "external",
                "ext_confirmed" => s.ext_confirmed = value == "1",
                _ => {}
            }
        }
        s
    }

    pub fn render(&self) -> String {
        let mut out = format!(
            "circuits=2\npaint={}\ntelemetry={}\ncourse={}\nlang={}\noutput={}\next_confirmed={}\n",
            self.paint,
            u8::from(self.telemetry),
            self.course.id(),
            self.lang.as_deref().unwrap_or(""),
            if self.external { "external" } else { "internal" },
            u8::from(self.ext_confirmed)
        );
        for c in COURSES {
            out.push_str(&format!("best_{}={}\n", c.id(), self.best[c.index()]));
        }
        out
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
        let s = Settings {
            paint: 3,
            telemetry: true,
            lang: Some("ja".into()),
            course: Course::Alpine,
            best: [83_450, 0, 91_000, 70_000],
            external: true,
            ext_confirmed: true,
        };
        assert_eq!(Settings::parse(&s.render()), s);
    }

    #[test]
    fn the_language_is_kept_only_if_it_is_one_we_have() {
        assert_eq!(Settings::parse("lang=zh\n").lang.as_deref(), Some("zh"));
        assert_eq!(Settings::parse("lang=klingon\n").lang, None);
        assert_eq!(Settings::parse("lang=\n").lang, None, "empty: the system's");
        assert_eq!(Settings::parse(&Settings::default().render()).lang, None);
    }

    #[test]
    fn the_times_of_the_flat_coast_are_dropped() {
        let old = "paint=1\nbest_coast=61990\noutput=external\n";
        let s = Settings::parse(old);
        assert_eq!((s.paint, s.best, s.external), (1, [0, 0, 0, 0], true), "everything else is kept");
        assert_eq!(Settings::parse(&format!("circuits=2\n{old}")).best, [61_990, 0, 0, 0]);
    }

    #[test]
    fn nonsense_keeps_the_defaults() {
        let s =
            Settings::parse("circuits=2\npaint=99\ntelemetry=maybe\nbest_coast=-4\ncourse=mars\nbest_mars=5\nunknown=1\nno equal sign\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn a_file_is_written_whole_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/er/settings.ini");
        let s = Settings { paint: 2, telemetry: false, best: [61_230, 0, 0, 0], ..Settings::default() };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        assert!(!path.with_extension("tmp").exists(), "no half-written file is left");
        assert_eq!(Settings::load(&dir.path().join("missing")), Settings::default());
    }
}
