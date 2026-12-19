# ZerOutrun - working notes (created 2026-12-19)

A port in Rust of four circuits of Sunset Rush (gogoag, MIT, https://github.com/gogoag/sunset_rush) for the
CardputerZero. Read `../NOTES-2026-12-19.md` first (platform, family conventions), and `../ECRAN-EXTERNE-2026-12-19.md` for
the external screen. The name is a wink to Sega's OutRun: no code, picture, sound or name of that game is used.

## Layout

- `crates/zeroutrun-core`: `course` (the three circuits: tunnels, viaducts, ids), `track` (a circuit and its formulas, per course), `race` (state and one 10 ms step), `contact` (cars touching),
  `game` (modes, the fixed clock, garage, cues), `settings` (the file), `keys`, `pilot` (a driver for tests, demos, benchmarks).
- `crates/zeroutrun-ui`: `title` (the title overlay, demoscene style, by an agent), `effects` (rain, snow, tyre spray, by an agent), `help` (the help demo: five scenes on the bars of the title piece, written by an agent), `frame` (RGB565 frame and the fixed-point triangle rasteriser), `gfx` (3D faces, near-plane clip),
  `pose` (chase camera, road sections), `sky`, `road` (tarmac, rails, viaduct, tunnel, cliffs, palms), `car`, `hud` (title,
  garage, HUD, pause, results), `dash` (built-in screen in external mode: map, instruments), `text` (5x7 font, French and English), `scene` (one picture).
- `crates/zeroutrun-ext`: the external panel (`panel`, `power`, `hardware` copied from ZeroTivi; 5 s cool-down of the 5 V rail).
- `crates/zeroutrun-app`: `main` (loop), `fb`, `input`/`gh0st` (family copies, do not edit), `keymap`, `audio`, `stats`, `log`,
  `demo` (deterministic scenes), `screenshot`, `music` (the jukebox: a thread writes the pieces), `helpdemo` (state of the help: clock, scene jumps, music slaved to it), `ext` (switch to the external screen: worker thread, confirmation, one picture in flight).

## Commands

```sh
cargo test --release
cargo fmt --all && cargo clippy --all-targets --locked -- -D warnings
packaging/check-version.sh               # Cargo.toml, app-builder.json and CHANGELOG.md agree
packaging/build-deb.sh                   # dist/ZerOutrun_<version>_rev1_arm64.deb
cargo run --release -p zeroutrun-app -- --png out.png --scene race --lang fr    # no device
cargo run --release -p zeroutrun-app -- --bench --size 320x240
```

Soak test of the real loop on a PC, with a plain file for the framebuffer:
`touch /tmp/fb; ZEROUTRUN_FB_FILE=/tmp/fb XDG_DATA_HOME=/tmp/d zeroutrun --autoplay`, then read `/tmp/d/zeroutrun/zeroutrun.log`.

## Rules

- **Never commit the device's network address**, a password or personal data. Ask the user for the address.
- An app must be started by the launcher (install the `.deb`): from `ssh` it shares the screen and the keyboard with Gh0st OS.
- Check a display change **on the device with the user looking**, and write down what they saw. A green test proves nothing
  about the panel.
- Publishing (`czdev publish`, tags, releases, `git push`) only on the user's explicit decision.
- Credit Sunset Rush in `THIRD_PARTY.md` (its MIT licence text is there: keep it).

## Design decisions

- **Fixed 10 ms step** (as the original); a stall longer than 240 ms is dropped, not replayed (SIGSTOP by the shell).
- **The renderer knows no screen size.** The lens scales with the width (the field of view stays that of the 240x135 original),
  the picture is anchored at the bottom, the HUD hangs on the edges. 320x240 (external screen) is tested; see below.
- **Only the rows that changed** go to the framebuffer. The panel is on a SPI bus.
- **Own 5x7 font** for Latin text (capitals, no accents); Japanese and Chinese go through `cjk.rs` (Noto Sans CJK Regular, memory-mapped
  by `ab_glyph`, glyph cache, 9 px). Four languages since 2026-12-19 (F2 cycles, saved as `lang=`). Without the font file the CJK
  characters are boxes: `fonts-noto-cjk` is only Recommended by the package.
- **Sound** is a thread writing blocks 60 ms ahead of the clock to `pw-cat` (else `aplay`), as in ZeroFlipper. The engine is
  synthesised from the speed; the effects are the original's phrases. The player is started when there is something to hear.
- Level of detail: only the lowest (the original's LITE) is ported. The original's HIGH, RAY FX and SHADER levels need a
  colour-mask post-processing of the whole frame; they are not ported.

## State (2026-12-19)

- Written and tested on a PC: 93 tests, `clippy -D warnings`, `fmt`. Drawing a picture takes ~0.2 ms on a PC (budget 33 ms).
  The real loop was run with a file as framebuffer: 30 pictures a second, 1 to 2 % CPU, exits in 12 ms on SIGTERM, no
  player left behind.
- Run on the device (rev1 to rev4): the built-in screen, the keyboard, the sound (`pacat`, since rev3), 30 fps at 7 % CPU.
  The owner has asked for the layout A/F steer, O brake, P gas (done in rev3).

## Hills and circuits (2026-12-19)

- The Sunset Coast has new hills (`track::elevation`): found by a search over sums of three sines (7 crests, 24 m, 19 % at most,
  maximising the road hidden behind a crest). `pose::CAMERA_FOLLOWS_SLOPE` = 0.42 (the original follows ~0.76): the car is seen to
  climb and dive. The record file has `circuits=2`: times written without it (flat coast, 0.1.0) are dropped. **Judge on the device.**
- `Course` {Coast, Harbor, Alpine}: heading and elevation per course in `track.rs`, tunnels and viaducts in `course.rs`, one record
  per course (`best_<id>`), first line of the garage. Backdrops in `sky.rs` (`draw`, `draw_harbor`, `draw_alpine`); the road and its
  scenery per course in `road.rs` (+ `road_harbor.rs`, `road_alpine.rs`), written by an agent from the original C++ (SHADER
  geometry without optical effects). Solar Orbit (banked ring in space, pads, eclipse) is ported: rules in `orbit.rs`/`race.rs`, picture in `road_orbit.rs`, `sky_orbit.rs`, banked camera in `pose.rs` (2026-12-19). No pad texts on the HUD; the boost gauge shows the push.
- `--course coast|harbor|alpine` and `--dist METRES` for `--png`; `--course` for `--bench`. `/tmp/baseline-coast/check.sh` (made on
  2026-12-19, not in the repo) compared the coast byte for byte before and after the work on the other circuits.

## External screen (2026-12-19)

- Key **E**; settings `output=external|internal` and `ext_confirmed`. The game is rendered at 320x240 with `Info.external` (no
  gauges on the road, blind-spot arrows kept); the built-in screen shows `dash` at 10 Hz (the SPI bus is shared).
- Direct mode only (no service, no socket): the sandbox leaves SPI, GPIO and the 5 V file to the user's groups.
- Tested on a PC with `ZEROUTRUN_EXT_FILE=<file>` (a file in place of the panel) and `ZEROUTRUN_MIN_OFF_MS=0`: 30 pictures a
  second, none dropped.
- **Tried on the device by the owner, 2026-12-19 (rev4, with the kit plugged in): "ça fonctionne".** Log over a race and the
  results: 30.0 fps, draw 1.4 ms, `external: 150 sent, 0 to 1 dropped` every 5 s; the results screen goes to 4 fps on purpose.
  Not said: whether the confirmation question was seen the first time (`ext_confirmed=1` is saved, so it was answered yes), how
  smooth it looked, the dash at 10 Hz. Not tried: quitting with Esc held 3 s (SIGTERM) with the panel on, a quick E E E, the
  kit unplugged, ScreenExpansionKit running at the same time.

## Music (owner, 2026-12-19)

The owner's network is that of ZeroAIComposer (`zeroaicomposer-core`, MIT, git, pinned `rev` ff0edd9 = v0.9.1). The copy in
`/home/sukoshi/Documents/githubsuko/Synthesis-src/composer` is inside Synthesis, **which is AGPL-3.0**: never copy code from the
rest of Synthesis. `music.rs`: a thread of low priority writes the pieces (`song::compose` then `synth::render`, 22050 Hz like
our mixer); the title has a fixed Synthwave piece, each race a random style of `RACE_STYLES` written during the race before.
`audio.rs` mixes the piece (gain 5/10, fade 0.2 s) with the engine and the effects. On a PC a piece takes 0.3 s; **the time on the
CM0 is in the log** (`music: Synthwave written in N s`). Not done: a key for music alone, a style chosen by the player.

## Helpers (owner, 2026-12-19)

- Agents (the `subagent` tool, type `general`) did the backdrops of the harbour and the pass, the road of both, and the help demo.
  Rule: **always check their work** (fmt, clippy `-D warnings`, tests, look at the pictures, byte-for-byte check of the coast with
  `/tmp/baseline-coast/check.sh` while it exists). Give each a file of its own, so that two agents never edit one file.
- For the next agents the owner wants the model **DeepSeek V4.1 Flash, provider "Onion (Tor)"**: pass `onion/opencode/deepseek-v4.1-flash-free`
  as the `model` (it is in `~/.config/opencode/opencode.json`, a local proxy on 127.0.0.1:8787). ZeroTivi's notes say an agent on a
  model via Tor once produced nothing in 14 minutes: short precise instructions, and take the task back if it does not move.

## Video for the Store (owner, 2026-12-19)

- `IMG_2887.MOV` at the root is the owner's phone video (30 s, the device with the external screen). **It carries GPS coordinates and
  the phone model: never publish it, never commit it** (`*.MOV` is git-ignored). The clean copy for the publication is
  `dist/ZerOutrun_demo.mp4` (git-ignored too): H.264 + AAC, 1080x1920, 9.8 MB (under the 10 MB of a GitHub comment), no metadata
  but the encoder. Made with: `ffmpeg -i IMG_2887.MOV -map 0:v:0 -map 0:a:0 -map_metadata -1 -map_chapters -1 -c:v libx264 -preset slow
  -crf 27 -pix_fmt yuv420p -vf "scale='min(1080,iw)':-2" -c:a aac -b:a 96k -movflags +faststart dist/ZerOutrun_demo.mp4`.
  The first Store release is reviewed by a human who wants this video in the pull request; publishing is the owner's decision.

## Review (2026-12-19)

`REVIEW.md`: independent review by an agent (15 findings), with the state of each. The P1 (5 V rail left on when the app is killed
while closing the panel) is fixed in code but **not tried on the panel**: try quitting with Esc held 3 s with the external screen on.

## To do (agreed with the owner)

1. Tried on the device: built-in screen and external screen (above). Left to try: SIGTERM with the panel on, the sound level.
2. Garage: the owner would like the choices without Fn (letters already work: A/F value, O/P row; arrows need Fn).
3. Help demo (key H): written, to be tried on the device. The demoscene look of the title and the HUD (copper bars, scroller) could
   go further than the help.
4. Music: tried by the owner on the device ("rien à redire", no slowdown; a piece takes ~3 s to write on the CM0).
5. More: the other circuits, the HIGH level of detail, Japanese and Chinese, the family logo, Store submission.
