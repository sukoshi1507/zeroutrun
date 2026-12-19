# Third parties

## Sunset Rush (the game this is a port of)

ZerOutrun is a port, in Rust, of [Sunset Rush](https://github.com/gogoag/sunset_rush) by gogoag (MIT), read at commit
`3288c2726b8201b5887f26135da3833f568fc569` (2026-12-19). All four of its circuits are ported (Sunset Coast, Neon Harbor, Alpine
Pass, Solar Orbit); the first three at its lowest level of road drawing plus the static scenery of its SHADER level. Solar Orbit is ported with its deck, pads and sky (the converted
assets are in `crates/zeroutrun-ui/assets`, made by `tools/convert_orbit_assets.py`). Not ported: the optical effects of the SHADER level (shadows, lens flares, reflections, rain, heat haze); the Xtensa assembly for the
ESP32-S3. The hills of the Sunset Coast are not from the original: they are new.

What comes from it, rewritten in Rust and adapted to a 320x170 screen:

- the rules: the 10 ms step, the speeds, the boost, the steering and drift, the rivals and their lines, the contacts between
  cars, the laps and the timing (`zeroutrun-core`);
- the circuit: its formulas (heading and elevation), the tunnel and the viaduct;
- the picture: the way the road is drawn (3D sections drawn from far to near with flat polygons and a rasteriser in fixed
  point), the chase camera, the sunset backdrop, the car, the road side (cliffs, palms, signs), the HUD and its 5x7 pixel
  font, the palette (`zeroutrun-ui`);
- the sound: the engine wave and its pitch range, the phrases of the effects (`zeroutrun-app`).

The original is under this licence, which applies to what was taken from it:

```
MIT License

Copyright (c) 2026 gogoag

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## The ZeroStack family

`gh0st.rs` (the Gh0st OS shell link), `input.rs` (the keyboard of the CardputerZero) and `screenshot.rs` in
`crates/zeroutrun-app/src` are the files of the other ZeroStack apps (MIT, sukoshi1507), taken from
`ZeroAIComposer/crates/zerostack-platform`.

## Music

`zeroaicomposer-core` ([ZeroAIComposer](https://github.com/sukoshi1507/zeroaicomposer), MIT, sukoshi1507), release 0.9.1, pinned
by commit: its network writes the melodies, its band and its synthesiser play them. The weights of the network were trained
by its author on freely licensed pieces and on the owner's own choice of others, see that project's `THIRD_PARTY.md`.
Nothing from Synthesis (AGPL-3.0) is used.

## External screen

`crates/zeroutrun-ext` (`panel.rs`, `power.rs`, `hardware.rs`) comes from ZeroTivi (MIT, sukoshi1507), which took the panel
initialisation from [ScreenExpansionKit](https://github.com/sukoshi1507/ScreenExpansionKit) (MIT).

## Libraries

png, libc, spidev and gpiocdev (MIT or Apache-2.0). The game needs no font file: its text is drawn with its own 5x7 pixel font.

## Inspiration

The name is a wink to *OutRun* (Sega, 1986). No code, picture, sound or name of that game is used.
