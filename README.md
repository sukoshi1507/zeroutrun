# ZerOutrun

A road race for the M5Stack CardputerZero: three laps against five rivals on one of four circuits (the Sunset Coast with its
hills, the Neon Harbor by night, the Alpine Pass in the snow, the Solar Orbit, a banked ring in space with boost pads), through tunnels and over viaducts. A port in Rust of [Sunset Rush](https://github.com/gogoag/sunset_rush) by gogoag
(MIT); the name is a wink to Sega's *OutRun*.

*En français :* une course arcade au coucher du soleil. **P** gaz, **O** frein, **A/F** direction, **Espace** turbo,
**H** aide en démo, **Échap** ou **Entrée** pause, **C** garage, **M** son, **R** recommencer.

![title](screenshot/title-en.png) ![race](screenshot/race-en.png) ![tunnel](screenshot/tunnel-fr.png)

## Keys

| Key | Does |
|---|---|
| P (or W, `;`, ↑) | gas |
| O (or S, `.`, ↓) | brake |
| A (or `,`, ←) / F (or D, `/`, →) | steer |
| Space | boost (gas down; the gauge empties and refills) |
| Enter | start a race; pause and resume during one |
| Esc | pause; then back to the title; then quit |
| C | garage (circuit, livery, statistics line) |
| H (or Fn+H) | the help, shown as a demo (from the title, the garage, the pause or the results): Esc, Enter or H closes it, A / F skip a scene |
| F2 | language: English, French, Japanese, Chinese (kept; Japanese and Chinese need the package fonts-noto-cjk) |
| E | external screen of the display kit on / off (see below) |
| M | sound on / off |
| R | restart the race |
| Print screen | saves `~/Pictures/Screenshots` |

Leaving the road (the white and pink kerbs) costs speed; hitting a rail or a car costs more. The best time of the circuit is
kept in `~/.config/zeroutrun/settings.ini`.

## Music

The music is not recorded: a small neural network (that of ZeroAIComposer) writes a piece on the device. The title has its own
Synthwave piece; each race has a new one, in a style that drives, written while you drive the one before. M turns all sound off.

## External screen

With the display kit on the EXT header, **E** puts the game on the external screen (320x240, the road without the gauges) and
turns the built-in one into a dash: the circuit seen from above with the six cars, place, lap, time, speed and the boost gauge.
The first time, test bands are shown on the external screen and the built-in one asks whether you see them (Enter yes, Esc no,
10 s without an answer is a no). The choice is kept. Any failure falls back to the built-in screen with a message. Do not run
ScreenExpansionKit's mirror at the same time.

## Build

    cargo test --release
    cargo clippy --all-targets --locked -- -D warnings
    packaging/build-deb.sh            # dist/ZerOutrun_<version>_rev1_arm64.deb

The package needs the `aarch64-unknown-linux-gnu` Rust target and `aarch64-linux-gnu-gcc`.

## Tools

    zeroutrun --png out.png --scene race --lang fr [--size 320x240] [--at SECONDS]
                                   # scenes: title garage staging race boost paused results tunnel
    zeroutrun --bench [--size WxH] # time of drawing a lap and a half, on this machine
    zeroutrun --autoplay           # a pilot plays; the log says how fast it ran
    zeroutrun --icon out.png [--small]

The app writes `~/.local/share/zeroutrun/zeroutrun.log` (truncated at each start): every 5 seconds the pictures per second, the
time to draw one and to send it to the screen.

## How it is made

- `zeroutrun-core`: the rules, no drawing and no device (track, race, rivals, contacts, settings). Tested on a PC.
- `zeroutrun-ui`: a software renderer on a 16-bit frame of any size (flat polygons from far to near, fixed-point rasteriser).
- `zeroutrun-app`: framebuffer (only the rows that changed), keyboard, Gh0st OS link, sound, main loop at 30 pictures a
  second.

Credits and licences: [THIRD_PARTY.md](THIRD_PARTY.md).
