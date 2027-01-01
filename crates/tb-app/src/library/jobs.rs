//! Runs a screen's jobs off the window's thread, so that the window never waits for a tool.
//! Changes run in order on one thread. Each list has a thread of its own, so that none waits for
//! another or holds up a change, and the answers of one list come in the order it was asked for.
//! The only part of the library with threads.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{
    Cancel, Limits, McpAction, McpAdapter, NewMcpServer, PluginAdapter, PluginError, Tool, agent,
    skills::{self, SkillPlace, skill_places},
};

use super::skills::stage;
use super::state::scope_in;
use super::{Change, Job, Update};
use crate::platform;

/// The longest that closing waits for a stopped job to end.
pub const STOP_WAIT: Duration = Duration::from_secs(1);
/// What a stopped change answers.
pub(super) const CANCELLED: &str = "Cancelled. The change may be partly made.";

thread_local! {
    static OF_APP: Changes = Changes::default();
}

/// Allows one change at a time among all who hold a clone (BR-plug-16).
#[derive(Debug, Clone, Default)]
pub struct Changes(Arc<AtomicBool>);

impl Changes {
    /// The app's. Every window and screen is driven from the one UI thread, so what that thread
    /// holds, the whole app holds.
    pub fn of_app() -> Self {
        OF_APP.with(Clone::clone)
    }

    /// `None` while another change holds the permit.
    pub fn take(&self) -> Option<Permit> {
        let free = !self.0.swap(true, Ordering::Relaxed);
        free.then(|| Permit(Arc::clone(&self.0)))
    }
}

/// Leave to make a change. Dropping it gives it back.
#[derive(Debug)]
pub struct Permit(Arc<AtomicBool>);

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

type Plugins = Vec<Box<dyn PluginAdapter>>;
type Mcp = Vec<Box<dyn McpAdapter>>;

/// The tools of this computer, or stand-ins for them. A cancelled adapter stays cancelled, so
/// new ones are made to go on.
#[derive(Clone)]
pub struct Tools {
    pub plugins: Arc<dyn Fn() -> Plugins + Send + Sync>,
    /// Takes the folder of the view, for the servers saved in it.
    pub mcp: Arc<dyn Fn(Option<PathBuf>) -> Mcp + Send + Sync>,
    /// The agents installed here, in the table's order (BR-agent-02).
    pub agents: Arc<dyn Fn() -> Vec<Tool> + Send + Sync>,
    /// The folders skills are kept in.
    pub skills: Arc<dyn Fn() -> Vec<SkillPlace> + Send + Sync>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            plugins: Arc::new(tb_plugins::installed),
            mcp: Arc::new(tb_plugins::installed_mcp),
            agents: Arc::new(|| tb_plugins::installed_agents(&tb_plugins::search_dirs())),
            skills: Arc::new(|| {
                let agents = tb_plugins::installed_agents(&tb_plugins::search_dirs());
                platform::home().map_or_else(Vec::new, |home| skill_places(&home, &agents))
            }),
        }
    }
}

#[derive(Default)]
struct Stopped {
    asked: bool,
    ended: bool,
    cancels: Vec<Cancel>,
}

/// Stops the jobs handed over with it, also those whose adapters are not made yet.
#[derive(Clone, Default)]
struct Stop(Arc<Mutex<Stopped>>);

impl Stop {
    fn lock(&self) -> std::sync::MutexGuard<'_, Stopped> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, cancel: Cancel) {
        let mut inner = self.lock();
        if inner.ended {
            cancel.end();
        } else if inner.asked {
            cancel.cancel();
        }
        inner.cancels.push(cancel);
    }

    fn stop(&self) {
        let mut inner = self.lock();
        inner.asked = true;
        inner.cancels.iter().for_each(Cancel::cancel);
    }

    fn asked(&self) -> bool {
        let inner = self.lock();
        inner.asked || inner.ended
    }

    /// Stops for good, the list that confirms a change included.
    fn end(&self) {
        let mut inner = self.lock();
        inner.ended = true;
        inner.cancels.iter().for_each(Cancel::end);
    }
}

/// A job, what stops it, and a change's permit.
type Work = (Job, Stop, Option<Permit>);
/// An answer, and the id of the thread it comes from.
type Answer = (u64, Update);
/// The id of the thread of the changes.
const CHANGES: u64 = 0;

/// The jobs of one thread.
struct Lane {
    id: u64,
    /// `None` once no more is to run.
    send: Option<Sender<Work>>,
    /// One for the jobs before each cancel; the last is for the jobs to come.
    stops: Vec<Stop>,
}

impl Lane {
    fn new(
        id: u64,
        tools: Tools,
        folder: Option<PathBuf>,
        answer: Sender<Answer>,
        wake: Arc<Mutex<dyn Fn() + Send>>,
    ) -> io::Result<Self> {
        let (send, jobs) = mpsc::channel();
        thread::Builder::new()
            .name("plugins".into())
            .spawn(move || {
                let wake = || wake.lock().unwrap_or_else(PoisonError::into_inner)();
                let answer = |update| answer.send((id, update)).is_ok();
                work(&tools, folder.as_deref(), &jobs, &answer, &wake);
            })?;
        Ok(Self {
            id,
            send: Some(send),
            stops: vec![Stop::default()],
        })
    }

    fn push(&self, job: Job, permit: Option<Permit>) {
        if let (Some(send), Some(stop)) = (&self.send, self.stops.last()) {
            // Fails only if the thread is gone, and then nothing answers.
            let _ = send.send((job, stop.clone(), permit));
        }
    }

    /// Stops what runs and waits here.
    fn cancel(&mut self) {
        self.stops.iter().for_each(Stop::stop);
        self.stops.push(Stop::default());
    }

    fn close(&mut self) {
        self.send = None;
        self.stops.iter().for_each(Stop::end);
    }
}

pub struct Runner {
    tools: Tools,
    folder: Option<PathBuf>,
    /// One caller at a time: `wake` need not be safe to call from two threads.
    wake: Arc<Mutex<dyn Fn() + Send>>,
    /// `None` once no more is to run.
    answer: Option<Sender<Answer>>,
    changes: Lane,
    /// One for each list that was asked for, made then, and dropped when a change outdates it.
    reads: Vec<(Job, Lane)>,
    /// The id of the last thread made.
    last: u64,
    got: Receiver<Answer>,
    finished: bool,
}

impl Runner {
    /// `folder` is the view's. `wake` is called from a thread after each answer.
    pub fn new(
        tools: Tools,
        folder: Option<PathBuf>,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (answer, got) = mpsc::channel();
        let wake: Arc<Mutex<dyn Fn() + Send>> = Arc::new(Mutex::new(wake));
        let changes = Lane::new(
            CHANGES,
            tools.clone(),
            folder.clone(),
            answer.clone(),
            Arc::clone(&wake),
        )?;
        Ok(Self {
            tools,
            folder,
            wake,
            answer: Some(answer),
            changes,
            reads: Vec::new(),
            last: CHANGES,
            got,
            finished: false,
        })
    }

    /// Runs a change after the changes before it, and a list after the same list before it.
    /// [`Job::Cancel`] stops the changes and [`Job::CancelLook`] a check or a fetch; each still
    /// answers. What only the window can do, such as opening a tab, is not for here.
    pub fn push(&mut self, job: Job) {
        self.push_holding(job, None);
    }

    /// [`Runner::push`] for a change: `permit` is given back when it has ended, also when
    /// nobody takes its answer.
    pub fn push_holding(&mut self, job: Job, permit: Option<Permit>) {
        match job {
            Job::Cancel => self.changes.cancel(),
            Job::CancelLook => {
                let looks = self.reads.iter_mut();
                let looks = looks.filter(|(job, _)| matches!(job, Job::Check(_) | Job::Stage(_)));
                looks.for_each(|(_, lane)| lane.cancel());
            }
            Job::Change { .. } | Job::Skill(_) => self.changes.push(job, permit),
            job => self.read(job),
        }
    }

    fn read(&mut self, job: Job) {
        let Some(answer) = &self.answer else {
            return;
        };
        // Sources are fetched one after the other, whatever they are.
        let list = match &job {
            Job::Stage(_) => Job::Stage(String::new()),
            job => job.clone(),
        };
        let at = match self.reads.iter().position(|(other, _)| *other == list) {
            Some(at) => at,
            None => {
                self.last += 1;
                let lane = Lane::new(
                    self.last,
                    self.tools.clone(),
                    self.folder.clone(),
                    answer.clone(),
                    Arc::clone(&self.wake),
                );
                // With no thread to be had it still runs, in line with the changes.
                let Ok(lane) = lane else {
                    return self.changes.push(job, None);
                };
                self.reads.push((list, lane));
                self.reads.len() - 1
            }
        };
        self.reads[at].1.push(job, None);
    }

    /// Stops the lists that a change has made out of date. What they still answer is dropped.
    fn outdate(&mut self, update: &Update) {
        let outdated = |job: &Job| match (update, job) {
            (
                Update::Done { results, .. },
                Job::ListPlugins(tool)
                | Job::ListCatalog(tool)
                | Job::ListMarketplaces(tool)
                | Job::ListServers(tool),
            ) => results.iter().any(|(changed, _)| changed == tool),
            (Update::SkillDone(_), Job::ListSkills) => true,
            _ => false,
        };
        self.reads.retain_mut(|(job, lane)| {
            let keep = !outdated(job);
            if !keep {
                lane.close();
            }
            keep
        });
    }

    /// What has answered since the last call.
    pub fn answers(&mut self) -> Vec<Update> {
        let mut all = Vec::new();
        loop {
            match self.got.try_recv() {
                Ok(answer) => all.push(answer),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.finished = true;
                    break;
                }
            }
        }
        // First, so that a list which came in beside the change is dropped with the later ones.
        all.iter().for_each(|(_, update)| self.outdate(update));
        let current = |id| id == CHANGES || self.reads.iter().any(|(_, lane)| lane.id == id);
        all.retain(|&(id, _)| current(id));
        all.into_iter().map(|(_, update)| update).collect()
    }

    /// Ends everything that runs or waits, without waiting for it. Nothing more is run.
    pub fn close(&mut self) {
        self.answer = None;
        self.changes.close();
        self.reads.iter_mut().for_each(|(_, lane)| lane.close());
    }

    /// Whether [`Runner::close`] was called.
    pub fn closed(&self) -> bool {
        self.answer.is_none()
    }

    /// The threads have ended, as [`Runner::answers`] found.
    pub fn finished(&self) -> bool {
        self.finished
    }
}

/// A command must not outlive its window, least of all templebash: nothing would limit its time
/// or could cancel it.
impl Drop for Runner {
    fn drop(&mut self) {
        self.close();
        let deadline = Instant::now() + STOP_WAIT;
        // Each thread hangs up when it ends, which is after it has killed its command.
        while self
            .got
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .is_ok()
        {}
    }
}

/// The adapters of one stop, made when first needed.
#[derive(Default)]
struct Made {
    stop: Stop,
    plugins: Option<Plugins>,
    mcp: Option<Mcp>,
}

impl Made {
    fn plugin(&mut self, tools: &Tools, tool: Tool) -> Result<&dyn PluginAdapter, PluginError> {
        let stop = &self.stop;
        let all = self.plugins.get_or_insert_with(|| {
            let made = (tools.plugins)();
            made.iter().for_each(|a| stop.add(a.canceller()));
            made
        });
        let found = all.iter().find(|a| a.tool() == tool);
        found
            .map(Box::as_ref)
            .ok_or(PluginError::NotInstalled(tool))
    }

    fn mcp(
        &mut self,
        tools: &Tools,
        folder: Option<&std::path::Path>,
        tool: Tool,
    ) -> Result<&dyn McpAdapter, PluginError> {
        let stop = &self.stop;
        let all = self.mcp.get_or_insert_with(|| {
            let made = (tools.mcp)(folder.map(Into::into));
            made.iter().for_each(|a| stop.add(a.canceller()));
            made
        });
        let found = all.iter().find(|a| a.tool() == tool);
        found
            .map(Box::as_ref)
            .ok_or(PluginError::NotInstalled(tool))
    }
}

fn work(
    tools: &Tools,
    folder: Option<&std::path::Path>,
    jobs: &Receiver<Work>,
    answer: &dyn Fn(Update) -> bool,
    wake: &dyn Fn(),
) {
    let mut made = Made::default();
    for (job, stop, permit) in jobs {
        if !Arc::ptr_eq(&made.stop.0, &stop.0) {
            made = Made {
                stop,
                ..Made::default()
            };
        }
        // The permit is gone when this returns: whoever reads the answer may start the next
        // change.
        let Some(update) = carry_out(&mut made, tools, folder, job, permit) else {
            continue;
        };
        // Fails only when nobody listens any more.
        if !answer(update) {
            break;
        }
        wake();
    }
}

fn carry_out(
    made: &mut Made,
    tools: &Tools,
    folder: Option<&std::path::Path>,
    job: Job,
    mut permit: Option<Permit>,
) -> Option<Update> {
    Some(match job {
        Job::ListPlugins(tool) => {
            Update::Installed(tool, made.plugin(tools, tool).and_then(|a| a.list()))
        }
        Job::ListCatalog(tool) => {
            Update::Catalog(tool, made.plugin(tools, tool).and_then(|a| a.available()))
        }
        Job::ListMarketplaces(tool) => Update::Marketplaces(
            tool,
            made.plugin(tools, tool).and_then(|a| a.marketplaces()),
        ),
        Job::ListServers(tool) => Update::Servers(
            tool,
            made.mcp(tools, folder, tool).and_then(|a| a.servers()),
        ),
        Job::Check(tool) => {
            Update::Checks(tool, made.mcp(tools, folder, tool).and_then(|a| a.check()))
        }
        Job::Change {
            change,
            tools: agents,
        } => {
            let mut results = Vec::new();
            let count = agents.len();
            for (at, tool) in agents.into_iter().enumerate() {
                // A stopped first agent answers for itself; those after it are left alone.
                let result = if at > 0 && made.stop.asked() {
                    Err("Not started.".to_owned())
                } else {
                    // The permit goes back when the last change is made, confirmed or not.
                    let leave = permit.take_if(|_| at + 1 == count);
                    make(made, tools, folder, tool, &change, leave).map_err(|e| said(tool, e))
                };
                results.push((tool, result));
            }
            Update::Done {
                change: change.name(),
                results,
            }
        }
        Job::ListSkills => {
            let places = (tools.skills)();
            let skills = skills::list(&places);
            Update::Skills(places, skills)
        }
        Job::Stage(source) => {
            let limits = Limits::default();
            made.stop.add(limits.cancel.clone());
            Update::Staged(stage(&source, &limits).map_err(|e| e.to_string()))
        }
        Job::Skill(change) => Update::SkillDone(change.make(|| made.stop.asked())),
        Job::Open(_) | Job::SignIn | Job::McpSignIn(..) | Job::Cancel | Job::CancelLook => {
            return None;
        }
    })
}

/// Makes `change` for one agent.
fn make(
    made: &mut Made,
    tools: &Tools,
    folder: Option<&std::path::Path>,
    tool: Tool,
    change: &Change,
    leave: Option<Permit>,
) -> Result<(), PluginError> {
    let cancel = match change {
        Change::Server(_) => made.mcp(tools, folder, tool)?.canceller(),
        _ => made.plugin(tools, tool)?.canceller(),
    };
    cancel.drop_when_made(leave);
    let result = apply(made, tools, folder, tool, change);
    // A change that was not made still holds it.
    cancel.drop_when_made(());
    result
}

fn apply(
    made: &mut Made,
    tools: &Tools,
    folder: Option<&std::path::Path>,
    tool: Tool,
    change: &Change,
) -> Result<(), PluginError> {
    match change {
        Change::Plugin(action) => made.plugin(tools, tool)?.run(action),
        Change::PluginFrom(source) => made.plugin(tools, tool)?.add_from(source),
        Change::Marketplace(action) => made.plugin(tools, tool)?.run_marketplace(action),
        // Each agent has scopes of its own.
        Change::Server(McpAction::Add(new)) => {
            let scope = scope_in(tool, new.scope);
            let new = NewMcpServer {
                scope,
                ..new.clone()
            };
            made.mcp(tools, folder, tool)?.run(&McpAction::Add(new))
        }
        Change::Server(action) => made.mcp(tools, folder, tool)?.run(action),
    }
}

/// Why it did not work, for the screen.
fn said(tool: Tool, error: PluginError) -> String {
    match error {
        PluginError::Cancelled => CANCELLED.into(),
        PluginError::TimedOut(after) => format!(
            "{} did not answer within {} seconds. The change may be partly made.",
            agent(tool).name,
            after.as_secs()
        ),
        e => e.to_string(),
    }
}
