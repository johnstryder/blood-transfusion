//! What the window knows, and how it changes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rune::{TextEdit, Tx};

use crate::job::{self, Event, Offer, Process, Progress, Task};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Send,
    Receive,
}

/// How far a transfer has come.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Starting,
    /// Sending: the other side can type this code now.
    Code { code: String, what: String },
    /// Waiting for a yes or no.
    Asking(String),
    Moving,
    Checking,
    Done,
    Failed(String),
}

pub struct Job {
    pub stage: Stage,
    pub offer: Option<Offer>,
    pub progress: Option<Progress>,
    pub relay: Option<bool>,
    pub note: Option<String>,
    pub saved: Option<PathBuf>,
    pub text: Option<String>,
    /// The code or text is on the clipboard.
    pub copied: bool,
    /// Tells this run's events from those of a cancelled one.
    id: u64,
    process: Option<Process>,
}

impl Job {
    pub fn new(id: u64, process: Option<Process>) -> Job {
        Job {
            stage: Stage::Starting,
            offer: None,
            progress: None,
            relay: None,
            note: None,
            saved: None,
            text: None,
            copied: false,
            id,
            process,
        }
    }

    pub fn over(&self) -> bool {
        matches!(self.stage, Stage::Done | Stage::Failed(_))
    }

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Code { code, what } => self.stage = Stage::Code { code, what },
            Event::Offer(offer) => self.offer = Some(offer),
            Event::Ask(question) => self.stage = Stage::Asking(question),
            Event::Connected { relay } => {
                self.relay = Some(relay);
                self.stage = Stage::Moving;
            }
            Event::Progress(p) => {
                self.progress = Some(p);
                self.stage = Stage::Moving;
            }
            Event::Checking => self.stage = Stage::Checking,
            Event::Saved(path) => self.saved = Some(path),
            Event::Text(text) => self.text = Some(text),
            Event::Note(text) => self.note = Some(text),
            Event::Failed(text) => self.stage = Stage::Failed(text),
            Event::Done => self.stage = Stage::Done,
            Event::Ended => {
                if !self.over() {
                    self.stage = Stage::Failed("transfuse stopped unexpectedly.".into());
                }
                self.process = None;
            }
        }
    }

    fn answer(&mut self, yes: bool) {
        if let Some(p) = &mut self.process {
            p.answer(yes);
        }
        self.stage = Stage::Starting;
    }
}

/// Takes events from the reading threads to the window.
pub type Post = Arc<dyn Fn(Side, u64, Event) + Send + Sync>;

#[derive(Default)]
pub struct State {
    pub side: Side,
    pub sending: Option<Job>,
    pub receiving: Option<Job>,
    pub text: TextEdit,
    pub code: TextEdit,
    /// Where received things go.
    pub folder: PathBuf,
    /// Files are being dragged over the window.
    pub dragging: bool,
    /// Something outside a transfer went wrong, such as a dialog that did not open.
    pub problem: Option<String>,
    post: Option<Post>,
    pub program: PathBuf,
    runs: u64,
}

impl State {
    pub fn new(post: Option<Post>) -> State {
        State { folder: downloads(), program: job::find_program(), post, ..State::default() }
    }

    pub fn job(&self, side: Side) -> Option<&Job> {
        match side {
            Side::Send => self.sending.as_ref(),
            Side::Receive => self.receiving.as_ref(),
        }
    }

    pub fn job_mut(&mut self, side: Side) -> &mut Option<Job> {
        match side {
            Side::Send => &mut self.sending,
            Side::Receive => &mut self.receiving,
        }
    }

    fn start(&mut self, task: Task) {
        let side = if matches!(task, Task::Receive { .. }) { Side::Receive } else { Side::Send };
        self.problem = None;
        self.side = side;
        self.runs += 1;
        let id = self.runs;
        let post = self.post.clone();
        let started = Process::start(&self.program, &task, move |event| {
            if let Some(post) = &post {
                post(side, id, event);
            }
        });
        let job = match started {
            Ok(process) => Job::new(id, Some(process)),
            Err(e) => {
                let mut job = Job::new(id, None);
                let program = self.program.display();
                job.stage = Stage::Failed(format!("Cannot start {program}: {e}. Put it in the same folder as this app."));
                job
            }
        };
        *self.job_mut(side) = Some(job);
    }

    /// Takes in what run `id` reported, unless it was cancelled since.
    pub fn report(&mut self, side: Side, id: u64, event: Event) {
        if let Some(job) = self.job_mut(side).as_mut().filter(|j| j.id == id) {
            job.apply(event);
        }
    }

    pub fn send_files(&mut self, files: &[PathBuf]) {
        if files.is_empty() {
            return;
        }
        // Never replace a transfer that is under way.
        if self.sending.as_ref().is_some_and(|j| !j.over()) {
            self.side = Side::Send;
            self.problem = Some("Finish or cancel this transfer before sending something else.".into());
            return;
        }
        self.start(Task::Files(files.to_vec()));
    }

    pub fn send_text(&mut self) {
        let text = self.text.text.to_string();
        if !text.trim().is_empty() {
            self.text = TextEdit::default();
            self.start(Task::Text(text));
        }
    }

    pub fn receive(&mut self) {
        let code = self.code.text.trim().to_string();
        if !code.is_empty() {
            self.start(Task::Receive { code, folder: self.folder.clone() });
        }
    }

    pub fn answer(&mut self, side: Side, yes: bool) {
        if let Some(job) = self.job_mut(side) {
            job.answer(yes);
        }
    }

    /// Stops the transfer if it is running, and goes back to the start.
    pub fn clear(&mut self, side: Side) {
        let failed = self.job(side).is_some_and(|j| matches!(j.stage, Stage::Failed(_)));
        *self.job_mut(side) = None;
        self.problem = None;
        // After a failure the code may only need correcting.
        if side == Side::Receive && !failed {
            self.code = TextEdit::default();
        }
    }

    pub fn reveal(&mut self, path: &Path, tx: &mut Tx) {
        self.problem = tx.reveal_path(path).err().map(|e| format!("Cannot show it: {e}"));
    }
}

/// The downloads folder, or the home folder without one.
fn downloads() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_else(|| ".".into());
    let there = home.join("Downloads");
    if there.is_dir() { there } else { home }
}
