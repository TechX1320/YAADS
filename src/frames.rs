use crate::{adb::Device, ask, stamp, write_new};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

fn launcher(response: &str) -> Option<&str> {
    let (name, _) = response.lines().last()?.trim().split_once('/')?;
    (name.contains('.')
        && name.len() < 180
        && name.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        }))
    .then_some(name)
}
#[derive(Debug, PartialEq)]
struct Frames {
    start: u64,
    total: u64,
    late: u64,
}
fn parse(s: &str) -> Option<Frames> {
    let get = |key: &str| {
        s.lines()
            .find_map(|l| l.trim().strip_prefix(key))?
            .split_whitespace()
            .next()?
            .trim_end_matches("ns")
            .parse()
            .ok()
    };
    Some(Frames {
        start: get("Stats since:")?,
        total: get("Total frames rendered:")?,
        late: get("Janky frames:")?,
    })
}
#[derive(Serialize, Deserialize)]
struct Sample {
    total: u64,
    late: u64,
}
impl Sample {
    fn text(&self) -> String {
        format!(
            "{} of {} frames janky ({:.1}%)",
            self.late,
            self.total,
            self.late as f64 * 100. / self.total as f64
        )
    }
}
fn interval(a: &Frames, b: &Frames) -> Result<Sample> {
    ensure!(
        a.start == b.start && b.total > a.total && b.late >= a.late,
        "No new frames, or renderer restarted. Return Home and try again."
    );
    let sample = Sample {
        total: b.total - a.total,
        late: b.late - a.late,
    };
    ensure!(sample.late <= sample.total, "Inconsistent frame counters.");
    Ok(sample)
}
pub fn available(d: &Device) -> bool {
    let raw = d.shell("cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME");
    raw.as_ref()
        .ok()
        .and_then(|s| launcher(s))
        .and_then(|name| d.shell(&format!("dumpsys gfxinfo {name}")).ok())
        .and_then(|out| parse(&out))
        .is_some_and(|f| f.total > 0 && f.late <= f.total)
}
pub fn measure(d: &Device, dir: &Path) -> Result<()> {
    let raw=d.shell("cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME")?;
    let name = launcher(&raw).context("Could not identify the Home launcher.")?;
    let read = || -> Result<Frames> {
        parse(&d.shell(&format!("dumpsys gfxinfo {name}"))?)
            .context("Launcher does not expose frame counters. Unlock and return to Home.")
    };
    println!("Home-screen smoothness test. Use the same refresh rate, swipe pattern and screen panel each run.");
    if ask("Go Home, then type START to begin")? != "START" {
        return Ok(());
    }
    let before = read()?;
    ask("Swipe between home pages or open and close the drawer 10 times. Press Enter when done")?;
    let sample = interval(&before, &read()?)?;
    let prefix = format!("frames-{}-", &crate::adb::digest(name)[..12]);
    let mut earlier: Vec<_> = fs::read_dir(dir)?
        .flatten()
        .map(|x| x.path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&prefix)
                && p.extension().is_some_and(|e| e == "json")
        })
        .collect();
    earlier.sort();
    println!("This run   {}", sample.text());
    if let Some(last) = earlier.last() {
        let prev: Sample = serde_json::from_slice(&fs::read(last)?)?;
        if prev.total > 0 && prev.late <= prev.total {
            println!("Previous   {}", prev.text());
        }
    }
    if sample.total < 100 {
        println!("Small sample. Repeat with more swipes.");
    }
    write_new(
        &dir.join(format!("{prefix}{}.json", stamp())),
        &serde_json::to_vec(&sample)?,
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_injection() {
        assert_eq!(launcher("Name\ncom.test/.Home"), Some("com.test"));
        for x in [
            "x;id/.Foo",
            "x.e && id/.Home",
            "-k.android/.Home",
            "x.\nfoo",
        ] {
            assert!(launcher(x).is_none());
        }
    }
    #[test]
    fn measurement() {
        let a =
            parse("Stats since: 123ns\nTotal frames rendered: 10\nJanky frames: 2 (20%)").unwrap();
        let b = Frames {
            start: 123,
            total: 210,
            late: 8,
        };
        assert_eq!(
            interval(&a, &b).unwrap().text(),
            "6 of 200 frames janky (3.0%)"
        );
        assert!(interval(&b, &a).is_err());
        assert!(interval(&a, &Frames { start: 124, ..b }).is_err());
    }
}
