//! What the system says about itself, for the start screen. No network, and never a long wait.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use tb_core::template::Field;

/// The longest the window waits for values.
const PATIENCE: Duration = Duration::from_millis(100);

/// The values of `fields` that arrive within [`PATIENCE`].
pub(super) fn read(fields: impl Iterator<Item = Field>, shell: &Path) -> HashMap<Field, String> {
    let fields: HashSet<Field> = fields.collect();
    let mut values = HashMap::new();
    let name = shell
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|_| fields.contains(&Field::Shell));
    // The name is known at once; a version replaces it if it comes in time.
    values.extend(name.map(|name| (Field::Shell, name)));
    let jobs = fields.into_iter().map(|field| {
        let shell = shell.to_owned();
        (field, move || value(field, &shell))
    });
    values.extend(gather(jobs, PATIENCE));
    values
}

/// Runs the jobs side by side and takes what is ready after `patience`. The others run on.
fn gather<J>(jobs: impl Iterator<Item = (Field, J)>, patience: Duration) -> HashMap<Field, String>
where
    J: FnOnce() -> Option<String> + Send + 'static,
{
    let (sender, results) = mpsc::channel();
    let until = Instant::now() + patience;
    for (field, job) in jobs {
        let sender = sender.clone();
        thread::spawn(move || {
            if let Some(value) = job() {
                // Nobody listens once the time is up.
                let _ = sender.send((field, value));
            }
        });
    }
    drop(sender);
    let mut values = HashMap::new();
    while let Ok((field, value)) =
        results.recv_timeout(until.saturating_duration_since(Instant::now()))
    {
        values.insert(field, value);
    }
    values
}

/// What a local program prints.
fn output(program: impl AsRef<Path>, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program.as_ref());
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let out = command.output().ok().filter(|out| out.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn file(path: &str) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_owned())
}

fn variable(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.is_empty())
}

fn user() -> Option<String> {
    variable(if cfg!(windows) { "USERNAME" } else { "USER" })
}

fn value(field: Field, shell: &Path) -> Option<String> {
    let linux = cfg!(target_os = "linux");
    let mac = cfg!(target_os = "macos");
    let unix = cfg!(unix);
    match field {
        Field::User => user(),
        Field::Greeting => {
            let hour: Option<u8> = unix
                .then(|| output("date", &["+%H"]))
                .flatten()
                .and_then(|h| h.parse().ok());
            let hello = match hour {
                Some(5..12) => "Good morning",
                Some(12..18) => "Good afternoon",
                Some(18..) => "Good evening",
                Some(_) => "Late night",
                None => "Hello",
            };
            Some(match user() {
                Some(user) => format!("{hello}, {user}"),
                None => hello.into(),
            })
        }
        Field::Host if linux => file("/proc/sys/kernel/hostname"),
        Field::Host if mac => output("hostname", &[]),
        Field::Host => variable("COMPUTERNAME"),
        Field::Os => Some(format!("{} {}", os_name()?, env::consts::ARCH)),
        Field::Kernel if linux => file("/proc/sys/kernel/osrelease"),
        Field::Kernel if mac => output("uname", &["-r"]),
        Field::Shell => shell_version(shell),
        Field::Cpu => {
            let name = cpu_name()?;
            Some(match thread::available_parallelism() {
                Ok(cores) => format!("{name}, {cores} cores"),
                Err(_) => name,
            })
        }
        Field::Gpu if linux => output("lspci", &[])?.lines().find_map(|line| {
            let (_, name) = line
                .split_once("VGA compatible controller: ")
                .or_else(|| line.split_once("3D controller: "))?;
            Some(name.to_owned())
        }),
        Field::Memory if linux => {
            let info = file("/proc/meminfo")?;
            let kib = |key: &str| {
                let line = info.lines().find_map(|l| l.strip_prefix(key))?;
                line.split_whitespace().next()?.parse::<u64>().ok()
            };
            let total = kib("MemTotal:")?;
            Some(used(total - kib("MemAvailable:")?, total, 1))
        }
        Field::Disk if unix => {
            // The second line: name, 1024 byte blocks, used.
            let table = output("df", &["-Pk", "/"])?;
            let mut numbers = table.lines().nth(1)?.split_whitespace().skip(1);
            let total = numbers.next()?.parse().ok()?;
            Some(used(numbers.next()?.parse().ok()?, total, 0))
        }
        Field::Uptime if linux => {
            let seconds: f64 = file("/proc/uptime")?
                .split_whitespace()
                .next()?
                .parse()
                .ok()?;
            Some(duration(seconds as u64))
        }
        Field::Load if linux => {
            let load = file("/proc/loadavg")?;
            Some(
                load.split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        }
        Field::Load if mac => {
            let load = output("sysctl", &["-n", "vm.loadavg"])?;
            Some(load.trim_matches(['{', '}', ' ']).to_owned())
        }
        Field::Processes if linux => {
            let numbered = fs::read_dir("/proc").ok()?.filter(|entry| {
                entry.as_ref().is_ok_and(|e| {
                    let name = e.file_name();
                    name.to_string_lossy().bytes().all(|b| b.is_ascii_digit())
                })
            });
            Some(numbered.count().to_string())
        }
        Field::Date if unix => output("date", &["+%A %-d %B %Y · %H:%M"]),
        Field::Tip => Some("Type / for commands".into()),
        _ => None,
    }
}

fn os_name() -> Option<String> {
    if cfg!(target_os = "linux") {
        let release = file("/etc/os-release")?;
        let name = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="));
        Some(name.map_or_else(|| "Linux".into(), |n| n.trim_matches('"').into()))
    } else if cfg!(target_os = "macos") {
        let list = file("/System/Library/CoreServices/SystemVersion.plist")?;
        let after = list.split_once("<key>ProductVersion</key>")?.1;
        let version = after.split_once("<string>")?.1.split_once('<')?.0;
        Some(format!("macOS {version}"))
    } else if cfg!(windows) {
        Some("Windows".into())
    } else {
        Some(env::consts::OS.into())
    }
}

fn cpu_name() -> Option<String> {
    if cfg!(target_os = "linux") {
        let info = file("/proc/cpuinfo")?;
        let line = info.lines().find(|l| l.starts_with("model name"))?;
        Some(line.split_once(':')?.1.trim().to_owned())
    } else if cfg!(target_os = "macos") {
        output("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else if cfg!(windows) {
        let key = r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0";
        let entry = output("reg", &["query", key, "/v", "ProcessorNameString"])?;
        Some(entry.split_once("REG_SZ")?.1.trim().to_owned())
    } else {
        None
    }
}

/// `bash 5.2`. Only shells that are known to answer `--version` are asked.
fn shell_version(shell: &Path) -> Option<String> {
    let name = shell.file_stem()?.to_str()?;
    if !matches!(name, "bash" | "zsh" | "fish") {
        return None;
    }
    let says = output(shell, &["--version"])?;
    let number = says
        .lines()
        .next()?
        .split_whitespace()
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))?;
    let mut parts = number.split(['.', '(', '-']);
    Some(format!("{name} {}.{}", parts.next()?, parts.next()?))
}

/// `3.1 / 8.0 GiB (39%)`, from KiB.
fn used(part: u64, total: u64, decimals: usize) -> String {
    let gib = |kib: u64| kib as f64 / (1024.0 * 1024.0);
    let percent = (part.saturating_mul(100) + total / 2) / total.max(1);
    format!(
        "{:.decimals$} / {:.decimals$} GiB ({percent}%)",
        gib(part),
        gib(total)
    )
}

/// `2 days, 3 hours`.
fn duration(seconds: u64) -> String {
    let count = |n: u64, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    let (days, hours) = (seconds / 86_400, seconds / 3600 % 24);
    let minutes = seconds / 60 % 60;
    match (days, hours) {
        (0, 0) => count(minutes, "minute"),
        (0, _) => format!("{}, {}", count(hours, "hour"), count(minutes, "minute")),
        _ => format!("{}, {}", count(days, "day"), count(hours, "hour")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug: a slow command, such as `lspci`, holds the window back.
    #[test]
    fn a_slow_value_is_left_out() {
        let started = Instant::now();
        let jobs = [(Field::Gpu, 2000u64), (Field::User, 0)]
            .into_iter()
            .map(|(field, ms)| {
                (field, move || {
                    thread::sleep(Duration::from_millis(ms));
                    Some("ready".to_owned())
                })
            });
        let values = gather(jobs, Duration::from_millis(100));
        assert_eq!(values.keys().copied().collect::<Vec<_>>(), [Field::User]);
        assert!(started.elapsed() < Duration::from_millis(1000));
    }
}
