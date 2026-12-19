// SPDX-License-Identifier: MIT
//! The circuits. Each has its own line on the map, its hills, its tunnels and its viaducts; the picture (sky, tarmac, scenery) is
//! chosen from the course in `zeroutrun-ui`. The circuits are those of Sunset Rush (MIT, gogoag), except that the hills of the
//! Sunset Coast are new (see `track.rs`). Solar Orbit, the fourth, banks its road in space and has boost pads (`orbit.rs`).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Course {
    #[default]
    Coast,
    Harbor,
    Alpine,
    Orbit,
}

pub const COURSES: [Course; 4] = [Course::Coast, Course::Harbor, Course::Alpine, Course::Orbit];

impl Course {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Self {
        COURSES[i % COURSES.len()]
    }

    /// The word in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Self::Coast => "coast",
            Self::Harbor => "harbor",
            Self::Alpine => "alpine",
            Self::Orbit => "orbit",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Coast => "SUNSET COAST",
            Self::Harbor => "NEON HARBOR",
            Self::Alpine => "ALPINE PASS",
            Self::Orbit => "SOLAR ORBIT",
        }
    }

    /// The deck is banked and has boost pads.
    pub fn is_orbit(self) -> bool {
        self == Self::Orbit
    }

    /// The tunnels: the section numbers they cover.
    pub fn tunnel(self, i: usize) -> bool {
        match self {
            Self::Coast => (100..125).contains(&i),
            Self::Harbor => (66..80).contains(&i) || (182..198).contains(&i),
            Self::Alpine => (41..61).contains(&i) || (146..164).contains(&i),
            // a ring in space: no rock to tunnel through, no water to bridge
            Self::Orbit => false,
        }
    }

    /// Where a section is from the start of the viaduct that carries it, in sections (negative before it).
    pub fn bridge_offset(self, i: usize) -> i32 {
        let i = i as i32;
        match self {
            Self::Coast => (i & 127) - 40,
            Self::Harbor => ((i + 110) & 127) - 4,
            Self::Alpine => i - 88,
            Self::Orbit => -1000,
        }
    }

    /// The viaducts: 32 sections each.
    pub fn bridge(self, i: usize) -> bool {
        (0..32).contains(&self.bridge_offset(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tunnels_and_the_viaducts_are_where_the_scenery_expects_them() {
        let c = Course::Coast;
        assert!(!c.tunnel(99) && c.tunnel(100) && c.tunnel(124) && !c.tunnel(125));
        assert!(!c.bridge(39) && c.bridge(40) && c.bridge(71) && !c.bridge(72));
        assert!(c.bridge(40 + 128) && !c.bridge(72 + 128));
        assert!(Course::Harbor.tunnel(66) && Course::Harbor.tunnel(197) && !Course::Harbor.tunnel(80));
        assert!(Course::Alpine.tunnel(41) && Course::Alpine.tunnel(163) && !Course::Alpine.tunnel(61));
        // the alpine viaduct is only once a lap, the harbour's twice
        assert_eq!((0..256).filter(|&i| Course::Alpine.bridge(i)).count(), 32);
        assert_eq!((0..256).filter(|&i| Course::Harbor.bridge(i)).count(), 64);
        assert_eq!((0..256).filter(|&i| Course::Coast.bridge(i)).count(), 64);
    }

    #[test]
    fn the_orbit_has_neither_tunnel_nor_viaduct_and_is_the_only_banked_one() {
        assert!((0..256).all(|i| !Course::Orbit.tunnel(i) && !Course::Orbit.bridge(i)));
        assert_eq!(COURSES.iter().filter(|c| c.is_orbit()).count(), 1);
    }

    #[test]
    fn a_tunnel_never_lies_under_a_viaduct() {
        for c in COURSES {
            for i in 0..256 {
                assert!(!(c.tunnel(i) && c.bridge(i)), "{c:?} section {i}");
            }
        }
    }

    #[test]
    fn indices_ids_and_names_are_distinct_and_round_trip() {
        for (i, c) in COURSES.iter().enumerate() {
            assert_eq!(Course::from_index(i), *c);
            assert_eq!(c.index(), i);
        }
        assert_eq!(Course::from_index(COURSES.len()), Course::Coast, "wraps");
        let mut ids: Vec<_> = COURSES.iter().map(|c| c.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), COURSES.len());
        assert!(COURSES.iter().all(|c| c.name().chars().all(|ch| ch.is_ascii_uppercase() || ch == ' ')));
    }
}
