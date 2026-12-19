// SPDX-License-Identifier: MIT
//! ZerOutrun: a coastal road race for the CardputerZero.
//!
//!   zeroutrun [--lang fr|en]
//!   zeroutrun --png OUT.png [--scene NAME] [--at SECONDS] [--size WxH] [--lang fr|en] [--view dash|external] [--dist METRES] [--help-at SECONDS [--bpm BPM]] [--course coast|harbor|alpine]
//!   zeroutrun --bench [--size WxH] [--course coast|harbor|alpine]
//!   zeroutrun --autoplay
//!   zeroutrun --icon OUT.png [--small]
//!
//! `--png` renders one picture to a file and exits (no screen, no keyboard). `--bench` times the drawing of a lap.
//! `--autoplay` lets a pilot play, with nobody at the keyboard: a soak test of the loop, and a way to read the frame rate in
//! the log on a device.

mod audio;
mod demo;
mod ext;
mod fb;
#[allow(dead_code)] // the family copy: the same file in every app
mod gh0st;
mod helpdemo;
#[allow(dead_code)] // the family copy: the same file in every app
mod input;
mod keymap;
mod log;
mod music;
mod screenshot;
mod stats;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zeroutrun_core::{Game, Keys, Mode, Settings};
use zeroutrun_ui::{scene, ExtNote, Frame, Info, Lang};

/// The screen of the CardputerZero.
const SCREEN_W: i32 = 320;
const SCREEN_H: i32 = 170;
/// 30 pictures a second, as the original.
const FRAME: Duration = Duration::from_micros(33_333);

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn fail(msg: &str) -> ! {
    eprintln!("zeroutrun: {msg}");
    std::process::exit(1)
}

/// `--size WxH`: both between 1 and 2048 (a bigger picture is not a screen of ours, and its size would overflow).
fn size(args: &[String]) -> (i32, i32) {
    let Some(text) = arg_value(args, "--size") else { return (SCREEN_W, SCREEN_H) };
    let parsed = text.split_once('x').and_then(|(w, h)| Some((w.parse::<i32>().ok()?, h.parse::<i32>().ok()?)));
    match parsed {
        Some((w, h)) if (1..=2048).contains(&w) && (1..=2048).contains(&h) => (w, h),
        _ => fail("--size wants WIDTHxHEIGHT, each between 1 and 2048"),
    }
}

fn base_dir(var: &str, home_sub: &str) -> Option<PathBuf> {
    let base = std::env::var_os(var).filter(|d| !d.is_empty()).map(PathBuf::from);
    base.or_else(|| std::env::var_os("HOME").filter(|d| !d.is_empty()).map(|h| Path::new(&h).join(home_sub)))
}

fn settings_path() -> Option<PathBuf> {
    base_dir("XDG_CONFIG_HOME", ".config").map(|b| b.join("zeroutrun/settings.ini"))
}

fn log_path() -> Option<PathBuf> {
    base_dir("XDG_DATA_HOME", ".local/share").map(|b| b.join("zeroutrun/zeroutrun.log"))
}

/// Times the drawing of a lap on this machine: the scene, the conversion to bytes, nothing else.
fn bench(w: i32, h: i32, course: zeroutrun_core::Course) {
    let mut game = Game::new(Settings { course, ..Settings::default() });
    game.tick(10, Keys(Keys::START));
    game.tick(10, Keys::NONE);
    let mut frame = Frame::new(w, h);
    let mut bytes = Vec::new();
    let (mut draw, mut convert, mut worst, mut n) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, 0u32);
    // 4 s of lights, then a lap and a half, a picture every 33 ms of game time
    for step in 0..(4000 + 40_000) / 33 {
        for _ in 0..3 {
            let keys = zeroutrun_core::pilot::keys(&game);
            game.tick(11, keys);
        }
        let at = Instant::now();
        scene::render(&mut frame, &game, Info::default());
        let drew = at.elapsed();
        let at = Instant::now();
        frame.write_le(&mut bytes);
        convert += at.elapsed();
        if step > 130 {
            draw += drew;
            worst = worst.max(drew);
            n += 1;
        }
    }
    println!(
        "{} {w}x{h}: draw {:?} on average, {:?} at worst over {n} pictures; to bytes {:?}",
        course.name(),
        draw / n,
        worst,
        convert / (44_000 / 33)
    );
    println!("budget at 30 pictures a second: {FRAME:?}");
}

/// The icon of the launcher and the Store: the title backdrop (sky, road, car), drawn at 130x130 and doubled to 260x260 so
/// that the pixels stay square. A placeholder until the family logo is drawn.
fn icon(out: &Path, small: bool) {
    let game = demo::scene("title", 2.0, Settings::default()).unwrap_or_else(|| fail("no title scene"));
    if small {
        // the 100x100 of the launcher, drawn as it is
        let mut frame = Frame::new(100, 100);
        scene::render_world(&mut frame, &game);
        return screenshot::write_png(out, &frame.to_rgba(), 100, 100).unwrap_or_else(|e| fail(&e));
    }
    let mut frame = Frame::new(130, 130);
    scene::render_world(&mut frame, &game);
    let rgba = frame.to_rgba();
    let mut big = Vec::with_capacity(rgba.len() * 4);
    for row in rgba.chunks(130 * 4) {
        let doubled: Vec<u8> = row.chunks(4).flat_map(|p| [p, p].concat()).collect();
        big.extend_from_slice(&doubled);
        big.extend_from_slice(&doubled);
    }
    screenshot::write_png(out, &big, 260, 260).unwrap_or_else(|e| fail(&e));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let lang = Lang::from_code(&arg_value(&args, "--lang").unwrap_or_else(|| std::env::var("LANG").unwrap_or_default()));
    if args.iter().any(|a| a == "--bench") {
        let (w, h) = size(&args);
        let course =
            zeroutrun_core::COURSES.into_iter().find(|c| Some(c.id()) == arg_value(&args, "--course").as_deref()).unwrap_or_default();
        return bench(w, h, course);
    }
    if let Some(out) = arg_value(&args, "--icon") {
        return icon(Path::new(&out), args.iter().any(|a| a == "--small"));
    }
    if let Some(out) = arg_value(&args, "--png") {
        let name = arg_value(&args, "--scene").unwrap_or_else(|| "race".into());
        let course =
            zeroutrun_core::COURSES.into_iter().find(|c| Some(c.id()) == arg_value(&args, "--course").as_deref()).unwrap_or_default();
        let at = arg_value(&args, "--at").and_then(|s| s.parse().ok()).unwrap_or(match name.as_str() {
            "staging" => 1.2,
            "title" => 2.0,
            _ => 10.0,
        });
        let settings = Settings { best: [83_450; zeroutrun_core::COURSES.len()], course, ..Settings::default() };
        let mut game =
            demo::scene(&name, at, settings).unwrap_or_else(|| fail(&format!("unknown scene {name}: {}", demo::SCENES.join(", "))));
        // `--dist METRES` puts the car at a place of the circuit (with its speed kept), to look at a crest or a dip
        if let Some(d) = arg_value(&args, "--dist").and_then(|s| s.parse::<f32>().ok()) {
            game.race.dist = d;
            game.race.side = 0.0;
            if game.race.speed < 30.0 {
                game.race.speed = 50.0;
            }
        }
        let (w, h) = size(&args);
        let mut frame = Frame::new(w, h);
        // `--help-at SECONDS` draws the help demo at that time of the music (`--bpm` sets its tempo, 120 by default)
        let help = arg_value(&args, "--help-at").and_then(|t| t.parse().ok()).map(|t| zeroutrun_ui::HelpAt {
            t,
            bpm: arg_value(&args, "--bpm").and_then(|b| b.parse().ok()).unwrap_or(helpdemo::DEFAULT_BPM),
        });
        let info = Info { lang, fps: 30, draw_us: 4200, help, ..Info::default() };
        match arg_value(&args, "--view").as_deref() {
            // the built-in screen while the game is on the external one
            Some("dash") => scene::render_dash(&mut frame, &game, info),
            // the game as the external screen gets it (use with --size 320x240)
            Some("external") => scene::render(&mut frame, &game, Info { external: true, ..info }),
            _ => scene::render(&mut frame, &game, info),
        }
        screenshot::write_png(Path::new(&out), &frame.to_rgba(), w as u32, h as u32).unwrap_or_else(|e| fail(&e));
        return;
    }
    run(lang, arg_value(&args, "--lang").is_some(), args.iter().any(|a| a == "--autoplay"));
}

/// The keys of the pilot of `--autoplay`: it starts every race and drives it.
fn autoplay_keys(game: &Game) -> Keys {
    match game.race.mode {
        // a press, then a release, then a press again
        Mode::Title | Mode::Results if (game.race.clock / 100).is_multiple_of(2) => Keys(Keys::START),
        Mode::Racing => zeroutrun_core::pilot::keys(game).with(Keys::BOOST),
        _ => Keys::NONE,
    }
}

/// A seed for the music: from the system, else from the clock.
fn random_seed() -> u64 {
    use std::io::Read;
    let mut b = [0u8; 8];
    match std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)) {
        Ok(()) => u64::from_ne_bytes(b),
        Err(_) => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64),
    }
}

/// What the built-in screen says about the external one.
fn note_of(ext: &ext::Ext, now: Instant) -> ExtNote {
    match ext.phase() {
        ext::Phase::Starting => ExtNote::Starting,
        ext::Phase::Confirming => ExtNote::Ask(ext.confirm_left(now).unwrap_or(0)),
        _ => match ext.notice() {
            Some(ext::Notice::Unavailable) => ExtNote::Unavailable,
            Some(ext::Notice::Busy) => ExtNote::Busy,
            Some(ext::Notice::Lost) => ExtNote::Lost,
            Some(ext::Notice::Back) => ExtNote::Back,
            None => ExtNote::None,
        },
    }
}

/// How often the dash of the built-in screen is redrawn while the game is on the external one: the bus is shared.
const DASH_EVERY: Duration = Duration::from_millis(100);

fn run(system_lang: Lang, lang_forced: bool, autoplay: bool) {
    let mut log = log::Log::open(log_path());
    gh0st::catch_signals();
    // before anything that starts a program: the link's descriptor must not be inherited
    let mut shell = gh0st::Shell::new(Instant::now());
    // `ZEROUTRUN_FB_FILE` stands a plain file in for the framebuffer: how the loop is tried on a PC.
    let mut screen = match std::env::var_os("ZEROUTRUN_FB_FILE") {
        Some(path) => fb::Framebuffer::on(Path::new(&path), SCREEN_W as usize * 2, SCREEN_W as usize),
        None => fb::Framebuffer::open(SCREEN_W as usize, SCREEN_H as usize),
    }
    .unwrap_or_else(|e| fail(&e));
    let mut keypads = input::Keypad::discover();
    if keypads.is_empty() {
        log.line("no keyboard found in /dev/input (the screen still works)");
    }
    let settings_file = settings_path();
    let settings = settings_file.as_deref().map(Settings::load).unwrap_or_default();
    // `--lang` wins, then the language chosen with F2 and saved, then the system's
    let mut lang = match (&settings.lang, lang_forced) {
        (Some(code), false) => Lang::from_code(code),
        _ => system_lang,
    };
    log.line(&format!(
        "zeroutrun {} lang={lang:?} best={} output={} ext_confirmed={}",
        env!("CARGO_PKG_VERSION"),
        settings.best_here(),
        if settings.external { "external" } else { "internal" },
        settings.ext_confirmed
    ));
    let connect: Box<dyn ext::Connect> = match std::env::var_os("ZEROUTRUN_EXT_FILE") {
        Some(path) => Box::new(ext::FileConnect(PathBuf::from(path))),
        None => Box::new(ext::DirectConnect),
    };
    let mut external = ext::Ext::new(connect, settings.ext_confirmed, Instant::now());
    if settings.external {
        external.start(Instant::now());
    }
    let mut game = Game::new(settings);
    let mut frame = Frame::new(SCREEN_W, SCREEN_H);
    let mut big = Frame::new(zeroutrun_ext::W as i32, zeroutrun_ext::H as i32);
    let mut bytes = Vec::new();
    let mut keys = keymap::Input::default();
    let mut jukebox = music::Jukebox::start(random_seed());
    let mut help = helpdemo::HelpDemo::default();
    let mut last_loop = Instant::now();
    let mut sound = audio::Output::with_error_file(log_path().map(|p| p.with_file_name("player.err")));
    let mut stats = stats::Stats::default();
    let mut router = ();
    audio::prewarm();

    let start = Instant::now();
    let (mut last_tick, mut next_frame, mut next_dash) = (start, start, start);
    let (mut dirty, mut quit) = (true, false);
    let mut last_phase = external.phase();
    // the first picture has been drawn (a screenshot before that would be black)
    let mut drawn = false;
    // settings to write; a write that fails is tried again every 5 s, so that a new best time is not lost to one bad moment
    let mut save_pending = false;
    let mut save_retry_at = start;
    let mut save_failed = false;
    let mut fb_error_logged: Option<Instant> = None;
    let mut reported = (0u32, 0u32);
    while !quit && !gh0st::quit_requested() {
        let now = Instant::now();
        // a long stall (the shell froze the app) is not replayed by the demo
        let dt = now.duration_since(last_loop).as_secs_f32().min(0.25);
        last_loop = now;
        if !shell.behind {
            help.tick(dt);
        }
        match shell.follow(now, &mut keypads, &mut router, input::Keypad::discover) {
            Some(gh0st::Change::Pause) => {
                sound.silence();
                keys = keymap::Input::default();
            }
            Some(gh0st::Change::Resume) => {
                screen.invalidate();
                last_tick = now;
                next_frame = now;
                next_dash = now;
                dirty = true;
            }
            None => {}
        }
        for kp in &mut keypads {
            for ev in kp.poll() {
                dirty = true;
                // F2: the next language (English, French, Japanese, Chinese), kept for the next start
                if ev.pressed && ev.key == input::Key::F2 {
                    lang = lang.next();
                    game.settings.lang = Some(lang.code().to_owned());
                    save_pending = true;
                    log.line(&format!("language: {}", lang.code()));
                    continue;
                }
                if ev.pressed && ev.key == input::Key::PrintScreen {
                    // what the player sees: the game on the external screen, else the built-in one (which then shows the dash)
                    let pic = if external.is_on() { &big } else { &frame };
                    if drawn {
                        match screenshot::save("zeroutrun", &pic.to_rgba(), pic.w as u32, pic.h as u32) {
                            Ok(path) => log.line(&format!("screenshot {}", path.display())),
                            Err(e) => log.line(&format!("screenshot: {e}")),
                        }
                    } else {
                        log.line("screenshot: nothing is drawn yet");
                    }
                }
                // the question about the external screen takes the keys until it is answered
                if external.phase() == ext::Phase::Confirming {
                    // a key that was down before the question and is let go now must not stay down for the game
                    keys.on_event_through(ev, true);
                    if ev.pressed {
                        match ev.key {
                            input::Key::Enter => external.answer(true, now),
                            input::Key::Esc => external.answer(false, now),
                            _ => {}
                        }
                    }
                    continue;
                }
                // the help demo takes the keys while it is open: it closes, skips scenes, and lets the sound be muted
                if help.is_open() {
                    keys.on_event_through(ev, true);
                    if ev.pressed {
                        match ev.key {
                            input::Key::Esc | input::Key::Enter | input::Key::Help | input::Key::Char('h' | 'H') => help.close(),
                            input::Key::Left | input::Key::Char('a' | 'A' | ',') => help.jump(-1, jukebox.title_track()),
                            input::Key::Right | input::Key::Char('f' | 'F' | '/') => help.jump(1, jukebox.title_track()),
                            input::Key::Char('m' | 'M') => keys.on_event(ev),
                            _ => {}
                        }
                    }
                    continue;
                }
                if ev.pressed && matches!(ev.key, input::Key::Help | input::Key::Char('h' | 'H')) && helpdemo::may_open(game.race.mode) {
                    help.open(jukebox.title_track());
                    continue;
                }
                if ev.pressed && matches!(ev.key, input::Key::Char('e' | 'E')) {
                    external.toggle(now);
                    continue;
                }
                if ev.pressed && ev.key == input::Key::Esc && game.race.mode == Mode::Title {
                    quit = true;
                }
                keys.on_event(ev);
            }
        }
        if external.tick(now) || external.phase() != last_phase {
            dirty = true;
        }
        if external.phase() != last_phase {
            log.line(&format!("external screen: {:?} -> {:?} {:?}", last_phase, external.phase(), external.notice()));
            last_phase = external.phase();
            next_dash = now;
            // what the user said and what happened is kept for the next start
            let (on, confirmed) = (external.phase() == ext::Phase::On, external.confirmed());
            let wanted = match external.phase() {
                ext::Phase::Starting => game.settings.external,
                _ => on,
            };
            if game.settings.external != wanted || game.settings.ext_confirmed != confirmed {
                game.settings.external = wanted;
                game.settings.ext_confirmed = confirmed;
                save_pending = true;
            }
        }
        if save_pending && now >= save_retry_at {
            match settings_file.as_deref().map(|path| game.settings.save(path)) {
                Some(Err(e)) => {
                    if !save_failed {
                        log.line(&format!("cannot save the settings (trying again every 5 s): {e}"));
                    }
                    save_failed = true;
                    save_retry_at = now + Duration::from_secs(5);
                }
                _ => {
                    save_pending = false;
                    save_failed = false;
                }
            }
        }
        if !shell.behind {
            let ms = u32::try_from(now.duration_since(last_tick).as_millis()).unwrap_or(u32::MAX);
            if ms >= 1 {
                last_tick += Duration::from_millis(u64::from(ms));
                let held = keys.take();
                game.tick(ms, if autoplay { autoplay_keys(&game) } else { held });
                let cues = game.take_cues();
                let r = &game.race;
                let racing = r.mode == Mode::Racing;
                let drive = audio::Drive {
                    speed01: r.speed / zeroutrun_core::race::TOP_SPEED,
                    racing,
                    muted: r.muted,
                    boost: r.boost,
                    grass: racing && r.side.abs() > 1.0,
                };
                sound.update(now, &cues, drive, jukebox.track_for(game.race.mode, help.is_open()));
                save_pending |= game.take_save();
            }
            // the picture stands still in the pause and on the results: draw it when something happened, else now and then
            let slow = matches!(game.race.mode, Mode::Paused | Mode::Results) && !help.is_open();
            let on_ext = external.is_on();
            let info = Info {
                lang,
                fps: stats.fps,
                draw_us: stats.mean_draw_us,
                external: on_ext,
                ext: note_of(&external, now),
                help: help.at(jukebox.title_track()),
            };
            if now >= next_frame || dirty {
                let at = Instant::now();
                if on_ext {
                    // the game, at the size of the panel, without the gauges and without a note: the question is on the other screen
                    scene::render(&mut big, &game, Info { ext: ExtNote::None, ..info });
                    big.write_be(&mut bytes);
                    let drew = at.elapsed();
                    external.present(&bytes, now);
                    stats.frame(drew, Duration::ZERO, 0);
                } else {
                    scene::render(&mut frame, &game, info);
                    let drew = at.elapsed();
                    let at = Instant::now();
                    let rows = screen.present(&frame).unwrap_or_else(|e| {
                        // a screen that keeps failing would fill the log at 30 lines a second
                        if fb_error_logged.is_none_or(|at| now.duration_since(at) >= Duration::from_secs(10)) {
                            log.line(&format!("framebuffer: {e}"));
                            fb_error_logged = Some(now);
                        }
                        0
                    });
                    stats.frame(drew, at.elapsed(), rows);
                }
                drawn = true;
                next_frame = if slow { now + Duration::from_millis(250) } else { (next_frame + FRAME).max(now + FRAME / 2) };
                if now.duration_since(next_frame) > FRAME * 2 {
                    next_frame = now + FRAME;
                }
            }
            if on_ext && (now >= next_dash || dirty) {
                scene::render_dash(&mut frame, &game, info);
                let _ = screen.present(&frame);
                next_dash = now + DASH_EVERY;
            }
            dirty = false;
            shell.link.awake(game.race.mode == Mode::Racing || help.is_open());
        }
        for note in jukebox.take_notes().into_iter().chain(sound.take_notes()) {
            log.line(&note);
        }
        if let Some(mut line) = stats.report(Instant::now(), game.race.mode) {
            if external.is_on() {
                line.push_str(&format!(" | external: {} sent, {} dropped", external.sent - reported.0, external.dropped - reported.1));
                reported = (external.sent, external.dropped);
            }
            log.line(&line);
        }
        let fds: Vec<_> = keypads.iter().map(input::Keypad::fd).chain(shell.link.fd()).chain(external.wake_fd()).collect();
        let mut due = next_frame;
        if external.is_on() {
            due = due.min(next_dash);
        }
        let mut wait = due.saturating_duration_since(Instant::now());
        if let Some(d) = external.deadline(Instant::now()) {
            wait = wait.min(d + Duration::from_millis(1));
        }
        gh0st::wait(&fds, if shell.behind { gh0st::BEHIND_STEP } else { wait });
    }
    external.shutdown();
    drop(sound); // no player left behind
                 // leave a black screen rather than the last picture
    frame.clear(0);
    let _ = screen.present(&frame);
    log.line("bye");
}
