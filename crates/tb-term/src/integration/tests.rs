use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers};

use super::*;
use crate::{View, ViewOptions};

/// A file where the bundle of each system has its bash, under a folder with spaces.
fn app(root: &Path) -> (PathBuf, PathBuf) {
    let base = root.join("with space").join("Temple Bash");
    let windows = base.join("templebash.exe");
    let mac = base.join("templebash.app/Contents/MacOS/templebash");
    for file in [
        base.join("sh/usr/bin/bash.exe"),
        base.join("templebash.app/Contents/Resources/shell/bin/bash"),
    ] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    (windows, mac)
}

// Bug: the system's shell is picked though templebash brought its own, or Linux gets a bundle.
#[test]
fn the_bundle_beside_the_program_is_found_from_a_folder_with_spaces() {
    let root = tempfile::tempdir().unwrap();
    let (windows, mac) = app(root.path());
    let bash = |os, exe: &Path| Bundle::beside(os, exe).map(|b| b.command(|_| None).program);
    assert_eq!(
        bash(Os::Windows, &windows),
        Some(
            windows
                .with_file_name("sh")
                .join("usr")
                .join("bin")
                .join("bash.exe")
        )
    );
    let found = bash(Os::Mac, &mac).unwrap();
    assert!(
        found.ends_with("Contents/Resources/shell/bin/bash"),
        "{found:?}"
    );
    assert_eq!(bash(Os::Linux, &mac), None);
    assert_eq!(bash(Os::Windows, &root.path().join("templebash.exe")), None);
}

// Bug: the user's own tools are gone inside templebash, or the system's come before the bundle.
#[test]
fn the_users_path_stays_behind_the_bundle() {
    let root = tempfile::tempdir().unwrap();
    let (windows, _) = app(root.path());
    let theirs = [root.path().join("mine"), root.path().join("tools")];
    let inherited = env::join_paths(&theirs).unwrap();
    let command = Bundle::beside(Os::Windows, &windows)
        .unwrap()
        .command(|name| (name == "PATH").then(|| inherited.clone()));
    let (_, path) = command.env.iter().find(|(k, _)| k == "PATH").unwrap();
    let path: Vec<PathBuf> = env::split_paths(path).collect();
    let sh = windows.with_file_name("sh");
    assert_eq!(
        path[..2],
        [sh.join("usr").join("bin"), sh.join("ucrt64").join("bin")]
    );
    assert_eq!(path[2..], theirs);
}

fn screen(view: &View) -> Vec<String> {
    let grid = view.snapshot();
    grid.cells()
        .chunks(usize::from(grid.size().cols))
        .map(|row| {
            row.iter()
                .map(|c| c.ch)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn wait(view: &mut View, what: &str, done: impl Fn(&View) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(view) {
        view.poll_events();
        assert!(Instant::now() < end, "no {what}: {:#?}", screen(view));
        thread::sleep(Duration::from_millis(10));
    }
}

/// Starts the command, types one line and gives the screen once a row `done` shows.
fn run(command: ShellCommand, line: &str) -> Vec<String> {
    let options = ViewOptions {
        command,
        size: GridSize::new(200, 40),
        scrollback_lines: 100,
    };
    let mut view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
    wait(&mut view, "prompt", View::at_empty_prompt);
    let keys = line.chars().map(|c| (Key::Char(c), Some(c.to_string())));
    for (key, text) in keys.chain([(Key::Enter, None)]) {
        let event = KeyEvent {
            key,
            mods: Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        };
        view.send_key(&event).unwrap();
    }
    wait(&mut view, "end of output", |v| {
        screen(v).iter().any(|r| r == "done")
    });
    screen(&view)
}

// Bug: the login files reorder `PATH` (macOS `path_helper`) and the system's tools shadow the
// bundled ones, or the user's login file is not read.
#[cfg(unix)]
#[test]
fn the_bundle_stays_first_after_the_login_files() {
    let root = tempfile::tempdir().unwrap();
    let (_, mac) = app(root.path());
    let bin = mac
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("Resources/shell/bin");
    fs::remove_file(bin.join("bash")).unwrap();
    std::os::unix::fs::symlink("/bin/bash", bin.join("bash")).unwrap();
    let home = root.path().join("home");
    fs::create_dir(&home).unwrap();
    fs::write(
        home.join(".bash_profile"),
        "PATH=/users/own:/usr/bin:/bin\nPS1='$ '\n",
    )
    .unwrap();
    let mut command = Bundle::beside(Os::Mac, &mac)
        .unwrap()
        .command(|name| env::var_os(name));
    command.env.push(("HOME".into(), home.clone().into()));
    command
        .env
        .push(("HISTFILE".into(), home.join("history").into()));
    let screen = run(command, r#"echo "${PATH%%:/usr/bin*}"; echo done"#);
    let expected = format!("{}:/users/own", bin.display());
    assert!(screen.contains(&expected), "{screen:#?}");
}

// Bug: the bundled git shadows the user's own, so their saved sign-ins are not used, or their Git
// comes before the other bundled tools.
#[test]
fn the_users_own_git_comes_before_the_bundled_one_only() {
    let root = tempfile::tempdir().unwrap();
    let (windows, _) = app(root.path());
    let programs = root.path().join("Program Files");
    let theirs = programs.join("Git").join("cmd");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("git.exe"), "").unwrap();
    let var = |name: &str| (name == "ProgramFiles").then(|| programs.clone().into_os_string());
    let command = Bundle::beside(Os::Windows, &windows)
        .unwrap()
        .with_users_git(var)
        .command(var);
    let value = |name: &str| &command.env.iter().find(|(k, _)| k == name).unwrap().1;
    let sh = windows.with_file_name("sh");
    assert_eq!(
        env::split_paths(value("PATH")).take(3).collect::<Vec<_>>(),
        [
            sh.join("usr").join("bin"),
            theirs.clone(),
            sh.join("ucrt64").join("bin")
        ]
    );
    let inside = format!("{}:/ucrt64/bin:/usr/bin", msys_path(&theirs));
    assert_eq!(value("TB_PATH"), OsStr::new(&inside));
    assert_eq!(
        msys_path(Path::new(r"C:\Program Files\Git\cmd")),
        "/c/Program Files/Git/cmd"
    );
}

// Bug: the user's own `MSYS` options are dropped, or their choice of link kind overruled.
#[test]
fn real_links_are_asked_for_without_dropping_the_users_options() {
    let msys = |user: Option<&str>| msys_with_links(user.map(OsStr::new));
    assert_eq!(msys(None), Some("winsymlinks:nativestrict".into()));
    assert_eq!(
        msys(Some("noglob")),
        Some("noglob winsymlinks:nativestrict".into())
    );
    assert_eq!(msys(Some("winsymlinks:lnk")), None);
}

// Bug: a WSL profile without WSL, a WSL profile as the default, or Docker's offered as a shell.
#[test]
fn wsl_profiles_come_from_the_registered_distributions_and_never_first() {
    let query = "\r\nHKEY_CURRENT_USER\\...\\Lxss\\{1}\r\n    DistributionName    REG_SZ    \
                 Ubuntu 24.04\r\n\r\nHKEY_CURRENT_USER\\...\\Lxss\\{2}\r\n    DistributionName    \
                 REG_SZ    docker-desktop\r\n";
    let names = registered_distributions(query);
    assert_eq!(names, ["Ubuntu 24.04"]);
    let choices: Vec<ShellChoice> = shell_list(Vec::new(), &names)
        .into_iter()
        .map(|s| s.choice)
        .collect();
    assert_eq!(
        choices,
        [
            ShellChoice::Default,
            ShellChoice::Wsl("Ubuntu 24.04".into())
        ]
    );
    assert!(registered_distributions("ERROR: The system was unable to find the key.").is_empty());
}

// The packaged bash in a view, from where the package was unpacked. CI names the program in
// `TB_PACKAGED_EXE` and runs this with `--ignored`.
#[test]
#[ignore = "needs an unpacked package"]
fn the_packaged_bash_runs_in_a_view() {
    let exe = PathBuf::from(env::var_os("TB_PACKAGED_EXE").expect("TB_PACKAGED_EXE"));
    let bundle = Bundle::beside(Os::CURRENT, &exe).expect("no bundle beside the program");
    let bash = bundle.bash.clone();
    let home = tempfile::tempdir().unwrap();
    let mut command = bundle.command(|name| env::var_os(name));
    command.env.push(("HOME".into(), home.path().into()));
    command
        .env
        .push(("HISTFILE".into(), home.path().join("history").into()));
    let screen = run(
        command,
        r#"echo "bash=$BASH ${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}"; type -P ls sed git; git --version; v='héllo€'; echo "chars=${#v} $v"; echo done"#,
    );
    let text = screen.join("\n");
    println!("{text}");
    assert!(text.contains("chars=6 héllo€"), "not UTF-8");
    assert!(text.contains("git version "), "no git");
    let inside = if cfg!(windows) {
        "/usr/bin".to_owned()
    } else {
        bash.parent().unwrap().display().to_string()
    };
    assert!(
        text.contains(&format!("bash={inside}/bash 5.3")),
        "not the bundled bash"
    );
    assert!(
        screen.contains(&format!("{inside}/ls")),
        "not the bundled ls"
    );
    assert!(
        screen.contains(&format!("{inside}/sed")),
        "not the bundled sed"
    );
    if cfg!(windows) {
        assert!(
            screen.contains(&"/ucrt64/bin/git".to_owned()),
            "not the bundled git"
        );
    }
}
