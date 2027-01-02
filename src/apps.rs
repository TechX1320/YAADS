use crate::{adb::Device, ask, pick, write_new};
use anyhow::{ensure, Context, Result};
use std::{fs, path::Path};

struct Group(&'static str, &'static str);
// Deliberately narrow. No matching by substring, manufacturer or package prefix.
static GROUPS:&[Group]=&[
 Group("3/5   Amazon apps. Disabling a selected app stops its backups, content, voice services or widgets.",
 "com.amazon.alphafirstrun com.amazon.avod.thirdpartyclient com.amazon.clouddrive.photos com.amazon.dee.app com.amazon.device.information.provider com.amazon.kindle com.amazon.mp3 com.amazon.mShop.android.shopping com.amazon.widgets com.audible.application com.motorola.motoalexa"),
 Group("3/5   Meta preload services. Can interrupt app provisioning and updates.",
 "com.facebook.appmanager com.facebook.services com.facebook.system"),
 Group("2/5   Optional Samsung apps. Can remove tips or AR features.",
 "com.samsung.android.app.tips com.samsung.android.arzone com.samsung.android.aremoji"),
 Group("2/5   Motorola support. Disabling affects vendor diagnostics.",
 "com.motorola.motocare com.motorola.motocare.internal com.motorola.bug2go")
];
fn catalog() -> impl Iterator<Item = (&'static str, &'static str)> {
    GROUPS
        .iter()
        .flat_map(|Group(trade, p)| p.split_whitespace().map(move |s| (s, *trade)))
}
pub fn matches(d: &Device) -> Result<Vec<(&'static str, &'static str)>> {
    let enabled = d.shell("pm list packages -s -e --user 0")?;
    ensure!(
        enabled.lines().any(|x| x.trim() == "package:android"),
        "App inventory unavailable"
    );
    Ok(catalog()
        .filter(|(name, _)| {
            enabled
                .lines()
                .any(|s| s.trim().strip_prefix("package:") == Some(*name))
        })
        .collect())
}
fn state(d: &Device, name: &str) -> Result<u8> {
    let dump = d.shell(&format!("dumpsys package {name}"))?;
    let row = dump
        .lines()
        .find(|l| l.trim_start().starts_with("User 0:"))
        .context("No state for owner")?;
    let val = row
        .split_whitespace()
        .find_map(|s| s.strip_prefix("enabled="))
        .context("Cannot verify package state")?
        .parse()?;
    ensure!(
        row.contains("installed=true")
            && !row.contains("hidden=true")
            && !row.contains("suspended=true"),
        "Package unavailable or suspended."
    );
    Ok(val)
}
fn set(d: &Device, name: &str, new: u8) -> Result<()> {
    let verb = match new {
        0 => "default-state",
        1 => "enable",
        3 => "disable-user",
        _ => anyhow::bail!("Unsupported state"),
    };
    d.shell(&format!("pm {verb} --user 0 {name}"))?;
    ensure!(state(d, name)? == new, "Package state did not verify.");
    Ok(())
}
pub fn menu(d: &Device, dir: &Path) -> Result<()> {
    let list = matches(d)?;
    if list.is_empty() {
        println!("No optional system packages matched. YAADS skips unknown packages.");
        return Ok(());
    }
    for (i, (name, why)) in list.iter().enumerate() {
        println!("  {}. {}\n     [{}]", i + 1, name, why);
    }
    let Some(idx) = pick(list.len(), "Choose one package or Enter to cancel")? else {
        return Ok(());
    };
    let (name, trade) = list[idx];
    let old = state(d, name)?;
    ensure!(old <= 1, "Unexpected enable state.");
    let file = dir.join(format!("app-{name}.json"));
    println!("{name}    {trade}\nDisables for user 0, preserving data. Undo using Restore.");
    if ask("Type DISABLE to proceed")? != "DISABLE" {
        return Ok(());
    }
    d.guard()?;
    ensure!(
        matches(d)?.contains(&list[idx]) && state(d, name)? == old,
        "Package changed. Rescan."
    );
    write_new(
        &file,
        &serde_json::to_vec(&(&d.serial_key, &d.build, name, old))?,
    )?;
    if let Err(e) = set(d, name, 3) {
        if d.guard().is_ok() && state(d, name).ok() == Some(3) && set(d, name, old).is_ok() {
            println!("Original state restored.")
        }
        anyhow::bail!("Could not verify. Backup retained for Restore. {e}");
    }
    println!("Verified disabled. Use Restore to undo.");
    Ok(())
}
pub fn restore(d: &Device, dir: &Path) -> Result<()> {
    for (name, _) in catalog() {
        let file = dir.join(format!("app-{name}.json"));
        if !file.exists() {
            continue;
        }
        let (key, build, app, old): (String, String, String, u8) =
            serde_json::from_slice(&fs::read(&file)?)?;
        ensure!(
            key == d.serial_key && build == d.build && app == name && old <= 1,
            "Invalid app backup."
        );
        let live = state(d, name)?;
        if live != old && live != 3 {
            println!("Skipped manually changed {name}");
            continue;
        }
        println!("Restore {name} to state {old} (0 default, 1 enabled).");
        if ask("Type RESTORE to proceed")? != "RESTORE" {
            continue;
        }
        d.guard()?;
        ensure!(state(d, name)? == live, "State changed.");
        if live != old {
            set(d, name, old)?;
        }
        fs::remove_file(file)?;
        println!("Verified {name}.");
    }
    Ok(())
}
