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
- `--png`, `--bench`, `--autoplay` and `--icon` for screenshots, timing, soak tests and the icon.
