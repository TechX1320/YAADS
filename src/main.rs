mod adb;
mod apps;
mod battery;
mod frames;
mod root;
mod scan;
mod screen;
mod settings;
use adb::Device;
use anyhow::{bail, ensure, Context, Result};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn stamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{}-{:03}-{}",
        elapsed.as_secs(),
        elapsed.subsec_millis(),
        std::process::id()
    )
}
fn write_new(path: &Path, data: &[u8]) -> Result<()> {
    let mut file = File::create_new(path).with_context(|| {
        format!(
            "Cannot create {}. Keep existing backups and check file permissions.",
            path.display()
        )
    })?;
    file.write_all(data)?;
    file.sync_all()?;
    Ok(())
}
fn ask(prompt: &str) -> Result<String> {
    print!("{prompt} > ");
    io::stdout().flush()?;
    let mut v = String::new();
    io::stdin().read_line(&mut v)?;
    Ok(v.trim().to_string())
}
fn pick(n: usize, prompt: &str) -> Result<Option<usize>> {
    let raw = ask(prompt)?;
    if raw.is_empty() {
        return Ok(None);
    }
    let index: usize = raw.parse().context("Expected a number")?;
    ensure!((1..=n).contains(&index), "Invalid selection");
    Ok(Some(index - 1))
}
fn base_dir() -> Result<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA missing")?)
            .join("YAADS/Studio")
    } else {
        env::current_dir()?.join("YAADS-data")
    };
    Ok(base)
}
fn directory(d: &Device) -> Result<PathBuf> {
    let dir = base_dir()?
        .join(&d.serial_key[..20])
        .join(d.build.get(..20).unwrap_or("unknown"));
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
fn action(cmd: &str, d: &Device, dir: &Path) -> Result<()> {
    match cmd {
        "c" | "C" | "check" => scan::check(d),
        "i" | "I" | "root-info" => root::menu(d, dir, true),
        "5" | "frames" => {
            d.require_identity()?;
            frames::measure(d, dir)
        }
        "1" | "scan" => scan::scan(d, dir, false),
        "2" | "family" => scan::scan(d, dir, true),
        "3" | "start" => battery::measure(d, dir, true),
        "4" | "finish" => battery::measure(d, dir, false),
        "6" | "tune" | "7" | "apps" | "8" | "restore" | "r" | "R" | "root" => {
            d.guard()?;
            println!("Only continue on your own unmanaged, unsupervised device. For shared or children's devices use Family scan.");
            if ask("Type PERSONAL to continue")? != "PERSONAL" {
                return Ok(());
            }
            match cmd {
                "6" | "tune" => {
                    let (choices, values) = settings::inspect(d);
                    println!("{values}");
                    if choices.is_empty() {
                        println!("No eligible changes.");
                        return Ok(());
                    }
                    for (i, c) in choices.iter().enumerate() {
                        println!("  {}. {}", i + 1, c.description());
                    }
                    if let Some(i) = pick(choices.len(), "Choose one setting or Enter to cancel")? {
                        settings::apply(d, dir, choices[i].clone())?
                    }
                    Ok(())
                }
                "7" | "apps" => apps::menu(d, dir),
                "8" | "restore" => {
                    settings::restore(d, dir)?;
                    apps::restore(d, dir)
                }
                _ => root::menu(d, dir, false),
            }
        }
        _ => bail!("Unknown option. Use yaads --help."),
    }
}
const MENU: &str = "
  Inspect without root
    C   Blind compatibility check (read only, shareable)
    1   Scan and save a local report
    2   Family scan (read only, no app names)
    3   Start an unplugged test
    4   Finish test and compare to previous run
    5   Measure launcher smoothness

  Personal devices
    6   Tune one setting              [1-2/5]
    7   Review optional apps          [2-3/5]
    8   Restore settings or apps
    I   Read-only root inspection (no changes)
    R   Optional root tools, trial or Magisk ZIP  [3-4/5]

  Enter   Quit";
fn main() -> Result<()> {
    println!(
        "YAADS {}   |   Android device toolkit",
        env!("CARGO_PKG_VERSION")
    );
    let args: Vec<_> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str);
    if matches!(cmd, Some("--help" | "help" | "-h")) {
        println!("yaads [no-root | check | scan | family | start | finish | frames | tune | apps | restore | root-info | root]\nConnect via USB. Without arguments, open the menu. No writes without confirmation.{MENU}");
        return Ok(());
    }
    ensure!(args.len() <= 1, "Use yaads --help");
    let no_root = cmd == Some("no-root");
    let mut d = Device::connect(None)?;
    if cmd == Some("check") {
        return scan::check(&d);
    }
    let dir = directory(&d)?;
    println!("{}\nFiles  {}", d.describe(), dir.display());
    if d.shell("id -u").as_deref().ok() == Some("0") {
        if no_root {
            bail!("ADB already has root. Run adb unroot and reconnect before using No-root mode.")
        }
        println!("Warning: adbd is already running as root. Run adb unroot and reconnect for an ordinary shell.");
    }
    if let Some(c) = cmd.filter(|_| !no_root) {
        return action(c, &d, &dir);
    }
    loop {
        if no_root {
            println!("No-root mode");
            for line in MENU
                .lines()
                .filter(|s| !s.contains("Magisk") && !s.contains("root inspection"))
            {
                println!("{line}");
            }
        } else {
            println!("{MENU}");
        }
        let cmd = ask("Select")?;
        if matches!(cmd.as_str(), "" | "q" | "Q" | "0") {
            return Ok(());
        }
        if no_root && matches!(cmd.as_str(), "r" | "R" | "root" | "i" | "I" | "root-info") {
            println!("Root tools are disabled in this mode.");
            continue;
        }
        // Re-bind a reconnected USB transport after an unplugged test.
        let fresh = match Device::connect(Some(&d.serial_key)) {
            Ok(device) => device,
            Err(e) => {
                println!("Could not reconnect. {e:#} Select the option again when ready.");
                continue;
            }
        };
        ensure!(
            fresh.serial_key == d.serial_key && fresh.build == d.build,
            "Device or build changed. Restart YAADS."
        );
        if no_root {
            ensure!(
                fresh.shell("id -u")? == "2000",
                "No-root mode requires the standard ADB shell."
            );
        }
        d = fresh;
        if let Err(e) = action(&cmd, &d, &dir) {
            println!("Stopped. {e:#}");
        }
    }
}
