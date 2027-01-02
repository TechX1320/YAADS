use crate::{adb::Device, ask, write_new};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

struct Rule {
    id: &'static str,
    space: &'static str,
    key: &'static str,
    target: &'static str,
    risk: &'static str,
    trade: &'static str,
}
static RULES:&[Rule]=&[
 Rule{id:"sleep",space:"system",key:"screen_off_timeout",target:"30000",risk:"1/5",trade:"Sleep after 30 seconds of inactivity. May interrupt reading."},
 Rule{id:"aod",space:"secure",key:"doze_always_on",target:"0",risk:"1/5",trade:"Turn off the always-on clock. Check the lock screen afterward."},
 Rule{id:"adaptive",space:"system",key:"min_refresh_rate",target:"60.0",risk:"2/5",trade:"Allow 60 Hz at idle while keeping the current peak for scrolling. ROM may override."},
 Rule{id:"peak",space:"system",key:"peak_refresh_rate",target:"60.0",risk:"2/5",trade:"Limit peak to 60 Hz. Less fluid scrolling. Skip if smoothness matters."},
 Rule{id:"wifi",space:"global",key:"wifi_scan_always_enabled",target:"0",risk:"2/5",trade:"Stop Wi-Fi scanning when Wi-Fi is off. May reduce location accuracy for all users."},
 Rule{id:"ble",space:"global",key:"ble_scan_always_enabled",target:"0",risk:"2/5",trade:"Stop BLE scans when Bluetooth is off. Can affect location and nearby devices for all users."},
];
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub id: String,
    before: String,
}
fn number(value: &str) -> Option<f64> {
    if value.len() > 12 || !value.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    value.parse::<f64>().ok().filter(|n| n.is_finite())
}
impl Rule {
    fn eligible(&self, value: &str) -> bool {
        match self.id {
            "sleep" => value
                .parse::<u32>()
                .is_ok_and(|v| v > 30000 && v <= 86_400_000),
            "adaptive" | "peak" => number(value).is_some_and(|n| n > 60.0 && n <= 480.0),
            _ => value == "1",
        }
    }
    fn read(&self, d: &Device) -> Result<String> {
        d.shell(&format!(
            "settings --user 0 get {} {}",
            self.space, self.key
        ))
    }
    fn set(&self, d: &Device, v: &str) -> Result<()> {
        ensure!(
            self.eligible(v) || v == self.target,
            "Invalid settings value."
        );
        let out = d.shell(&format!(
            "settings --user 0 put {} {} {v}",
            self.space, self.key
        ))?;
        ensure!(out.is_empty(), "ROM refused write.");
        ensure!(
            self.read(d)? == v,
            "Readback failed. Use Restore to inspect saved state."
        );
        Ok(())
    }
}
impl Choice {
    fn rule(&self) -> Result<&'static Rule> {
        RULES
            .iter()
            .find(|r| r.id == self.id && r.eligible(&self.before))
            .context("Invalid backup or unknown rule")
    }
    pub fn description(&self) -> String {
        let r = self.rule().expect("checked choice");
        format!(
            "[{}] {}   {} -> {}   {}",
            r.risk, r.key, self.before, r.target, r.trade
        )
    }
}
pub fn inspect(d: &Device) -> (Vec<Choice>, String) {
    let mut options = Vec::new();
    let mut report = String::new();
    let values: Vec<_> = RULES
        .iter()
        .map(|r| r.read(d).unwrap_or_default())
        .collect();
    let min = number(&values[2]);
    let peak = number(&values[3]);
    for (r, value) in RULES.iter().zip(&values) {
        let available = number(value).is_some();
        report += &format!(
            "  {} = {}\n",
            r.key,
            if available {
                value
            } else {
                "default or unavailable"
            }
        );
        if !r.eligible(value) {
            continue;
        }
        if r.id == "peak" && !min.is_some_and(|n| n <= 60.0) {
            continue;
        }
        if r.id == "adaptive" && peak.is_some_and(|n| n < min.unwrap_or(60.0)) {
            continue;
        }
        options.push(Choice {
            id: r.id.into(),
            before: value.clone(),
        });
    }
    (options, report)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    device: String,
    build: String,
    change: Choice,
}
pub fn apply(d: &Device, dir: &Path, choice: Choice) -> Result<()> {
    let rule = choice.rule()?;
    let path = dir.join(format!("undo-{}.json", choice.id));
    ensure!(
        !path.exists(),
        "Restore the existing backup for this setting first."
    );
    println!(
        "{}\nThis setting persists across reboots. Undo with Restore before changing ROM.",
        choice.description()
    );
    if ask("Type APPLY to change just this setting")? != "APPLY" {
        return Ok(());
    }
    d.guard()?;
    ensure!(
        inspect(d).0.contains(&choice),
        "Setting or prerequisites changed. Rescan."
    );
    let record = Record {
        device: d.serial_key.clone(),
        build: d.build.clone(),
        change: choice,
    };
    write_new(&path, &serde_json::to_vec_pretty(&record)?)?;
    if let Err(e) = rule.set(d, rule.target) {
        if d.guard().is_ok() {
            match rule.read(d) {
                Ok(now) if now == record.change.before => println!("Original value verified."),
                Ok(now) if now == rule.target && rule.set(d, &record.change.before).is_ok() => {
                    println!("Rolled back and verified.")
                }
                _ => println!("State uncertain. Reconnect and check Restore."),
            }
        }
        anyhow::bail!("Patch failed. Backup retained for Restore. {e}");
    }
    println!(
        "Verified {} = {}. Backup {}",
        rule.key,
        rule.target,
        path.display()
    );
    Ok(())
}
pub fn restore(d: &Device, dir: &Path) -> Result<()> {
    let mut found = false;
    for rule in RULES.iter().rev() {
        let path = dir.join(format!("undo-{}.json", rule.id));
        if !path.exists() {
            continue;
        }
        found = true;
        let r: Record = serde_json::from_slice(&fs::read(&path)?)?;
        ensure!(
            r.device == d.serial_key && r.build == d.build && r.change.rule()?.id == rule.id,
            "Device, build or backup mismatch. Nothing else changed."
        );
        let before = &r.change.before;
        let live = rule.read(d)?;
        if live != rule.target && live != *before {
            println!(
                "Skipped {}. Value changed outside YAADS. Backup kept.",
                rule.key
            );
            continue;
        }
        println!("{}    {} -> {}", rule.key, live, before);
        if ask("Type RESTORE to restore this setting and retire its backup")? != "RESTORE" {
            continue;
        }
        d.guard()?;
        ensure!(rule.read(d)? == live, "Setting changed. Backup retained.");
        if live != *before {
            if rule.id == "adaptive" {
                let peak = RULES[3].read(d)?;
                if number(&peak).is_some_and(|p| p < number(before).unwrap_or_default()) {
                    println!("Skipped. Restore the peak refresh rate before raising the minimum.");
                    continue;
                }
            }
            rule.set(d, before)?;
        }
        fs::remove_file(path)?;
        println!("Verified original value.");
    }
    if !found {
        println!("No active display or scanning backups. Checking app backups next. CPU trials clear on reboot. Disable any YAADS module in Magisk before rebooting.")
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_inputs() {
        for v in [
            "null", "", "0;reboot", "-1", "NaN", "1.0\n", "120$(id)", "1e2",
        ] {
            assert!(!RULES.iter().any(|r| r.eligible(v)))
        }
        assert!(RULES[0].eligible("60000"));
        assert!(!RULES[0].eligible("15000"));
        assert!(RULES[2].eligible("120.0"));
    }
}
