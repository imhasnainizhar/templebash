//! The plugin, MCP and skill screens over the views (BH-plug-09): which view shows one, what runs for it,
//! and where its keys, paste and clicks go. The view's shell runs on below; nothing goes to it.

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tb_core::id::ViewId;
use tb_core::input::{KeyEvent, MouseEvent};
use tb_plugins::{Tool, mcp_login};
use tb_term::{ExitStatus, ShellCommand, View, ViewEvent};

use super::{Effect, Report, Terminal, views};
use crate::keys::{self, Command};
use crate::library::{Changes, Job, Library, Outcome, Page, Runner};
use crate::platform;

/// A screen over one view, and what runs for it.
pub(super) struct Panel {
    view: ViewId,
    /// Closed screens are kept while a change runs, and then show how it went when asked again.
    shown: bool,
    /// What was asked for: the same again shows it again.
    asked: (Page, Option<Tool>),
    pub(super) library: RefCell<Library>,
    runner: Runner,
    pub(super) folder: Option<PathBuf>,
    /// A sign-in opened in another tab: list again when the user is back.
    away: bool,
    /// The end of the view's shell, held back for this screen's change (BR-plug-17).
    exit: Option<ExitStatus>,
}

impl Panel {
    /// Hands the runner what the screen wants run. Returns what only the window can do.
    fn send(&mut self) -> Vec<Job> {
        let mut others = Vec::new();
        let library = self.library.get_mut();
        for job in library.take_jobs() {
            match job {
                Job::Open(_) | Job::SignIn | Job::McpSignIn(..) => others.push(job),
                job @ (Job::Change { .. } | Job::Skill(_)) => {
                    self.runner.push_holding(job, library.take_permit());
                }
                job => self.runner.push(job),
            }
        }
        others
    }

    fn changing(&self) -> Option<String> {
        self.library.borrow().running()
    }

    fn say(&mut self, line: String) {
        self.library.get_mut().say(line);
    }
}

impl Terminal {
    /// The screen that `view` shows.
    pub(super) fn screen_of(&self, view: ViewId) -> Option<usize> {
        self.screens.iter().position(|p| p.shown && p.view == view)
    }

    /// The change started from `view` that is running, in words, its screen shown or not.
    pub(super) fn change_in(&self, view: ViewId) -> Option<String> {
        let screens = self.screens.iter().filter(|p| p.view == view);
        screens.filter_map(Panel::changing).next()
    }

    /// Keeps back the end of `view`'s shell while its change runs, and shows the screen again if
    /// the user had left it (BR-plug-17). [`Terminal::due_exit`] hands it on later.
    pub(super) fn holds_exit(&mut self, view: ViewId, status: ExitStatus) -> bool {
        let changing = |p: &Panel| p.view == view && p.changing().is_some();
        let Some(at) = self.screens.iter().position(changing) else {
            return false;
        };
        // The change's result is what must be seen, not another screen of the view.
        if let Some(other) = self.screen_of(view).filter(|&other| other != at) {
            self.close_screen(other);
        }
        let Some(panel) = self.screens.get_mut(at) else {
            return false;
        };
        panel.exit = Some(status);
        panel.shown = true;
        self.slash = None;
        self.dirty = true;
        true
    }

    /// True when `view`'s shell has ended and its change still runs: its screen is not left then,
    /// and says so.
    fn waits(&mut self, view: ViewId) -> bool {
        let ended = self
            .screens
            .iter()
            .any(|p| p.view == view && p.exit.is_some());
        if !ended || self.change_in(view).is_none() {
            return false;
        }
        if let Some(panel) = self.screen_of(view).and_then(|at| self.screens.get_mut(at)) {
            panel.say("Waiting for the change to finish.".into());
        }
        self.dirty = true;
        true
    }

    /// The end that was held back, once the view's change is done and its screen left.
    pub(super) fn due_exit(&mut self, view: ViewId) -> Option<ViewEvent> {
        if self.screen_of(view).is_some() || self.change_in(view).is_some() {
            return None;
        }
        let screens = self.screens.iter_mut().filter(|p| p.view == view);
        screens
            .filter_map(|p| p.exit.take())
            .next()
            .map(ViewEvent::Exit)
    }

    /// The library over `view`, to draw it.
    pub(super) fn library_of(&self, view: ViewId) -> Option<&RefCell<Library>> {
        let index = self.screen_of(view)?;
        self.screens.get(index).map(|p| &p.library)
    }

    /// Turns the focused view into the plugin, MCP or skill screen, for one agent or all.
    pub(super) fn open_screen(&mut self, page: Page, only: Option<Tool>) {
        let view = self.tabs.panes.focused();
        if self.waits(view) {
            return;
        }
        if let Some(index) = self.screen_of(view) {
            self.close_screen(index);
        }
        self.slash = None;
        self.preedit.clear();
        self.dirty = true;
        // Which agents are there is not known yet, and a list made now would call them missing.
        if self.looking {
            self.screen_waits = Some((view, page, only));
            return;
        }
        let asked = (page, only);
        let folder = self.tabs.sessions.get(&view);
        let folder = folder.and_then(|s| s.view()).and_then(View::cwd);
        let folder = folder.filter(|f| views::is_local(f)).map(Path::to_owned);
        // One left in another folder works there still: it finishes its change by itself.
        let kept = self.screens.iter_mut().find(|p| {
            let same = p.view == view && p.asked == asked && p.folder == folder;
            !p.shown && same && !p.runner.closed()
        });
        if let Some(panel) = kept {
            panel.shown = true;
            panel.library.get_mut().refresh();
            panel.send();
            return;
        }
        let wake = Arc::clone(&self.spawner.wake);
        let runner = Runner::new(self.tools.clone(), folder.clone(), move || wake(view));
        match runner {
            Ok(runner) => {
                let mut library = Library::new(page, only, (self.tools.agents)());
                library.share_changes(Changes::of_app());
                let mut panel = Panel {
                    view,
                    shown: true,
                    asked,
                    library: RefCell::new(library),
                    runner,
                    folder,
                    away: false,
                    exit: None,
                };
                panel.send();
                self.screens.push(panel);
            }
            Err(e) => self.set_notice(format!("Cannot run the tools: {e}.")),
        }
    }

    /// The shell's `PATH` is known: opens the screen that waited, if its view is still in front.
    pub fn path_known(&mut self) {
        self.looking = false;
        self.renew_suggestions();
        if let Some((view, page, only)) = self.screen_waits.take()
            && view == self.tabs.panes.focused()
        {
            self.open_screen(page, only);
        }
    }

    /// A key for a view that shows a screen. Tab, split and window shortcuts stay the window's.
    pub(super) fn screen_key(&mut self, index: usize, event: &KeyEvent) -> Vec<Effect> {
        let alone = self.tabs.views(self.tabs.panes.active_tab()).len() < 2;
        let command = keys::command(event, &self.shortcuts, false).filter(|c| {
            !(alone && matches!(c, Command::Focus(_) | Command::Swap(_) | Command::Resize(_)))
        });
        match command {
            // There is no scrollback to move: the keys page through the list.
            None | Some(Command::Scroll(_)) => {}
            // Nothing to copy, and the chord must not reach the screen as Ctrl+C.
            Some(Command::Copy | Command::Commands) => return Vec::new(),
            Some(command) => {
                let repeats = matches!(command, Command::Zoom(_) | Command::Resize(_));
                return if event.repeat && !repeats {
                    Vec::new()
                } else {
                    self.command(command)
                };
            }
        }
        let Some(panel) = self.screens.get_mut(index) else {
            return Vec::new();
        };
        let outcome = panel.library.get_mut().key(event);
        self.after_input(index, outcome);
        Vec::new()
    }

    pub(super) fn screen_paste(&mut self, index: usize, text: &str) {
        if let Some(panel) = self.screens.get_mut(index) {
            // It only fills a field: there is nothing to run.
            panel.library.get_mut().paste(text);
            self.dirty = true;
        }
    }

    /// A mouse event at a cell of the view.
    pub(super) fn screen_mouse(&mut self, index: usize, event: &MouseEvent) {
        if let Some(panel) = self.screens.get_mut(index) {
            let outcome = panel.library.get_mut().mouse(event);
            self.after_input(index, outcome);
        }
    }

    fn after_input(&mut self, index: usize, outcome: Outcome) {
        self.dirty = true;
        let Some(panel) = self.screens.get_mut(index) else {
            return;
        };
        let view = panel.view;
        for job in panel.send() {
            self.outside(index, job);
        }
        if outcome == Outcome::Close && !self.waits(view) {
            self.close_screen(index);
        }
    }

    /// The jobs that need the window: the browser and the tools' own sign-ins.
    fn outside(&mut self, index: usize, job: Job) {
        let Some(panel) = self.screens.get_mut(index) else {
            return;
        };
        let folder = panel.folder.clone().or_else(platform::home);
        let command = match job {
            Job::Open(url) => {
                if let Err(e) = platform::open_url(url) {
                    panel.say(format!("Cannot open the browser. The page is {url} ({e})"));
                }
                return;
            }
            Job::SignIn => match tb_plugins::claude_program() {
                Some(claude) => {
                    let args = ["auth", "login"].map(str::to_owned);
                    let path = tb_plugins::path_for(&claude);
                    with_path(
                        sign_in_command(claude, &args, platform::home(), cfg!(windows)),
                        path,
                    )
                }
                None => return panel.say("Claude Code is not installed.".into()),
            },
            Job::McpSignIn(tool, name) => match mcp_login(tool, &name) {
                Some((program, args)) => {
                    let path = tb_plugins::path_for(&program);
                    with_path(
                        mcp_sign_in_command(program, &args, folder, cfg!(windows)),
                        path,
                    )
                }
                None => {
                    let line = "Cannot sign in: the tool is gone, or the name has other signs.";
                    return panel.say(line.into());
                }
            },
            _ => return,
        };
        self.run_in_new_tab(command, "", Report::ExitCode);
        if let Some(panel) = self.screens.get_mut(index) {
            panel.away = true;
        }
    }

    /// Back at a screen after a sign-in: what it lists may have changed.
    pub(super) fn back_to_screen(&mut self) {
        let Some(index) = self.screen_of(self.tabs.panes.focused()) else {
            return;
        };
        if let Some(panel) = self.screens.get_mut(index)
            && std::mem::take(&mut panel.away)
        {
            panel.library.get_mut().refresh();
            panel.send();
        }
    }

    /// Shows the shell again. A running change carries on.
    fn close_screen(&mut self, index: usize) {
        if let Some(panel) = self.screens.get_mut(index) {
            panel.shown = false;
            panel.away = false;
            if panel.changing().is_none() {
                panel.runner.close();
            }
            let view = panel.view;
            // A held end may be due now: the window then polls the view.
            if self
                .screens
                .iter()
                .any(|p| p.view == view && p.exit.is_some())
            {
                (self.spawner.wake)(view);
            }
        }
        self.dirty = true;
    }

    /// The view is gone, or its shell: so are its screens, but not a change that is being made.
    pub(super) fn drop_screens(&mut self, view: ViewId) {
        for index in 0..self.screens.len() {
            if self.screens[index].view == view {
                self.screens[index].exit = None;
                self.close_screen(index);
            }
        }
    }

    /// Hands each screen what its own jobs answered.
    pub(super) fn take_answers(&mut self) {
        for panel in &mut self.screens {
            let answers = panel.runner.answers();
            if answers.is_empty() {
                continue;
            }
            for update in answers {
                panel.library.get_mut().update(update);
            }
            // An answer asks for no more than lists.
            panel.send();
            self.dirty |= panel.shown;
        }
    }

    /// Takes in what the jobs answered, and what is still being changed: closing the window now
    /// would cut that off.
    pub fn read_plugin_job(&mut self) {
        self.take_answers();
        let now = Instant::now();
        for panel in self.screens.iter_mut().filter(|p| p.shown) {
            self.dirty |= panel.library.get_mut().count_seconds(now);
        }
        let gone = |view| !self.tabs.sessions.contains_key(&view);
        for panel in &mut self.screens {
            if !panel.shown && gone(panel.view) && panel.changing().is_none() {
                panel.runner.close();
            }
        }
        self.screens
            .retain(|p| p.exit.is_some() || !(p.runner.closed() && p.runner.finished()));
        let job = self.screens.iter().find_map(Panel::changing);
        self.set_plugin_job(job);
    }

    /// A screen in sight runs something, and counts its seconds.
    pub fn counts_seconds(&self) -> bool {
        let running = |p: &Panel| p.library.borrow().busy();
        self.screens.iter().any(|p| p.shown && running(p))
    }

    /// Ends what the screens run, all at once, so that the wait for it is one and not one each.
    pub(super) fn end_screens(&mut self) {
        self.screens.iter_mut().for_each(|p| p.runner.close());
        self.screens.clear();
    }
}

/// A tool's own sign-in in a tab, unchanged (BR-plug-05, BH-mcp-08). templebash reads nothing it
/// writes.
pub(super) fn sign_in_command(
    tool: PathBuf,
    args: &[String],
    folder: Option<PathBuf>,
    windows: bool,
) -> ShellCommand {
    let mut program = tool.clone();
    let mut all: Vec<OsString> = Vec::new();
    let mut cwd = folder;
    // An npm install on Windows is a command script, which needs the command prompt to run. `cmd`
    // reads its command line by rules of its own, so the script is named from inside its folder
    // and its path, which may hold `&` or brackets, never goes on that line.
    let script = windows && tool.extension().is_some_and(|e| e == "cmd");
    if script && let (Some(folder), Some(name)) = (tool.parent(), tool.file_name()) {
        let mut here = OsString::from(r".\");
        here.push(name);
        program = "cmd.exe".into();
        all.extend(["/d".into(), "/c".into(), here]);
        cwd = Some(folder.to_owned());
    }
    all.extend(args.iter().map(OsString::from));
    ShellCommand {
        program,
        args: all,
        env: Vec::new(),
        cwd,
    }
}

/// The `PATH` the tool gets for its other calls, for a sign-in that runs in a view.
fn with_path(mut command: ShellCommand, path: Option<OsString>) -> ShellCommand {
    command
        .env
        .extend(path.map(|path| (OsString::from("PATH"), path)));
    command
}

/// The sign-in to a server, run in the view's folder: a server saved for a project or a folder is
/// found only from there (BH-mcp-08).
pub(super) fn mcp_sign_in_command(
    tool: PathBuf,
    args: &[String],
    folder: Option<PathBuf>,
    windows: bool,
) -> ShellCommand {
    if !(windows && tool.extension().is_some_and(|e| e == "cmd")) {
        return sign_in_command(tool, args, folder, windows);
    }
    // `cmd` splits an unquoted path at `&`, and the quotes of an argument do not reach it as
    // written. It replaces a variable before it reads the line, so the quotes travel in one.
    let mut quoted = OsString::from("\"");
    quoted.push(tool);
    quoted.push("\"");
    let mut all: Vec<OsString> = ["/d", "/v:off", "/c", "%TB_SIGN_IN%"]
        .map(Into::into)
        .into();
    all.extend(args.iter().map(OsString::from));
    ShellCommand {
        program: "cmd.exe".into(),
        args: all,
        env: vec![
            ("TB_SIGN_IN".into(), quoted),
            // An npm script starts `node` by name: never one that lies in the project.
            ("NoDefaultCurrentDirectoryInExePath".into(), "1".into()),
        ],
        cwd: folder,
    }
}
