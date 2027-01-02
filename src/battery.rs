// Only use stable aggregate fields of the AOSP BatteryStats checkin output.
// Never save the raw dump (it may contain personal information).
use crate::{
    adb::{clean, Device},
    ask, now, stamp, write_new,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Default, Serialize, Deserialize, Clone, Debug)]
struct Stats {
    start: u64,
    battery: u64,
    off: u64,
    awake: u64,
    drop_off: Option<u64>,
    drop_on: Option<u64>,
    radio: Option<u64>,
    idle: Option<u64>,
    locks: BTreeMap<u32, u64>,
}
fn parse(s: &str) -> Option<Stats> {
    let mut stats = Stats::default();
    for row in s.lines() {
        let v: Vec<_> = row.split(',').collect();
        if v.len() < 5 || v[2] != "l" {
            continue;
        }
        let get = |i: usize| v.get(i)?.trim().parse::<u64>().ok();
        match (v[1], v[3]) {
            ("0", "bt") => {
                stats.battery = get(5)?;
                stats.start = get(9)?;
                stats.off = get(10)?;
                stats.awake = get(11)?;
            }
            ("0", "dc") => {
                stats.drop_on = get(6);
                stats.drop_off = get(7);
            }
            ("0", "m") => {
                stats.radio = get(8);
                stats.idle = get(13);
            }
            (uid, "awl") => {
                if let (Ok(n), Some(ms)) = (uid.parse::<u32>(), get(4)) {
                    if ms > 0 {
                        stats.locks.insert(n, ms);
                    }
                }
            }
            _ => {}
        }
    }
    (stats.start > 0 && stats.awake <= stats.off && stats.off <= stats.battery).then_some(stats)
}
impl Stats {
    fn elapsed(&self, prev: &Stats) -> Result<Stats> {
        ensure!(
            self.start == prev.start,
            "Battery statistics reset during test. Start a new interval."
        );
        let diff = |x: u64, y: u64| x.checked_sub(y).context("Counters reset. Start again.");
        let delta = |x: Option<u64>, y: Option<u64>| x?.checked_sub(y?);
        let s = Stats {
            start: self.start,
            battery: diff(self.battery, prev.battery)?,
            off: diff(self.off, prev.off)?,
            awake: diff(self.awake, prev.awake)?,
            drop_on: delta(self.drop_on, prev.drop_on),
            drop_off: delta(self.drop_off, prev.drop_off),
            radio: delta(self.radio, prev.radio),
            idle: delta(self.idle, prev.idle),
            locks: self
                .locks
                .iter()
                .filter_map(|(id, ms)| {
                    Some((*id, ms.checked_sub(*prev.locks.get(id).unwrap_or(&0))?))
                })
                .collect(),
        };
        ensure!(
            s.awake <= s.off && s.off <= s.battery,
            "Inconsistent interval. Try again."
        );
        Ok(s)
    }
    fn summary(&self, apps: &str) -> String {
        let hours = |t: u64| t as f64 / 3600000.;
        let mut msg = format!(
            "On battery {:.2} h  |  screen off {:.2} h  |  screen on {:.2} h\n",
            hours(self.battery),
            hours(self.off),
            hours(self.battery - self.off)
        );
        if self.off >= 60_000 {
            let awake = self.awake as f64 * 100. / self.off as f64;
            msg += &format!(
                "Awake during screen-off time {awake:.1}% (includes legitimate background work)\n"
            );
            if self.off >= 7200000 && awake >= 20. {
                msg += "  Check wake locks, media, calls and syncing before tuning CPU clocks.\n";
            }
        }
        for (label, t, drop) in [
            ("Screen off", self.off, self.drop_off),
            ("Screen on", self.battery - self.off, self.drop_on),
        ] {
            if let Some(points) = drop {
                msg += &format!("{label} drop {points} percentage points");
                if t >= 3600000 && points > 0 {
                    msg += &format!("  ~{:.2} points/hour", points as f64 / hours(t));
                } else {
                    msg += "  (too short or below meter resolution)";
                }
                msg.push('\n');
            }
        }
        for (label, t) in [
            ("Deep Doze", self.idle),
            ("Mobile radio active", self.radio),
        ] {
            if let Some(ms) = t {
                msg += &format!("{label} {:.1} min\n", ms as f64 / 60000.);
            }
        }
        let mut locks: Vec<_> = self.locks.iter().filter(|(_, ms)| **ms >= 1000).collect();
        locks.sort_by_key(|(_, ms)| std::cmp::Reverse(**ms));
        if !locks.is_empty() {
            msg += "Longest partial wake locks per UID (can overlap, not a battery cost)\n";
        }
        for (uid, ms) in locks.into_iter().take(5) {
            let names: Vec<_> = apps
                .lines()
                .filter_map(|l| l.strip_prefix("package:")?.split_once(" uid:"))
                .filter(|(_, n)| n.trim().parse::<u32>().ok() == Some(*uid))
                .map(|(p, _)| clean(p))
                .take(2)
                .collect();
            let label = if names.is_empty() {
                format!("UID {uid}")
            } else {
                names.join(" / ")
            };
            msg += &format!("  {:6.1} min  {}\n", *ms as f64 / 60000., label);
        }
        msg
    }
}
fn read(d: &Device) -> Result<Stats> {
    let s = d.shell("dumpsys batterystats -c --charged | grep -E ',l,(bt|dc|m|awl),'")?;
    parse(&s).context("Unsupported or missing Android battery counters. No statistics were reset.")
}
fn packages(d: &Device) -> String {
    d.shell("pm list packages -U --user 0").unwrap_or_default()
}
pub fn available(d: &Device) -> bool {
    read(d).is_ok()
}
pub fn summary(d: &Device, private: bool) -> String {
    match read(d) {
        Ok(s) => s.summary(&if private { String::new() } else { packages(d) }),
        Err(_) => "Battery history unavailable on this ROM.\n".into(),
    }
}
#[derive(Serialize, Deserialize)]
struct Point {
    boot: String,
    start_time: u64,
    data: Stats,
}
#[derive(Serialize, Deserialize)]
struct Interval {
    start_time: u64,
    data: Stats,
}
pub fn measure(d: &Device, dir: &Path, begin: bool) -> Result<()> {
    let path = dir.join("baseline.json");
    d.require_identity()?;
    let id = d
        .shell("cat /proc/sys/kernel/random/boot_id")
        .unwrap_or_default();
    let boot = if id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        crate::adb::digest(&id)
    } else {
        let n = d
            .shell("settings get global boot_count")?
            .parse::<u64>()
            .context("Cannot verify reboot status on this ROM.")?;
        format!("count-{n}")
    };
    let point = Point {
        boot,
        start_time: now(),
        data: read(d)?,
    };
    if begin {
        if path.exists() {
            if ask("An interval is open. Type RESTART to archive it and begin again")? != "RESTART"
            {
                return Ok(());
            }
            fs::rename(&path, dir.join(format!("incomplete-{}.json", stamp())))?;
        }
        write_new(&path, &serde_json::to_vec(&point)?)?;
        println!("Started. Unplug now. For standby leave the screen off overnight. Reconnect to finish before charging or rebooting.");
    } else {
        let prev: Point = serde_json::from_slice(
            &fs::read(&path).context("Start a test on this device and ROM first.")?,
        )?;
        ensure!(
            point.boot == prev.boot,
            "Reboot detected. Restart the interval."
        );
        let delta = point.data.elapsed(&prev.data)?;
        ensure!(
            delta.battery > 0,
            "No time on battery yet. Unplug during the test."
        );
        let names = if d.personal().is_ok() {
            packages(d)
        } else {
            String::new()
        };
        let interval = Interval {
            start_time: prev.start_time,
            data: delta,
        };
        let mut msg = format!(
            "Interval starting {} (Unix seconds)\n{}",
            interval.start_time,
            interval.data.summary(&names)
        );
        if interval.data.battery < 3_600_000 {
            msg += "Short run. Use longer intervals for comparisons.\n";
        }
        let mut previous: Vec<_> = fs::read_dir(dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("interval-")
                    && p.extension().is_some_and(|x| x == "json")
            })
            .collect();
        previous.sort();
        if let Some(last) = previous.last() {
            if let Ok(last) = fs::read(last)
                .map_err(anyhow::Error::from)
                .and_then(|b| serde_json::from_slice::<Interval>(&b).map_err(Into::into))
            {
                if last.data.awake <= last.data.off && last.data.off <= last.data.battery {
                    msg += &format!(
                        "\nPrevious interval starting {}\n{}",
                        last.start_time,
                        last.data.summary(&names)
                    );
                }
            }
        }
        let output = dir.join(format!("interval-{}", stamp()));
        write_new(
            &output.with_extension("json"),
            &serde_json::to_vec_pretty(&interval)?,
        )?;
        write_new(&output.with_extension("txt"), msg.as_bytes())?;
        fs::remove_file(path)?;
        println!("{msg}\nSaved {}", output.with_extension("txt").display());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counter_math() {
        let text="9,0,l,bt,0,14400000,7200000,1,1,1765400000,10800000,540000,0\n9,0,l,dc,0,1,8,3,23,12\n9,10044,l,awl,600000,1000\n9,0,l,m,1,2,3,4,60000,2,2,2,2,90000";
        let a = parse(text).unwrap();
        let report = a.summary("package:org.example uid:10044");
        assert!(
            report.contains("5.0%")
                && report.contains("1.00 points/hour")
                && report.contains("8.00 points/hour")
                && report.contains("org.example")
                && report.contains("Deep Doze 1.5")
        );
        assert!(a.elapsed(&Stats::default()).is_err());
        assert!(a.elapsed(&a).unwrap().battery == 0);
        assert!(parse(&text.replace("540000", "99999999")).is_none());
        assert!(parse("Permission denied").is_none());
    }
}
