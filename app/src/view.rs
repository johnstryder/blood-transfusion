use std::path::Path;
use std::sync::LazyLock;

use rune::{Color, Cursor, Cx, Cycle, El, FileDialogOptions, LiveRegion, TextStyle, Tx, col, el, row, spacer, text};
use rune_kit_core::{Kit, PaletteSeed, TextInput};

use crate::ink::{self, blood, bar, grey, ground, panel, red, stamp, white};
use crate::job::Offer;
use crate::state::{Job, Side, Stage, State};

/// Colours for the parts of Rune's kit used here: the text fields.
static KIT: LazyLock<Kit> =
    LazyLock::new(|| Kit::from_palette(PaletteSeed { bg: ground(), fg: white(), accent: red() }));

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    let body = match (s.job(s.side), s.side) {
        (Some(job), side) => transfer(job, side),
        (None, Side::Send) => send(s),
        (None, Side::Receive) => receive(s),
    };
    let mut page = col().w_full().h_full().px(32.0).pt(26.0).pb(28.0).gap(22.0).fill(ground())
        .child(name(s.job(s.side)))
        .child(row().gap(20.0).child(tab(s, Side::Send)).child(tab(s, Side::Receive)));
    if let Some(problem) = &s.problem {
        page = page.child(line(problem, red()).key("problem").live_region(LiveRegion::Polite));
    }
    page.child(body.key("body"))
        .on_drop_files(|s: &mut State, files, _| {
            s.dragging = false;
            s.send_files(files);
        })
        .on_drop_hover(|s: &mut State, over, _| {
            s.dragging = over;
            if over {
                s.side = Side::Send;
            }
        })
}

/// The drop beside the name fills up as a transfer goes along.
fn name(job: Option<&Job>) -> El {
    let part = match job.map(|j| (&j.stage, j.progress)) {
        Some((Stage::Moving, Some(p))) if p.total > 0 => p.done as f32 / p.total as f32,
        Some((Stage::Moving | Stage::Starting | Stage::Code { .. } | Stage::Asking(_), _)) => 0.0,
        _ => 1.0,
    };
    row()
        .items_center()
        .gap(10.0)
        .child(ink::drop(part).size(23.0, 32.0))
        .child(text("BLOOD TRANSFUSION").font(ink::poster(31.0)).color(blood()).role("heading"))
}

fn tab(s: &State, side: Side) -> El {
    let chosen = s.side == side;
    let (key, label) = if side == Side::Send { ("tab-send", "Send") } else { ("tab-receive", "Receive") };
    pressable(col().gap(5.0), key, label, move |s, tx| {
        s.side = side;
        if side == Side::Receive {
            tx.focus("code", false);
        }
    })
        .role("tab")
        .a11y_selected(chosen)
        .child(text(label.to_uppercase()).font(ink::CAPS).color(if chosen { white() } else { grey() }))
        .child(ink::underline(chosen))
}

// Before a transfer

fn send(s: &State) -> El {
    let stripes = if s.dragging { blood().alpha(0.75) } else { white().alpha(0.045) };
    let mut zone =
        ink::hatched(col().key("drop-zone").w_full().grow(1.0).fill(panel()), stripes).justify_end().padding(20.0).gap(6.0);
    zone = if s.dragging {
        zone.child(row().child(stamp("Let go to send")))
    } else {
        zone.child(title_line("Drop files or folders here")).child(
            row()
                .gap(20.0)
                .child(link("choose-files", "Choose files", |_, tx| choose_files(tx)))
                .child(link("choose-folder", "Choose a folder", |_, tx| choose_folder(tx))),
        )
    };
    let field = TextInput::new(&s.text)
        .label("Text to send")
        .placeholder("or type a link or some text")
        .on_edit(|s: &mut State| &mut s.text)
        .on_submit(|s: &mut State, _| s.send_text());
    let ready = !s.text.text.trim().is_empty();
    col().w_full().grow(1.0).gap(10.0).child(zone).child(entry(field, "text", ink::TEXT, action("send-text", "Send", ready, |s, _| s.send_text())))
}

fn receive(s: &State) -> El {
    let field = TextInput::new(&s.code)
        .label("Code")
        .placeholder("7-crossover-clockwork")
        .on_edit(|s: &mut State| &mut s.code)
        .on_submit(|s: &mut State, _| s.receive());
    let ready = !s.code.text.trim().is_empty();
    col()
        .w_full()
        .grow(1.0)
        .gap(14.0)
        .child(title_line("What is the code?"))
        .child(entry(field, "code", ink::NAME, action("receive", "Receive", ready, |s, _| s.receive())))
        .child(line("The sender has it on their screen. You see what they are sending before you accept it.", grey()))
        .child(spacer())
        .child(
            row()
                .w_full()
                .gap(16.0)
                .items_baseline()
                .child(line(format!("Saves to {}", short(&s.folder)), grey()).shrink())
                .child(link("save-to", "Change", choose_destination)),
        )
}

/// A field with its button at the end, on one panel.
fn entry(field: TextInput, key: &'static str, style: TextStyle, press: El) -> El {
    row()
        .w_full()
        .items_center()
        .gap(12.0)
        .pl(8.0)
        .pr(12.0)
        .py(10.0)
        .fill(panel())
        .child(field.plain().text_style(style).height(style.line_height + 6.0).width(None).build(&KIT).key(key).grow(1.0))
        .child(press)
}

// During and after one

fn transfer(job: &Job, side: Side) -> El {
    let page = col().w_full().grow(1.0).gap(14.0);
    let foot = row().w_full().gap(20.0).items_center();
    match &job.stage {
        Stage::Starting | Stage::Checking => {
            let words = match (&job.stage, side, &job.offer) {
                (Stage::Checking, Side::Send, _) => "Waiting for them to check it",
                (Stage::Checking, ..) => "Checking",
                (_, Side::Receive, None) => "Looking for the sender",
                _ => "Connecting",
            };
            let note = job.note.as_ref().filter(|_| job.stage == Stage::Starting);
            page.child(row().items_center().gap(10.0).child(title_line(words)).child(cursor()))
                .children(note.map(|n| line(n, grey()).key("note")))
                .child(spacer())
                .child(foot.child(cancel(side)))
        }
        Stage::Code { code, what } => page
            .child(row().w_full().gap(10.0).items_center().child(stamp("Ready")).child(text(what).font(ink::TEXT).color(white()).truncate().shrink()))
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(16.0)
                    .px(18.0)
                    .py(18.0)
                    .fill(panel())
                    .child(text(code).key("the-code").font(ink::CODE).color(white()).selectable(true).wrap_anywhere().grow(1.0))
                    .child(copy("copy-code", job.copied, side, code)),
            )
            .child(line("They type it under Receive, or after \"transfuse receive\" in a terminal. It works once.", grey()))
            .child(spacer())
            .child(foot.child(row().gap(10.0).items_center().child(line("Waiting for them. Keep this open", grey())).child(cursor())).child(spacer()).child(cancel(side))),
        Stage::Asking(question) => {
            let page = match &job.offer {
                Some(offer) => page
                    .child(row().child(stamp("Incoming")))
                    .child(title_line(&offer.name).font(ink::HERO))
                    .child(line(describe(offer), grey())),
                None => page.child(title_line(question)),
            };
            let (no, yes) = if job.offer.is_some() { ("Decline", "Save it") } else { ("No", "Yes") };
            page.child(spacer()).child(
                foot.child(action("yes", yes, true, move |s, _| s.answer(side, true)))
                    .child(quiet("no", no, move |s, _| s.answer(side, false))),
            )
        }
        Stage::Moving => {
            let at = job.progress.unwrap_or_default();
            let part = if at.total > 0 { at.done as f32 / at.total as f32 } else { 0.0 };
            let what = job.offer.as_ref().map_or(if side == Side::Send { "Sending" } else { "Receiving" }, |o| &o.name);
            let percent = (part * 100.0).floor() as u32;
            let how = match job.relay {
                Some(true) => "Through the relay",
                Some(false) => "Directly between the two computers",
                None => "",
            };
            page.child(title_line(what))
                .child(text(format!("{percent}%")).key("percent").font(ink::poster(68.0)).color(white()))
                .child(bar(part).key("bar").role("progressbar").label(format!("{percent}%")))
                .child(line(progress_line(at.done, at.total, at.speed), white()).key("progress-line"))
                .child(spacer())
                .child(foot.child(line(how, grey())).child(spacer()).child(cancel(side)))
        }
        Stage::Done => {
            let page = if let Some(words) = &job.text {
                page.child(row().child(stamp("Received"))).child(
                    row()
                        .w_full()
                        .gap(16.0)
                        .items_baseline()
                        .padding(18.0)
                        .fill(panel())
                        .child(text(words).key("received-text").font(ink::TEXT).color(white()).selectable(true).wrap_anywhere().max_lines(7).grow(1.0))
                        .child(copy("copy-text", job.copied, side, words)),
                )
            } else if let Some(path) = &job.saved {
                let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                page.child(row().child(stamp("Saved"))).child(title_line(name).font(ink::HERO)).child(line("The checksum matches what was sent.", grey()))
            } else {
                page.child(row().child(stamp("Sent"))).child(title_line("They have it").font(ink::HERO)).child(line("Their checksum matches yours.", grey()))
            };
            let mut foot = foot.child(action("stop", "Done", true, move |s, _| s.clear(side)));
            if let Some(path) = job.saved.clone() {
                foot = foot.child(link("reveal", "Show in folder", move |s, tx| s.reveal(&path, tx)));
            }
            page.child(spacer()).child(foot)
        }
        Stage::Failed(why) => {
            // The first line says what happened, the rest what to do.
            let (what, then) = why.split_once('\n').unwrap_or((why, ""));
            page.child(row().child(stamp("Stopped")))
                .child(text(what).key("failure").font(ink::TEXT).color(white()).wrap_anywhere().live_region(LiveRegion::Assertive))
                .children((!then.is_empty()).then(|| line(then, grey())))
                .child(spacer())
                .child(foot.child(action("stop", "Back", true, move |s, _| s.clear(side))))
        }
    }
}

// Pieces

fn title_line(words: impl AsRef<str>) -> El {
    text(words.as_ref()).key("title").font(ink::NAME).color(white()).wrap_anywhere().max_lines(2).live_region(LiveRegion::Polite)
}

fn line(words: impl AsRef<str>, color: Color) -> El {
    text(words.as_ref()).font(ink::TEXT).color(color).wrap_anywhere()
}

/// A block that blinks while something is awaited.
fn cursor() -> El {
    const BLINK: Cycle = Cycle { period: 1.1, phase: 0.0, stops: &[(0.0, 1.0), (0.5, 1.0), (0.51, 0.0), (0.99, 0.0), (1.0, 1.0)], still: 1.0, fps: 8.0 };
    el().size(9.0, 18.0).fill(blood()).cycle(BLINK)
}

fn pressable(e: El, key: &'static str, label: &'static str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    e.key(key).role("button").label(label).focusable(true).focus_ring(1.5, 4.0, white()).cursor(Cursor::Pointer).on_press(press)
}

/// The main thing to do: black on ink. Only outlined while there is nothing to do it to.
fn action(key: &'static str, label: &'static str, ready: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let words = text(label.to_uppercase()).font(ink::CAPS);
    let e = pressable(row().px(14.0).py(7.0), key, label, press).disabled(!ready);
    if ready { ink::inked(e, blood(), label.len() as u32).hover(white().alpha(0.14)).child(words.color(ground())) } else { e.child(words.color(grey())) }
}

fn link(key: &'static str, label: &'static str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    pressable(row().py(4.0), key, label, press).hover(white().alpha(0.06)).child(text(label).font(ink::TEXT).color(red()))
}

fn quiet(key: &'static str, label: &'static str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    pressable(row().py(4.0), key, label, press).hover(white().alpha(0.06)).child(text(label).font(ink::TEXT).color(grey()))
}

fn cancel(side: Side) -> El {
    quiet("stop", "Cancel", move |s, _| s.clear(side))
}

fn copy(key: &'static str, copied: bool, side: Side, words: &str) -> El {
    let words = words.to_owned();
    let label = if copied { "Copied" } else { "Copy" };
    let press = move |s: &mut State, tx: &mut Tx| {
        tx.copy(words.clone());
        if let Some(job) = s.job_mut(side) {
            job.copied = true;
        }
    };
    if copied { quiet(key, label, press) } else { link(key, label, press) }
}

// Dialogs

fn choose_files(tx: &mut Tx) {
    let options = FileDialogOptions { title: "Choose files to send".into(), ..Default::default() };
    tx.open_files(options, |s: &mut State, picked, _| match picked {
        Ok(files) => s.send_files(&files.unwrap_or_default()),
        Err(e) => s.problem = Some(format!("Cannot open the file chooser: {e}. You can drop files on the window.")),
    });
}

fn choose_folder(tx: &mut Tx) {
    let options = FileDialogOptions { title: "Choose a folder to send".into(), ..Default::default() };
    tx.open_folder(options, |s: &mut State, picked, _| match picked {
        Ok(folder) => s.send_files(&folder.into_iter().collect::<Vec<_>>()),
        Err(e) => s.problem = Some(format!("Cannot open the folder chooser: {e}. You can drop a folder on the window.")),
    });
}

fn choose_destination(s: &mut State, tx: &mut Tx) {
    let options =
        FileDialogOptions { title: "Choose where to save".into(), directory: Some(s.folder.clone()), ..Default::default() };
    tx.open_folder(options, |s: &mut State, picked, _| match picked {
        Ok(Some(folder)) => s.folder = folder,
        Ok(None) => {}
        Err(e) => s.problem = Some(format!("Cannot open the folder chooser: {e}")),
    });
}

// Wording

pub fn size(bytes: u64) -> String {
    let mut n = bytes as f64;
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    for unit in ["kB", "MB", "GB", "TB"] {
        n /= 1000.0;
        if n < 999.95 {
            return format!("{n:.1} {unit}");
        }
    }
    format!("{:.1} PB", n / 1000.0)
}

fn describe(o: &Offer) -> String {
    match (o.folder, o.files) {
        (false, _) => size(o.bytes),
        (true, 1) => format!("Folder with 1 file, {}", size(o.bytes)),
        (true, n) => format!("Folder with {n} files, {}", size(o.bytes)),
    }
}

pub fn progress_line(done: u64, total: u64, speed: u64) -> String {
    let mut line = format!("{} of {}", size(done), size(total));
    if speed > 0 {
        let left = total.saturating_sub(done).div_ceil(speed);
        let time = match left {
            0..60 => format!("{left} s"),
            60..3600 => format!("{} min", left.div_ceil(60)),
            _ => format!("{} h {} min", left / 3600, left % 3600 / 60),
        };
        line += &format!(" at {}/s, {time} left", size(speed));
    }
    line
}

/// `path` with the home folder as `~`.
fn short(path: &Path) -> String {
    match std::env::home_dir().and_then(|h| path.strip_prefix(h).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "your home folder".into(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}
