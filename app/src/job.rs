//! One run of `transfuse`: starting it, reading what it reports, answering it and stopping it.
//! Everything about the transfer itself, encryption included, happens in that program.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

use serde_json::Value;

/// What to run.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    Files(Vec<PathBuf>),
    Text(String),
    Receive { code: String, folder: PathBuf },
}

/// Something `transfuse --json` reported.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Code { code: String, what: String },
    Offer(Offer),
    Ask(String),
    Connected { relay: bool },
    Progress(Progress),
    Checking,
    Saved(PathBuf),
    Text(String),
    Note(String),
    Failed(String),
    Done,
    /// The program is gone. Always last.
    Ended,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub name: String,
    pub folder: bool,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    /// Bytes per second.
    pub speed: u64,
}

/// Reads one line. `None` for events this version does not know.
pub fn parse(line: &str) -> Option<Event> {
    let v: Value = serde_json::from_str(line).ok()?;
    let text = |name: &str| v[name].as_str().map(str::to_owned);
    let number = |name: &str| v[name].as_u64().unwrap_or(0);
    Some(match v["event"].as_str()? {
        "code" => Event::Code { code: text("code")?, what: text("what")? },
        "offer" => Event::Offer(Offer {
            name: text("name")?,
            folder: v["folder"].as_bool()?,
            files: number("files"),
            bytes: number("bytes"),
        }),
        "ask" => Event::Ask(text("question")?),
        "connected" => Event::Connected { relay: v["relay"].as_bool()? },
        "progress" => {
            Event::Progress(Progress { done: number("done"), total: number("total"), speed: number("speed") })
        }
        "checking" => Event::Checking,
        "saved" => Event::Saved(text("path")?.into()),
        "text" => Event::Text(text("text")?),
        "note" => Event::Note(text("text")?),
        "failed" => Event::Failed(text("text")?),
        "done" => Event::Done,
        _ => return None,
    })
}

/// A running `transfuse`. Dropping it stops the program; a part-finished download stays on disk
/// and continues next time.
pub struct Process {
    child: Child,
    answers: Option<ChildStdin>,
}

impl Process {
    /// Starts `program` and calls `report` from another thread with each event.
    pub fn start(program: &Path, task: &Task, report: impl Fn(Event) + Send + 'static) -> std::io::Result<Process> {
        let mut command = Command::new(program);
        match task {
            Task::Files(paths) => command.args(["send", "--json", "--"]).args(paths),
            // Not as an argument: other users of this computer can see those.
            Task::Text(_) => command.args(["send", "--json", "--text", "-"]),
            Task::Receive { code, folder } => {
                command.args(["receive", "--json", "--output"]).arg(folder).arg("--").arg(code)
            }
        };
        let mut child =
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let mut answers = child.stdin.take();
        if let (Task::Text(text), Some(mut input)) = (task, answers.take_if(|_| matches!(task, Task::Text(_)))) {
            let text = text.clone();
            std::thread::spawn(move || input.write_all(text.as_bytes()));
        }
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Some(event) = parse(&line) {
                        report(event);
                    }
                }
                report(Event::Ended);
            });
        }
        Ok(Process { child, answers })
    }

    pub fn answer(&mut self, yes: bool) {
        if let Some(input) = &mut self.answers {
            // If the program is gone, its last event says why.
            let _ = input.write_all(if yes { b"yes\n" } else { b"no\n" });
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `transfuse` next to this program, or else on the `PATH`.
pub fn find_program() -> PathBuf {
    let name = format!("transfuse{}", std::env::consts::EXE_SUFFIX);
    std::env::var_os("TRANSFUSE").map(PathBuf::from).unwrap_or_else(|| {
        let beside = std::env::current_exe().ok().map(|me| me.with_file_name(&name));
        beside.filter(|p| p.is_file()).unwrap_or_else(|| name.into())
    })
}
