use crate::{
    adb::{clean, Device},
    ask, now, pick,
};
use anyhow::{ensure, Context, Result};
use std::{fs::File, io::Write, path::Path};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};
const BIND: &str = include_str!("module/bind.sh");
const PROBE: &str = include_str!("module/probe.sh");
const CAP: &str = include_str!("module/cap.sh");
const STATUS:&str="if [ -f /data/adb/modules/yaads_efficiency/status.txt ]; then cat /data/adb/modules/yaads_efficiency/status.txt; else echo 'No status'; fi";
const MAGISK: &str = "command -v magisk >/dev/null 2>&1 && magisk -V";
struct Root<'a> {
    phone: &'a Device,
    daemon: bool,
}
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}
impl Root<'_> {
    fn cmd(&self, script: &str) -> Result<String> {
        if self.daemon {
            self.phone.shell(script)
        } else {
            self.phone.shell(&format!("su -c {}", quote(script)))
        }
    }
    fn identity(&self) -> Result<String> {
        let token = self.cmd(&format!("{BIND}\nyaads_identity"))?;
        ensure!(
            token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()),
            "Cannot verify hardware/build identity. No module created."
        );
        Ok(token)
    }
    fn list(&self) -> Result<Vec<Policy>> {
        let sample = self.cmd(PROBE)?;
        let rows: Vec<_> = sample.lines().filter_map(Policy::parse).collect();
        ensure!(
            !rows.is_empty(),
            "No readable CPUFreq policies. Kernel changes unavailable."
        );
        Ok(rows)
    }
}
#[derive(Debug, PartialEq, Clone)]
struct Policy {
    id: u16,
    min: u32,
    max: u32,
    hw: u32,
    steps: Vec<u32>,
    governor: String,
}
impl Policy {
    fn parse(row: &str) -> Option<Self> {
        let mut it = row.split('|');
        let id = it.next()?.parse().ok()?;
        let min = it.next()?.parse().ok()?;
        let max = it.next()?.parse().ok()?;
        let hw = it.next()?.parse().ok()?;
        let mut steps = it
            .next()?
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<Vec<u32>, _>>()
            .ok()?;
        steps.sort_unstable();
        steps.dedup();
        let governor = clean(it.next()?);
        if it.next().is_some() || id > 255 || min == 0 || min > max || max > hw || hw > 10_000_000 {
            return None;
        }
        Some(Self {
            id,
            min,
            max,
            hw,
            steps,
            governor,
        })
    }
    fn candidate(&self) -> Option<Cap> {
        if self.hw != self.max || self.steps.len() < 3 || self.steps.last() != Some(&self.hw) {
            return None;
        }
        let next = self.steps[self.steps.len() - 2];
        if next <= self.min || next * 100 < self.max * 85 {
            return None;
        }
        Some(Cap {
            id: self.id,
            old: self.max,
            new: next,
        })
    }
}
#[derive(PartialEq, Debug)]
struct Cap {
    id: u16,
    old: u32,
    new: u32,
}
impl Cap {
    fn fill(&self, text: &str, token: &str) -> String {
        text.replace("@BIND@", BIND)
            .replace("@CAP@", CAP)
            .replace("@HASH@", token)
            .replace("@ID@", &self.id.to_string())
            .replace("@MAX@", &self.old.to_string())
            .replace("@NEW@", &self.new.to_string())
            .replace("\r\n", "\n")
    }
    fn module(&self, dir: &Path, token: &str, screen: bool) -> Result<()> {
        ensure!(
            token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid binding."
        );
        let (label, mode, script) = if screen {
            (
                "screen",
                "while non-interactive",
                include_str!("module/screen.sh"),
            )
        } else {
            ("fixed", "once after boot", include_str!("module/once.sh"))
        };
        let dest = dir.join(format!("YAADS-{label}-policy{}-{}.zip", self.id, now()));
        let prop=format!("id=yaads_efficiency\nname=YAADS Efficiency | {label} CPU policy {}\nversion={}\nversionCode=20001\nauthor=TechX1320\ndescription=Limit policy {} to {} kHz {mode} on this device and build. Disable and reboot to undo.\n",self.id,env!("CARGO_PKG_VERSION"),self.id,self.new);
        let mut archive = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (path, content) in [
            ("module.prop", prop),
            (
                "customize.sh",
                self.fill(include_str!("module/customize.sh"), token)
                    .replace("@MODE@", mode),
            ),
            (
                "service.sh",
                self.fill(
                    &include_str!("module/service.sh").replace("@MODE_SCRIPT@", script),
                    token,
                ),
            ),
            ("skip_mount", String::new()),
        ] {
            archive.start_file(
                path,
                SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Stored)
                    .unix_permissions(if path.ends_with(".sh") { 0o755 } else { 0o644 }),
            )?;
            archive.write_all(content.as_bytes())?;
        }
        let zip = archive.finish()?.into_inner();
        let mut file = File::create_new(&dest)?;
        file.write_all(&zip)?;
        file.sync_all()?;
        println!("Saved {}\nNothing installed. After a successful trial, copy the ZIP to this device. Magisk > Modules > Install from storage. Reboot and check Root status. Disable/remove and reboot to undo.",dest.display());
        Ok(())
    }
}
pub fn menu(d: &Device, dir: &Path) -> Result<()> {
    d.guard()?;
    println!("Root inspection uses existing uid 0 or requests temporary Shell access through su. No automatic rooting. Revoke Shell access afterward.");
    if ask("Type ROOT to inspect")? != "ROOT" {
        return Ok(());
    }
    let r = Root {
        phone: d,
        daemon: d.shell("id -u")? == "0",
    };
    ensure!(
        r.cmd("id -u")
            .context("Root denied or unavailable. Use the regular scan.")?
            == "0",
        "Root denied."
    );
    let magisk = r.cmd(MAGISK).ok().and_then(|v| v.parse::<u32>().ok());
    println!(
        "Magisk {} | YAADS module {}",
        magisk
            .map(|x| x.to_string())
            .unwrap_or_else(|| "unconfirmed".into()),
        clean(&r.cmd(STATUS).unwrap_or_default())
    );
    let diag = r.cmd(include_str!("module/inspect.sh")).unwrap_or_default();
    for line in diag.lines().take(6) {
        println!("{}", clean(line));
    }
    if diag.contains("Wakeup count:") {
        println!("Kernel counts are cumulative. They do not measure energy usage.");
    }
    let rows = r.list()?;
    let mut options = vec![];
    for p in &rows {
        println!(
            "policy{}   {}-{} kHz   {}   {} steps",
            p.id,
            p.min,
            p.max,
            p.governor,
            p.steps.len()
        );
        if let Some(cap) = p.candidate() {
            options.push(cap);
        }
    }
    if options.is_empty() {
        println!("No complete, uncapped policy with a small next step. Skipping.");
        return Ok(());
    }
    println!("\n[3/5] Temporary CPU trial   [4/5] Persistent Magisk module\nLower one maximum by one listed step. May make tasks slower or use more energy. Does little for standby. A ROM can override it.");
    for (i, c) in options.iter().enumerate() {
        println!("  {}. policy{}   {} -> {} kHz", i + 1, c.id, c.old, c.new);
    }
    let Some(i) = pick(options.len(), "Policy number or Enter to leave")? else {
        return Ok(());
    };
    let cap = &options[i];
    let action = ask("TRIAL = now until reboot, MODULE = fixed ZIP, SCREEN = screen-off ZIP")?;
    if !matches!(action.as_str(), "TRIAL" | "MODULE" | "SCREEN") {
        return Ok(());
    }
    d.guard()?;
    ensure!(
        r.list()?
            .iter()
            .filter_map(Policy::candidate)
            .any(|v| v == *cap),
        "CPU policy changed. Rescan."
    );
    if action == "TRIAL" {
        let script = cap.fill("@CAP@\nyaads_cap && echo VERIFIED", "");
        println!(
            "Testing policy{}. Reboot to undo even if verification fails.",
            cap.id
        );
        ensure!(
            r.cmd(&script)? == "VERIFIED",
            "Unverified. Reboot to clear trial."
        );
        ensure!(
            r.list()?.iter().any(|v| v.id == cap.id && v.max == cap.new),
            "Limit overridden. Reboot to clear trial."
        );
        println!(
            "Limit read back successfully. Compare under load. Reboot before making a module."
        );
    } else {
        ensure!(
            magisk.is_some() && d.shell("dpm list-owners")? == "no owners",
            "Module requires detected Magisk and an unambiguous owner check."
        );
        let screen = action == "SCREEN";
        if screen {
            println!("Experimental. Android sleep events lower the ceiling. Wake events restore it. A resident listener adds overhead and may miss events. Avoid other clock tools.");
            if ask("Turn the screen off for five seconds, unlock, then type CHECK")? != "CHECK" {
                return Ok(());
            }
            d.guard()?;
            let wake = r.cmd("dumpsys power | grep -m1 -E '^[[:space:]]*mWakefulness='")?;
            let events =
                r.cmd("logcat -b events -v raw -d -s power_screen_state:I | tail -n 12")?;
            let transitions: Vec<_> = events
                .lines()
                .filter_map(|l| {
                    if l.starts_with("[0,") {
                        Some(0)
                    } else if l.starts_with("[1,") {
                        Some(1)
                    } else {
                        None
                    }
                })
                .collect();
            ensure!(wake=="mWakefulness=Awake" && transitions.ends_with(&[0,1]),"Could not confirm both power events and current wake state. No screen ZIP created.");
            ensure!(
                r.list()?
                    .iter()
                    .filter_map(Policy::candidate)
                    .any(|v| v == *cap),
                "CPU limit changed during test. Rescan."
            );
        }
        cap.module(dir, &r.identity()?, screen)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_step() {
        let p = Policy::parse("7|300000|2841600|2841600|2841600 2745600 300000|schedutil").unwrap();
        assert_eq!(p.candidate().unwrap().new, 2745600);
        for s in [
            "3|2|400|400|2 3 400|x",
            "7|1|4|5|1 3 4 5|x",
            "1|3|4|4||x",
            "2|1|8|8|1 5 7|g",
        ] {
            assert!(Policy::parse(s).unwrap().candidate().is_none())
        }
        assert!(Policy::parse("7;id|1|5|5|1 4 5|x").is_none());
        assert_eq!(quote("a'b"), "'a'\"'\"'b'");
    }
}
