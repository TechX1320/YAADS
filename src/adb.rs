use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    env,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

pub fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

fn executable() -> Result<PathBuf> {
    let exe = if cfg!(windows) { "adb.exe" } else { "adb" };
    let home = env::current_exe()?.parent().unwrap().to_owned();
    let mut paths = vec![home.join("platform-tools"), home];
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        paths.push(PathBuf::from(local).join("YAADS/platform-tools"));
    }
    if let Some(p) = env::var_os("PATH") {
        paths.extend(env::split_paths(&p).filter(|p| p.is_absolute()));
    }
    paths
        .into_iter()
        .map(|p| p.join(exe))
        .find(|p| p.is_file())
        .context(
            "ADB missing. Put Google's platform-tools folder beside yaads.exe or add it to PATH.",
        )
}

fn run(args: &[&str]) -> Result<String> {
    let mut child = Command::new(executable()?)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
        thread::spawn(move || {
            let mut v = vec![];
            pipe.by_ref().take(8 * 1024 * 1024).read_to_end(&mut v)?;
            Ok(v)
        })
    }
    let stdout = drain(child.stdout.take().unwrap());
    let stderr = drain(child.stderr.take().unwrap());
    let Some(status) = child.wait_timeout(Duration::from_secs(40))? else {
        let _ = child.kill();
        let _ = child.wait();
        bail!("ADB timed out. Check authorization and reconnect.")
    };
    let read = |h: thread::JoinHandle<std::io::Result<Vec<u8>>>| -> Result<String> {
        let data = h
            .join()
            .map_err(|_| anyhow::anyhow!("ADB read interrupted"))??;
        ensure!(data.len() < 8 * 1024 * 1024, "Oversized ADB response");
        Ok(String::from_utf8_lossy(&data).trim().to_string())
    };
    let out = read(stdout)?;
    let err = read(stderr)?;
    ensure!(
        status.success(),
        "ADB failed. {}",
        clean(&format!("{err} {out}"))
    );
    ensure!(
        !err.to_ascii_lowercase().contains("permission denied") && !err.contains("Exception"),
        "Access denied. {}",
        clean(&err)
    );
    Ok(out)
}

pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(160)
        .collect()
}
pub struct Device {
    transport: String,
    pub serial_key: String,
    pub build: String,
    pub model: String,
    pub product: String,
    pub api: u32,
    pub android: String,
    pub patch: String,
    pub kernel: String,
}
fn select(list: &str, expected: Option<&str>) -> Result<(String, String)> {
    let rows: Vec<_> = list
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .collect();
    ensure!(
        !rows.is_empty(),
        "Connect an unlocked USB device and approve debugging. Check adb devices -l."
    );
    let row = if let Some(serial_key) = expected {
        rows.iter()
            .copied()
            .find(|l| {
                l.split_whitespace()
                    .next()
                    .is_some_and(|s| digest(s) == serial_key)
            })
            .context("Selected device disconnected. Reconnect it and retry.")?
    } else if rows.len() == 1 {
        rows[0]
    } else {
        println!("Select one device. Only the last four characters of each serial are shown.");
        for (i, row) in rows.iter().enumerate() {
            let fields: Vec<_> = row.split_whitespace().collect();
            let model = fields
                .iter()
                .find_map(|x| x.strip_prefix("model:"))
                .unwrap_or("unknown");
            let serial = clean(fields[0]);
            println!(
                "   {}. {}  ...{}  {}",
                i + 1,
                clean(model),
                &serial[serial.len().saturating_sub(4)..],
                clean(fields.get(1).unwrap_or(&"offline"))
            );
        }
        rows[crate::pick(rows.len(), "Choose a USB device")?.context("Cancelled")?]
    };
    let cols: Vec<_> = row.split_whitespace().collect();
    ensure!(
        rows.iter()
            .filter(|l| l.split_whitespace().next() == Some(cols[0]))
            .count()
            == 1,
        "Duplicate device serial. Disconnect other devices."
    );
    ensure!(
        cols.get(1) == Some(&"device"),
        "Device offline or unauthorized. Unlock and approve USB debugging."
    );
    let serial = cols[0];
    ensure!(
        serial.len() >= 4
            && serial.len() <= 128
            && !serial.starts_with("emulator-")
            && !serial.contains("_adb-tls")
            && serial
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            && serial != "unknown"
            && !serial.bytes().all(|b| b == b'0'),
        "Use a USB device with a stable serial."
    );
    let tid = cols
        .iter()
        .find_map(|c| c.strip_prefix("transport_id:"))
        .context("Update Android platform-tools. Missing transport ID.")?
        .parse::<u64>()?;
    Ok((digest(serial), tid.to_string()))
}
impl Device {
    pub fn connect(expected: Option<&str>) -> Result<Self> {
        let (serial_key, transport) = select(&run(&["devices", "-l"])?, expected)?;
        let mut d = Device {
            serial_key,
            transport,
            build: String::new(),
            model: String::new(),
            product: String::new(),
            api: 0,
            android: String::new(),
            patch: String::new(),
            kernel: String::new(),
        };

        d.api = d
            .shell("getprop ro.build.version.sdk")?
            .parse()
            .context("Boot into Android first.")?;
        d.product = clean(&d.shell("getprop ro.product.device")?);
        d.model = clean(&d.shell("getprop ro.product.model")?);
        d.android = clean(&d.shell("getprop ro.build.version.release")?);
        d.patch = clean(&d.shell("getprop ro.build.version.security_patch")?);
        d.kernel = clean(&d.shell("uname -r")?);
        d.build = d.build_hash().unwrap_or_default();
        Ok(d)
    }
    pub fn shell(&self, code: &str) -> Result<String> {
        run(&["-t", &self.transport, "shell", code])
    }
    fn build_hash(&self) -> Result<String> {
        let key=self.shell("getprop ro.build.fingerprint; getprop ro.build.version.incremental; getprop ro.product.device; uname -r")?;
        ensure!(
            key.lines().count() == 4 && key.lines().all(|l| !l.trim().is_empty()),
            "Incomplete build identity."
        );
        Ok(digest(&key))
    }
    pub fn personal(&self) -> Result<()> {
        ensure!(
            !self.build.is_empty()
                && self.api >= 26
                && self.shell("getprop sys.boot_completed")? == "1"
                && self.shell("am get-current-user")? == "0",
            "Read-only. Requires Android 8+, boot complete and owner user 0."
        );
        let users = self.shell("pm list users")?;
        ensure!(
            users.matches("UserInfo{").count() == 1 && users.contains("UserInfo{0:"),
            "Read-only. Multiple users, a profile or unknown user layout."
        );
        let owners = self.shell("dpm list-owners").unwrap_or_default();
        let policy = self.shell("dumpsys device_policy")?.to_ascii_lowercase();
        let legacy = self.api < 31
            && policy.contains("enabled device admins")
            && !policy.contains("admin=componentinfo")
            && !policy.contains("componentinfo{")
            && !owners.to_ascii_lowercase().contains("owner:");
        ensure!(
            owners.eq_ignore_ascii_case("no owners") || legacy,
            "Read-only. Device/profile owner found or unable to confirm ownership status."
        );
        let apps = self
            .shell("pm list packages --user 0")?
            .to_ascii_lowercase();
        ensure!(
            apps.contains("package:android")
                && policy.len() > 60
                && !policy.contains("permission denial"),
            "Read-only. Cannot check management."
        );
        ensure!(
            ![
                "familylink",
                "kidsmanagement",
                "com.google.android.gms.supervision",
                "parentalcontrols",
                "amazon.parentalcontrols"
            ]
            .iter()
            .any(|k| {
                apps.contains(k)
                    || policy.lines().any(|l| {
                        (l.contains("componentinfo") || l.contains("admin=")) && l.contains(k)
                    })
            }) && !policy.contains("device owner:")
                && !policy.contains("profile owner (user"),
            "Read-only. Possible supervision or device management."
        );
        Ok(())
    }
    pub fn guard(&self) -> Result<()> {
        ensure!(
            select(&run(&["devices", "-l"])?, Some(&self.serial_key))?
                == (self.serial_key.clone(), self.transport.clone())
                && self.build_hash()? == self.build,
            "Device or build changed. Rescan."
        );
        self.personal()?;
        Ok(())
    }
    pub fn describe(&self) -> String {
        format!(
            "{} ({}) | Android {} / API {} | {}\nKernel {} | build ID {}",
            self.model,
            self.product,
            self.android,
            self.api,
            self.patch,
            self.kernel,
            self.build.get(..12).unwrap_or("unavailable")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection() {
        let a = "List of devices attached\nABCD123 device product:kebab transport_id:3\n";
        assert_eq!(select(a, None).unwrap().1, "3");
        for list in [
            a.replace(" device ", " unauthorized "),
            format!("{a}ABCD123 device transport_id:5"),
            a.replace("ABCD123", "10.0.0.1:5555"),
            a.replace("id:3", "id:-6"),
        ] {
            assert!(select(&list, None).is_err());
        }
    }
}
