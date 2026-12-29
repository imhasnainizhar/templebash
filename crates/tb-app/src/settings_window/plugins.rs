//! Carries out the Plugins section: runs the tools on a thread of their own, so that the window
//! never waits for them, and starts the browser and the sign-in.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{
    ACCOUNT_PLUGINS_URL, Cancel, Catalog, Listing, MarketplaceAction, Marketplaces, Origin,
    PluginAction, PluginAdapter, PluginError, Tool,
};
use tb_settings::{
    PluginCommand, PluginOffer, PluginPart, PluginRequest, PluginRow, PluginSource, PluginTool,
    PluginUpdate, Request, SettingsUi,
};
use tb_term::ShellCommand;

use crate::platform;

/// How often a running job is looked at.
const LOOK: Duration = Duration::from_millis(100);
/// The longest that closing waits for a stopped job to end.
const STOP_WAIT: Duration = Duration::from_secs(1);

type Find = fn() -> Vec<Box<dyn PluginAdapter>>;

/// Stops a job, also one whose adapters are not made yet.
#[derive(Clone, Default)]
struct Stop(Arc<Mutex<(bool, Vec<Cancel>)>>);

impl Stop {
    fn add(&self, cancel: Cancel) {
        let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if inner.0 {
            cancel.cancel();
        }
        inner.1.push(cancel);
    }

    fn asked(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).0
    }

    fn stop(&self) {
        let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        inner.0 = true;
        inner.1.iter().for_each(Cancel::cancel);
    }

    /// Stops the job for good, the list that confirms a change included.
    fn end(&self) {
        self.stop();
        let inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        inner.1.iter().for_each(Cancel::end);
    }
}

struct Job {
    got: Receiver<PluginUpdate>,
    stop: Stop,
    /// For a job that changes something: what it does, for as long as the change is being made.
    /// The thread holds the text until then. Settings need not be open to know.
    change: Option<Weak<str>>,
}

#[derive(Default)]
pub struct Plugins {
    job: Option<Job>,
    sign_in: Option<ShellCommand>,
    /// Finds the tools in place of [`tb_plugins::installed`].
    find: Option<Find>,
}

/// A command must not outlive its window, least of all templebash: nothing would limit its time
/// or could cancel it.
impl Drop for Plugins {
    fn drop(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        job.stop.end();
        let deadline = Instant::now() + STOP_WAIT;
        // The thread hangs up when it ends, which is after it has killed the command.
        while job
            .got
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .is_ok()
        {}
    }
}

/// Whether `/plugins codex` is offered (BR-plug-02). It only looks for the program.
pub fn codex_installed() -> bool {
    tb_plugins::installed()
        .iter()
        .any(|a| a.tool() == Tool::Codex)
}

impl Plugins {
    /// What is being changed now, as the question before closing names it.
    pub fn changing(&self) -> Option<String> {
        let change = self.job.as_ref()?.change.as_ref()?;
        change.upgrade().map(|text| text.to_string())
    }

    /// The sign-in to run in a new view, once.
    pub fn take_sign_in(&mut self) -> Option<ShellCommand> {
        self.sign_in.take()
    }

    /// Takes the requests that are for plugins out of `requests` and does them.
    pub fn take(&mut self, ui: &mut SettingsUi, requests: &mut Vec<Request>) {
        requests.retain(|request| {
            let Request::Plugins(wanted) = request else {
                return true;
            };
            match wanted {
                PluginRequest::List => self.start(ui, None),
                PluginRequest::Run(tool, command) => {
                    self.start(ui, Some((*tool, command.clone())));
                }
                PluginRequest::Cancel => self.cancel(ui),
                PluginRequest::Manage => ui.plugins_update(PluginUpdate::Result(manage())),
                PluginRequest::SignIn => match sign_in() {
                    Ok(command) => self.sign_in = Some(command),
                    Err(why) => ui.plugins_update(PluginUpdate::Result(Err(why))),
                },
            }
            false
        });
    }

    fn start(&mut self, ui: &mut SettingsUi, change: Option<(PluginTool, PluginCommand)>) {
        self.start_with(ui, change, self.find.unwrap_or(tb_plugins::installed));
    }

    fn start_with(
        &mut self,
        ui: &mut SettingsUi,
        change: Option<(PluginTool, PluginCommand)>,
        adapters: impl FnOnce() -> Vec<Box<dyn PluginAdapter>> + Send + 'static,
    ) {
        let (send, got) = mpsc::channel();
        let stop = Stop::default();
        let doing: Option<Arc<str>> = change.as_ref().map(|(t, c)| describe(*t, c).into());
        let watched = doing.as_ref().map(Arc::downgrade);
        let theirs = stop.clone();
        let spawned = thread::Builder::new()
            .name("plugins".into())
            .spawn(move || {
                // Fails only when the job was cancelled and nobody listens.
                let _ = work(adapters(), change, doing, &theirs, &send);
            });
        match spawned {
            Ok(_) => {
                self.job = Some(Job {
                    got,
                    stop,
                    change: watched,
                });
            }
            Err(e) => {
                ui.plugins_update(PluginUpdate::Result(Err(format!(
                    "Cannot run the tools: {e}."
                ))));
                ui.plugins_update(PluginUpdate::Idle);
            }
        }
    }

    fn cancel(&mut self, ui: &mut SettingsUi) {
        let Some(job) = &self.job else {
            return;
        };
        job.stop.stop();
        // A change is still listened to: the tool may have finished first.
        if job.change.is_none() {
            self.job = None;
            let said = "Cancelled. Press Refresh to list again.";
            ui.plugins_update(PluginUpdate::Result(Err(said.into())));
            ui.plugins_update(PluginUpdate::Idle);
        }
    }

    /// Hands what the thread found to Settings. `again` is when to look again.
    pub fn poll(&mut self, ui: &mut SettingsUi, again: &mut Option<Instant>) {
        let Some(job) = &self.job else {
            return;
        };
        // Only a change stays after Cancel.
        let stopped = job.stop.asked();
        let mut heard = false;
        loop {
            match job.got.try_recv() {
                // Its lists were cut short; how the change went is still true.
                Ok(update) if !stopped || matches!(update, PluginUpdate::Result(_)) => {
                    ui.plugins_update(update);
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    if stopped {
                        // New adapters: a cancelled one stays cancelled.
                        self.start(ui, None);
                    } else {
                        ui.plugins_update(PluginUpdate::Idle);
                    }
                    break;
                }
            }
            heard = true;
        }
        let at = Instant::now() + if heard { Duration::ZERO } else { LOOK };
        *again = Some(again.map_or(at, |a| a.min(at)));
    }
}

fn tool_of(tool: Tool) -> PluginTool {
    match tool {
        Tool::Claude => PluginTool::Claude,
        Tool::Codex => PluginTool::Codex,
    }
}

fn say(tool: PluginTool, error: &PluginError) -> String {
    let name = tool.name();
    match error {
        PluginError::NotInstalled(_) => format!("{name} is not installed."),
        PluginError::Unsupported(_) => format!("{name} cannot do this."),
        PluginError::Cancelled => {
            "Cancelled. The change may be partly made: the list is read again.".into()
        }
        PluginError::TimedOut(after) => format!(
            "{name} did not answer within {} seconds. The change may be partly made.",
            after.as_secs()
        ),
        // The tool's own words (BR-plug-07), with a cross that Settings has a letter for.
        other => other.to_string().replace('\u{2718}', "\u{d7}"),
    }
}

/// The change in a few words, with the tool that makes it.
fn describe(tool: PluginTool, command: &PluginCommand) -> String {
    use PluginCommand as C;
    let (does, what) = match command {
        C::Add(id) => ("add", id),
        C::Remove(id) => ("remove", id),
        C::Enable(id) => ("turn on", id),
        C::Disable(id) => ("turn off", id),
        C::Update(id) => ("update", id),
        C::AddSource(from) => ("add marketplace", from),
        C::RemoveSource(name) => ("remove marketplace", name),
    };
    format!("{}: {does} {what}", tool.name())
}

fn perform(adapter: &dyn PluginAdapter, command: PluginCommand) -> Result<String, PluginError> {
    use PluginCommand as C;
    let plugin = |action, done: String| adapter.run(&action).map(|()| done);
    let market = |action, done: String| adapter.run_marketplace(&action).map(|()| done);
    match command {
        C::Add(id) => plugin(PluginAction::Add(id.clone()), format!("Done: added {id}.")),
        C::Remove(id) => plugin(
            PluginAction::Remove(id.clone()),
            format!("Done: removed {id}."),
        ),
        C::Enable(id) => plugin(
            PluginAction::Enable(id.clone()),
            format!("Done: {id} is on."),
        ),
        C::Disable(id) => plugin(
            PluginAction::Disable(id.clone()),
            format!("Done: {id} is off."),
        ),
        C::Update(id) => plugin(
            PluginAction::Update(id.clone()),
            format!("Done: updated {id}."),
        ),
        C::AddSource(from) => market(
            MarketplaceAction::Add(from.clone()),
            format!("Done: added the marketplace from {from}."),
        ),
        C::RemoveSource(name) => market(
            MarketplaceAction::Remove(name.clone()),
            format!("Done: removed the marketplace {name}."),
        ),
    }
}

fn unreadable<T>(raw: String) -> PluginPart<T> {
    PluginPart::Text(format!(
        "This is in a format templebash does not know, so nothing is changed:\n{raw}"
    ))
}

/// Makes the change, if any, and then lists everything. `None` once nobody listens.
fn work(
    adapters: Vec<Box<dyn PluginAdapter>>,
    change: Option<(PluginTool, PluginCommand)>,
    doing: Option<Arc<str>>,
    stop: &Stop,
    send: &Sender<PluginUpdate>,
) -> Option<()> {
    let tell = |update| send.send(update).ok();
    for adapter in &adapters {
        stop.add(adapter.canceller());
    }
    if let Some((tool, command)) = change {
        let adapter = adapters.iter().find(|a| tool_of(a.tool()) == tool);
        let result = match adapter {
            Some(adapter) => perform(adapter.as_ref(), command).map_err(|error| say(tool, &error)),
            None => Err(format!("{} is not installed.", tool.name())),
        };
        // Made: what follows only reads.
        drop(doing);
        tell(PluginUpdate::Result(result))?;
    }
    tell(PluginUpdate::Tools(
        adapters.iter().map(|a| tool_of(a.tool())).collect(),
    ))?;
    for adapter in &adapters {
        let tool = tool_of(adapter.tool());
        let installed = match adapter.list() {
            Err(PluginError::NotInstalled(_)) => {
                tell(PluginUpdate::Missing(tool))?;
                continue;
            }
            Err(error) => PluginPart::Text(say(tool, &error)),
            Ok(Listing::Unknown(raw)) => unreadable(raw),
            Ok(Listing::Plugins(all)) => PluginPart::Listed(
                all.into_iter()
                    .map(|p| PluginRow {
                        id: p.id,
                        name: p.name,
                        version: p.version,
                        enabled: p.enabled,
                        account: p.origin == Origin::Account,
                    })
                    .collect(),
            ),
        };
        tell(PluginUpdate::Installed(tool, installed))?;
        let sources = match adapter.marketplaces() {
            Err(error) => PluginPart::Text(say(tool, &error)),
            Ok(Marketplaces::Unknown(raw)) => unreadable(raw),
            Ok(Marketplaces::Listed(all)) => PluginPart::Listed(
                all.into_iter()
                    .map(|m| PluginSource {
                        name: m.name,
                        from: m.source,
                    })
                    .collect(),
            ),
        };
        tell(PluginUpdate::Sources(tool, sources))?;
        let offers = match adapter.available() {
            Err(error) => PluginPart::Text(say(tool, &error)),
            Ok(Catalog::Unknown(raw)) => unreadable(raw),
            Ok(Catalog::Plugins(all)) => PluginPart::Listed(
                all.into_iter()
                    .map(|p| PluginOffer {
                        id: p.id,
                        name: p.name,
                        about: p.description,
                        marketplace: p.marketplace,
                    })
                    .collect(),
            ),
        };
        tell(PluginUpdate::Offers(tool, offers))?;
    }
    Some(())
}

/// Opens the page for account plugins in the browser (BH-plug-04).
fn manage() -> Result<String, String> {
    let url = ACCOUNT_PLUGINS_URL;
    platform::open_url(url)
        .map_err(|e| format!("Cannot open the browser: {e}. The page is {url}"))?;
    Ok(format!("Opening {url} in your browser."))
}

/// Claude Code's own sign-in, unchanged (BR-plug-05). templebash reads nothing it writes.
fn sign_in() -> Result<ShellCommand, String> {
    let claude = tb_plugins::claude_program().ok_or("Claude Code is not installed.")?;
    Ok(sign_in_command(claude, cfg!(windows)))
}

fn sign_in_command(claude: PathBuf, windows: bool) -> ShellCommand {
    let mut program = claude.clone();
    let mut args: Vec<OsString> = Vec::new();
    let mut cwd = platform::home();
    // An npm install on Windows is a command script, which needs the command prompt to run. `cmd`
    // reads its command line by rules of its own, so the script is named from inside its folder
    // and its path, which may hold `&` or brackets, never goes on that line.
    let script = windows && claude.extension().is_some_and(|e| e == "cmd");
    if script && let (Some(folder), Some(name)) = (claude.parent(), claude.file_name()) {
        let mut here = OsString::from(r".\");
        here.push(name);
        program = "cmd.exe".into();
        args.extend(["/d".into(), "/c".into(), here]);
        cwd = Some(folder.to_owned());
    }
    args.extend(["auth".into(), "login".into()]);
    ShellCommand {
        program,
        args,
        env: Vec::new(),
        cwd,
    }
}

#[cfg(all(test, unix))]
mod ask_tests;
#[cfg(all(test, unix))]
mod cancel_tests;
#[cfg(all(test, unix))]
mod confirm_tests;
#[cfg(all(test, unix))]
mod tests;
