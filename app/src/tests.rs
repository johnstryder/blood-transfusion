use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rune::{App, Env, Runtime, TextEdit};

use crate::job::{Event, Offer, Progress, parse};
use crate::state::{Job, Side, Stage, State};
use crate::{SIZE, spec, view};

/// The window, without a screen.
struct Window {
    rt: Runtime<State>,
    time: f64,
    events: Receiver<(Side, u64, Event)>,
}

impl Window {
    fn open() -> Window {
        Window::sized(SIZE)
    }

    fn sized(size: (f32, f32)) -> Window {
        let (tx, events) = channel();
        let tx = Mutex::new(tx);
        let post = Arc::new(move |side, id, event| {
            let _ = tx.lock().unwrap().send((side, id, event));
        });
        let rt = App::new(spec()).init(move || State::new(Some(post))).headless_runtime(size, Env { system_dark: false, scale: 1.0 });
        let mut w = Window { rt, time: 0.0, events };
        w.draw();
        w
    }

    fn draw(&mut self) {
        self.time += 0.5;
        self.rt.frame(self.time);
    }

    fn change(&mut self, f: impl FnOnce(&mut State)) {
        self.rt.update(|s, _| f(s));
        self.draw();
    }

    fn click(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("no {key} in the window"));
        assert!(x > 0.0 && y > 0.0 && x < SIZE.0 && y < SIZE.1, "{key} is out of view");
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.draw();
    }

    fn shows(&mut self, words: &str) -> bool {
        self.rt.accessibility_tree().nodes.iter().any(|(_, n)| {
            n.label().is_some_and(|l| l.contains(words)) || n.value().is_some_and(|v| v.contains(words))
        })
    }

    /// Takes in what `transfuse` reports until `ready`.
    fn wait(&mut self, side: Side, what: &str, ready: impl Fn(&Job) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !self.rt.state.job(side).is_some_and(&ready) {
            let left = end.saturating_duration_since(Instant::now());
            let Ok((side, id, event)) = self.events.recv_timeout(left) else {
                panic!("no {what}; it is at {:?}", self.rt.state.job(side).map(|j| &j.stage));
            };
            self.change(|s| s.report(side, id, event));
        }
    }
}

#[test]
fn reads_events() {
    let code = parse(r#"{"event":"code","code":"7-a-b","what":"x (1 B)"}"#);
    assert_eq!(code, Some(Event::Code { code: "7-a-b".into(), what: "x (1 B)".into() }));
    let offer = parse(r#"{"event":"offer","name":"é","folder":true,"files":2,"bytes":9}"#);
    assert_eq!(offer, Some(Event::Offer(Offer { name: "é".into(), folder: true, files: 2, bytes: 9 })));
    assert_eq!(parse(r#"{"event":"done"}"#), Some(Event::Done));
    for odd in ["", "nonsense", "[]", r#"{"event":"new"}"#, r#"{"event":"code"}"#, r#"{"event":5}"#] {
        assert_eq!(parse(odd), None, "{odd}");
    }
}

#[test]
fn words_sizes_and_times() {
    assert_eq!(view::size(999), "999 B");
    assert_eq!(view::size(999_999), "1.0 MB");
    assert_eq!(view::progress_line(0, 0, 0), "0 B of 0 B");
    assert_eq!(view::progress_line(1_000_000, 61_000_000, 1_000_000), "1.0 MB of 61.0 MB at 1.0 MB/s, 1 min left");
    assert_eq!(view::progress_line(0, 7_200, 1), "0 B of 7.2 kB at 1 B/s, 2 h 0 min left");
}

#[test]
fn every_scene_fits_the_smallest_window() {
    let size = spec().min_size.unwrap();
    let long = "a rather long name that somebody gave a file ".repeat(5);
    for (name, set) in spec().scenes {
        let mut w = Window::sized(size);
        w.change(set);
        w.change(|s| {
            let Some(job) = s.job_mut(s.side) else { return };
            if let Some(offer) = &mut job.offer {
                offer.name = long.clone();
            }
            if let Some(path) = &mut job.saved {
                *path = Path::new("/").join(&long);
            }
            if let Some(text) = &mut job.text {
                *text = long.repeat(20);
            }
            if let Stage::Code { code, what } = &mut job.stage {
                *code = "123-crossover-clockwork-embezzle-undaunted".into();
                *what = format!("{} (1.2 GB)", &long[..60]);
            }
        });
        let s = &w.rt.state;
        let expected: &[&str] = match s.job(s.side).map(|j| &j.stage) {
            None if s.side == Side::Send => &["drop-zone", "text"],
            None => &["code", "receive", "save-to"],
            Some(Stage::Asking(_)) => &["yes", "no"],
            Some(_) => &["stop"],
        };
        for key in expected {
            let (x, y) = w.rt.find(key).unwrap_or_else(|| panic!("{name}: no {key}"));
            assert!(x > 20.0 && x < size.0 - 20.0 && y < size.1 - 20.0, "{name}: {key} is cut off at {x}, {y}");
        }
    }
}

#[test]
fn a_cancelled_run_cannot_report() {
    let mut w = Window::open();
    w.change(|s| *s.job_mut(Side::Receive) = Some(Job::new(2, None)));
    w.change(|s| s.report(Side::Receive, 1, Event::Done));
    assert_eq!(w.rt.state.receiving.as_ref().unwrap().stage, Stage::Starting);
    w.change(|s| s.report(Side::Receive, 2, Event::Progress(Progress::default())));
    assert_eq!(w.rt.state.receiving.as_ref().unwrap().stage, Stage::Moving);
    w.change(|s| s.report(Side::Receive, 2, Event::Ended));
    assert!(matches!(w.rt.state.receiving.as_ref().unwrap().stage, Stage::Failed(_)), "ending early is a failure");
}

#[test]
fn says_what_to_do_without_the_program() {
    let mut w = Window::open();
    w.change(|s| s.program = "/nowhere/transfuse".into());
    w.rt.drop_files(vec!["a".into()], None);
    w.draw();
    assert!(w.shows("Cannot start /nowhere/transfuse"));
    w.click("stop");
    assert!(w.rt.find("drop-zone").is_some());
}

#[test]
fn dropping_does_not_replace_a_running_transfer() {
    let mut w = Window::open();
    w.change(|s| *s.job_mut(Side::Send) = Some(Job::new(0, None)));
    w.rt.drop_files(vec!["a".into()], None);
    w.draw();
    assert_eq!(w.rt.state.sending.as_ref().unwrap().stage, Stage::Starting);
    assert!(w.shows("Finish or cancel this transfer"));
}

// With the real program

/// A folder with private servers, and a `transfuse` that uses them.
struct Place {
    dir: PathBuf,
    server: Child,
}

impl Place {
    fn new(name: &str) -> Place {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let dir = std::env::temp_dir().join(format!("transfuse-app-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("to")).unwrap();
        let mut server = Command::new(root.join("transfuse-e2e"))
            .args(["serve", "0", "0"])
            .arg(dir.join("journal"))
            .stdout(Stdio::piped())
            .spawn()
            .expect("build ../transfuse-e2e first");
        let mut ports = String::new();
        BufReader::new(server.stdout.take().unwrap()).read_line(&mut ports).unwrap();
        let (mail, relay) = ports.trim().split_once(' ').unwrap();
        let script = format!(
            "#!/bin/sh\nTRANSFUSE_MAILBOX=ws://127.0.0.1:{mail}/v1 TRANSFUSE_RELAY=tcp:127.0.0.1:{relay} exec '{}' \"$@\"\n",
            root.join("transfuse").display()
        );
        std::fs::write(dir.join("transfuse"), script).unwrap();
        assert!(Command::new("chmod").arg("+x").arg(dir.join("transfuse")).status().unwrap().success());
        Place { dir, server }
    }

    fn window(&self) -> Window {
        let mut w = Window::open();
        let (program, folder) = (self.dir.join("transfuse"), self.dir.join("to"));
        w.change(|s| (s.program, s.folder) = (program, folder));
        w
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn code(w: &mut Window) -> String {
    w.wait(Side::Send, "code", |j| matches!(j.stage, Stage::Code { .. }));
    let Stage::Code { code, .. } = &w.rt.state.sending.as_ref().unwrap().stage else { unreachable!() };
    code.clone()
}

fn enter(w: &mut Window, code: &str) {
    w.click("tab-receive");
    w.rt.key(rune::KeyEvent { key: rune::Key::Text(code.into()), mods: Default::default() });
    w.draw();
    w.click("receive");
}

#[test]
#[ignore = "needs ../transfuse and ../transfuse-e2e"]
fn a_file_goes_from_window_to_window() {
    let place = Place::new("file");
    let content: Vec<u8> = (0..3_000_000u32).flat_map(u32::to_le_bytes).collect();
    std::fs::write(place.dir.join("ünï.bin"), &content).unwrap();
    let (mut a, mut b) = (place.window(), place.window());
    a.rt.drop_files(vec![place.dir.join("ünï.bin")], None);
    a.draw();
    let code = code(&mut a);
    assert!(a.shows(&code));
    enter(&mut b, &code);
    b.wait(Side::Receive, "question", |j| matches!(j.stage, Stage::Asking(_)));
    assert!(b.shows("ünï.bin") && b.shows("12.0 MB"));
    b.click("yes");
    b.wait(Side::Receive, "end", Job::over);
    a.wait(Side::Send, "end", Job::over);
    assert_eq!(a.rt.state.sending.as_ref().unwrap().stage, Stage::Done);
    assert!(b.shows("ünï.bin"));
    assert_eq!(b.rt.state.receiving.as_ref().unwrap().saved, Some(place.dir.join("to/ünï.bin")));
    assert!(std::fs::read(place.dir.join("to/ünï.bin")).unwrap() == content);
}

#[test]
#[ignore = "needs ../transfuse and ../transfuse-e2e"]
fn text_arrives_and_a_file_can_be_declined() {
    let place = Place::new("text");
    let (mut a, mut b) = (place.window(), place.window());
    a.change(|s| s.text = TextEdit::new("--it's \"quoted\" & ünï"));
    a.click("send-text");
    let first = code(&mut a);
    enter(&mut b, &first);
    b.wait(Side::Receive, "end", Job::over);
    assert_eq!(b.rt.state.receiving.as_ref().unwrap().text.as_deref(), Some("--it's \"quoted\" & ünï"));
    a.wait(Side::Send, "end", Job::over);
    a.click("stop");
    b.click("stop");

    std::fs::write(place.dir.join("f"), "x").unwrap();
    a.rt.drop_files(vec![place.dir.join("f")], None);
    a.draw();
    let second = code(&mut a);
    enter(&mut b, &second);
    b.wait(Side::Receive, "question", |j| matches!(j.stage, Stage::Asking(_)));
    b.click("no");
    a.wait(Side::Send, "end", Job::over);
    assert!(matches!(a.rt.state.sending.as_ref().unwrap().stage, Stage::Failed(_)));
    assert_eq!(std::fs::read_dir(place.dir.join("to")).unwrap().count(), 0);
}

#[test]
#[ignore = "needs ../transfuse and ../transfuse-e2e"]
fn cancelling_stops_the_program() {
    let place = Place::new("cancel");
    std::fs::write(place.dir.join("f"), "x").unwrap();
    let (mut a, mut b) = (place.window(), place.window());
    a.rt.drop_files(vec![place.dir.join("f")], None);
    a.draw();
    let code = code(&mut a);
    enter(&mut b, &code);
    b.wait(Side::Receive, "question", |j| matches!(j.stage, Stage::Asking(_)));
    a.click("stop");
    assert!(a.rt.find("drop-zone").is_some());
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && a.events.try_iter().all(|(_, _, e)| e != Event::Ended) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(Instant::now() < end, "the program is still running");
}
