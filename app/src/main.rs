//! Blood Transfusion's window, on Rune. It runs the `transfuse` program, which is written in Blood
//! and does all the work; this only shows what it reports and passes on answers.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod ink;
mod job;
mod state;
#[cfg(test)]
mod tests;
mod view;

use std::sync::Arc;

use rune::{App, AppSpec};

use job::{Offer, Progress};
use state::{Job, Side, Stage, State};

const SIZE: (f32, f32) = (560.0, 470.0);

fn spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some((460.0, 440.0)),
        fonts: &[
            include_bytes!("../fonts/IBMPlexMono-Regular.ttf"),
            include_bytes!("../fonts/IBMPlexMono-Medium.ttf"),
            include_bytes!("../fonts/Anton-Regular.ttf"),
        ],
        families: ("IBM Plex Mono", "IBM Plex Mono"),
        scenes: &[
            ("dragging", |s| s.dragging = true),
            ("receive", |s| s.side = Side::Receive),
            ("code", |s| {
                show(s, Side::Send, |j| {
                    j.stage = Stage::Code { code: "7-crossover-clockwork".into(), what: "holiday.mov (1.2 GB)".into() };
                });
            }),
            ("asking", |s| {
                show(s, Side::Receive, |j| {
                    j.offer = Some(Offer { name: "holiday.mov".into(), folder: false, files: 1, bytes: 1_200_000_000 });
                    j.stage = Stage::Asking("Receive holiday.mov (1.2 GB)?".into());
                });
            }),
            ("moving", |s| {
                show(s, Side::Receive, |j| {
                    j.offer = Some(Offer { name: "holiday.mov".into(), folder: false, files: 1, bytes: 1_200_000_000 });
                    j.progress = Some(Progress { done: 420_000_000, total: 1_200_000_000, speed: 31_000_000 });
                    j.relay = Some(false);
                    j.stage = Stage::Moving;
                });
            }),
            ("saved", |s| {
                show(s, Side::Receive, |j| {
                    j.saved = Some("/home/me/Downloads/holiday.mov".into());
                    j.stage = Stage::Done;
                });
            }),
            ("text", |s| {
                show(s, Side::Receive, |j| {
                    j.text = Some("https://example.com/a/rather/long/link?with=parameters".into());
                    j.stage = Stage::Done;
                });
            }),
            ("failed", |s| {
                show(s, Side::Receive, |j| {
                    j.stage = Stage::Failed(
                        "The connection was lost.\nKept the first 420.0 MB. Have them send it again, then receive in the same folder to continue."
                            .into(),
                    );
                });
            }),
        ],
        ..AppSpec::new("Blood Transfusion", SIZE, || State::new(None), view::view)
    }
}

/// Puts a made-up transfer on screen, for pictures.
fn show(s: &mut State, side: Side, set: impl FnOnce(&mut Job)) {
    let mut job = Job::new(0, None);
    set(&mut job);
    s.side = side;
    *s.job_mut(side) = Some(job);
}

fn main() {
    let app = App::new(spec());
    let handle = app.handle();
    let post = Arc::new(move |side, id, event| handle.update(move |s: &mut State, _| s.report(side, id, event)));
    app.init(move || State::new(Some(post)))
        // Stops whatever is running.
        .on_close(|s, _| (s.sending, s.receiving) = (None, None))
        .run();
}
