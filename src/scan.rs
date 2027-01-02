use crate::{
    adb::{clean, Device},
    apps, battery, settings, stamp, write_new,
};
use anyhow::Result;
use std::path::Path;
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn field<'a>(s: &'a str, k: &str) -> Option<&'a str> {
    s.lines()
        .filter_map(|line| line.trim().split_once(':'))
        .find(|(name, _)| *name == k)
        .map(|(_, v)| v.trim())
}
fn item(s: &str, k: &str) -> String {
    field(s, k).map(clean).unwrap_or_else(|| "n/a".into())
}
fn read(d: &Device, cmd: &str) -> String {
    d.shell(cmd).unwrap_or_default()
}
fn report_html(sections: &[(&str, String)]) -> String {
    let mut body = String::from(include_str!("report.html"));
    for (name, text) in sections {
        body += &format!(
            "<section><h2>{}</h2><pre>{}</pre></section>",
            escape(name),
            escape(text.trim())
        );
    }
    body += "</main></body></html>";
    body
}
// Share this report for blind compatibility testing. All text is from a fixed
// vocabulary, so device strings, serial, package names, UIDs and raw errors
// cannot accidentally enter the file.
pub fn check(d: &Device) -> Result<()> {
    anyhow::ensure!(
        d.shell("id -u")? == "2000",
        "Check requires ordinary ADB. Run adb unroot and reconnect."
    );
    let mut report = format!(
        "YAADS {} blind compatibility report\nNo settings changed. No root requested.\n",
        env!("CARGO_PKG_VERSION")
    );
    let mut record = |name: &str, ok: bool| {
        report += &format!(
            "{} = {}\n",
            name,
            if ok { "available" } else { "unavailable" }
        );
    };
    record("USB and build identity", d.require_identity().is_ok());
    record(
        "Battery level",
        field(&read(d, "dumpsys battery"), "level")
            .is_some_and(|x| x.parse::<u32>().is_ok_and(|n| n <= 100)),
    );
    record(
        "Memory totals",
        field(&read(d, "cat /proc/meminfo"), "MemTotal").is_some(),
    );
    record(
        "Data storage",
        read(d, "df -k /data").lines().any(|l| {
            l.split_whitespace().any(|s| {
                s.strip_suffix('%')
                    .is_some_and(|s| s.parse::<u32>().is_ok_and(|n| n <= 100))
            })
        }),
    );
    record("Battery history", battery::available(d));
    record("Launcher counters", crate::frames::available(d));
    record(
        "Explicit owner status",
        d.owners().is_ok_and(|v| {
            v.eq_ignore_ascii_case("no owners")
                || v == "0 owners"
                || v == "no owners (validated empty list)"
                || v == "no policy service or admin feature"
        }),
    );
    let (choices, _) = settings::inspect(d);
    report += &format!("Candidate settings (not applied) = {}\n", choices.len());
    let dir = crate::base_dir()?.join("Feedback");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("Blind-{}.txt", stamp()));
    write_new(&file, report.as_bytes())?;
    println!("{report}\nShare only the contents of {}", file.display());
    Ok(())
}
pub fn scan(d: &Device, dir: &Path, family: bool) -> Result<()> {
    let policy = if family {
        Some("Family scan selected. App names omitted by request.".into())
    } else {
        d.personal().err().map(|e| e.to_string())
    };
    let private = policy.is_some();
    let b = read(d, "dumpsys battery");
    let ram = read(d, "cat /proc/meminfo");
    let df = read(d, "df -k /data");
    let temp = field(&b, "temperature")
        .and_then(|v| v.parse::<i32>().ok())
        .map(|t| format!("{:.1} C", t as f64 / 10.))
        .unwrap_or_else(|| "n/a".into());
    let level = match (field(&b, "level"), field(&b, "scale")) {
        (Some(l), Some("100")) => format!("{}%", clean(l)),
        _ => item(&b, "level"),
    };
    let used = df
        .lines()
        .last()
        .and_then(|l| {
            l.split_whitespace()
                .find_map(|s| s.strip_suffix('%')?.parse::<u32>().ok())
        })
        .filter(|x| *x <= 100);
    let cpu = read(d, "getprop ro.soc.model");
    let form = read(d, "getprop ro.build.characteristics");
    let identity=format!("{}\nSoC {}  |  device class {}\n{}",d.describe(),if cpu.is_empty(){"unreported".into()}else{clean(&cpu)},if form.is_empty(){"unreported".into()}else{clean(&form)},policy.as_deref().unwrap_or("Personal device checks passed. Confirm ownership and supervision yourself before changes."));
    let mut info=format!("Battery {level}  |  temperature {temp}  |  USB power {}\nRAM available {} of {}  |  swap free {} of {}\nData partition used {}\n",item(&b,"USB powered"),item(&ram,"MemAvailable"),item(&ram,"MemTotal"),item(&ram,"SwapFree"),item(&ram,"SwapTotal"),used.map(|u|format!("{u}%")).unwrap_or_else(||"n/a".into()));
    if used.is_some_and(|v| v >= 90) {
        info += "Storage nearly full. Review large downloads before changing memory settings.\n";
    }
    let (options, values) = settings::inspect(d);
    let mut advice = String::new();
    if !private {
        for c in &options {
            advice += &c.description();
            advice.push_str("\n\n");
        }
        if options.is_empty() {
            advice += "No supported setting changes found.\n";
        }
        match apps::matches(d, dir) {
            Ok(list) => {
                advice += &format!(
                    "{} optional preloads match the local list. Review individually in Apps.",
                    list.len()
                )
            }
            Err(_) => advice += "Optional app list unavailable.",
        }
        let protected = apps::protected_count(dir);
        if protected != 0 {
            advice += &format!(
                "\n{protected} optional package(s) previously rejected by this firmware; skipped."
            );
        }
    } else {
        advice+="Read-only scan. Review sleep timeout, display refresh and background use with the device owner. No patches offered here.";
    }
    let history = battery::summary(d, private);
    let sections=[("Device",identity),("Current state",info),("Since the last battery statistics reset",history),("Settings observed",values),("Options and tradeoffs",advice),("How to interpret this scan","Risk is the likely disruption from a change, not the expected gain. Try one adjustment at a time. Screen-off activity can include music, navigation, sync and calls. Verify results over comparable unplugged intervals. No root requested or settings changed by this scan.".into())];
    let mut text = String::new();
    for (name, body) in &sections {
        text += &format!("\n{name}\n{}\n", body.trim());
    }
    let prefix = dir.join(format!("scan-{}", stamp()));
    write_new(&prefix.with_extension("txt"), text.as_bytes())?;
    write_new(
        &prefix.with_extension("html"),
        report_html(&sections).as_bytes(),
    )?;
    println!(
        "{text}\nLocal report  {}",
        prefix.with_extension("html").display()
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_html_injection() {
        assert!(!report_html(&[("Test", "<script>bad()</script>".into())]).contains("<script>"));
    }
}
