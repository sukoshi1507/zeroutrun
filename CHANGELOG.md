# Changelog

## 0.1.0 - 2026-12-19

- First version: a port in Rust of the Sunset Coast circuit of Sunset Rush (gogoag, MIT).
- Three laps against five rivals, with a tunnel, a viaduct, a boost gauge, contacts between cars and a best time that is
  kept.
- A software 3D renderer on a 16-bit frame of any size (320x170 here; 320x240 is ready for the external screen).
- Title, garage (six liveries, statistics line), lights, pause, results, banners.
- The engine follows the speed; effects for the lights, boost, crash, laps and finish.
- French and English. Keys: P gas, O brake, A/F steer, Space boost, Enter or Esc pause, C, M, R (W/S/D, `;` `.` `,` `/` and the arrows still work).
- External screen of the display kit (key E): the game at 320x240, and the built-in screen as a dash with a map of the circuit.
- Hills: the Sunset Coast has seven crests over 24 m of height (19 % at most), a crest hides the road behind it, the camera follows
  only part of the slope so that the car is seen to climb and to dive. The record of version 0.1.0 (flat circuit) is dropped.
- Four circuits, chosen in the garage, each with its own record: Sunset Coast, Neon Harbor (a night city by the water) and Alpine
  Pass (snow and pines) and Solar Orbit (a banked ring in space: cyan pads push the car for a few seconds, the planet hides the sun
  once a lap), after Sunset Rush.
- Help as a demo (key H): five scenes cut on the bars of the title piece (the logo, the six cars on a turntable, the controls, the
  four circuits with their real maps, the credits), on either screen size.
- Title screen in the demoscene style: copper bars, a logo that bobs and changes colour, a scroller with the keys, twinkling stars.
- Rain on the Neon Harbor, snow on the Alpine Pass, spray from the tyres on the grass, under braking, on the wet road and in a crash.
- Japanese and Simplified Chinese (Noto Sans CJK, read from the system by memory mapping), chosen with F2 or by the system language; the
  choice is kept. Without the font the characters show as boxes and the game still works.
- Music written on the device by the network of ZeroAIComposer: a Synthwave piece for the title, a new piece in a driving style
  (Chiptune, Game, Phonk, Synthwave, Techno, Funk, Rock) for each race, written during the race before.
- `--png`, `--bench`, `--autoplay` and `--icon` for screenshots, timing, soak tests and the icon.
- Package revision rev10: the package description and the Store summaries (French, Japanese, Chinese) now say four circuits, as the game has
  (they said three).
