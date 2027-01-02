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
    pub stable_serial: bool,
    pub build: String,
    pub model: String,
    pub product: String,
    pub api: u32,
    pub android: String,
    pub patch: String,
    pub kernel: String,
}
fn stable_serial(s: &str) -> bool {
    s.len() >= 5
        && !s.bytes().all(|b| b == s.as_bytes()[0])
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "unknown"
                | "0123456789abcdef"
                | "0123456789"
                | "1234567890"
                | "1234567890abcdef"
                | "android"
                | "default"
        )
}
fn select(list: &str, expected: Option<&str>) -> Result<(String, String, bool)> {
    ensure!(
        list.lines().next().map(str::trim) == Some("List of devices attached"),
        "Unexpected ADB device list. Update platform-tools and retry."
    );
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
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
        "Use a USB device with a stable serial."
    );
    let tid = cols
        .iter()
        .find_map(|c| c.strip_prefix("transport_id:"))
        .context("Update Android platform-tools. Missing transport ID.")?
        .parse::<u64>()?;
    ensure!(
        tid > 0
            && cols
                .iter()
                .filter(|s| s.starts_with("transport_id:"))
                .count()
                == 1
            && rows
                .iter()
                .flat_map(|line| line.split_whitespace().skip(2))
                .filter(|s| s
                    .strip_prefix("transport_id:")
                    .and_then(|n| n.parse::<u64>().ok())
                    == Some(tid))
                .count()
                == 1,
        "Invalid or duplicate ADB transport ID. Reconnect one USB device."
    );
    Ok((digest(serial), tid.to_string(), stable_serial(serial)))
}
const VALIDATED_EMPTY: &str = "no owners (validated empty list)";
fn no_owners(s: &str) -> bool {
    s.eq_ignore_ascii_case("no owners") || s == "0 owners" || s == VALIDATED_EMPTY
}
// Android 16 QPR2/LineageOS 23.2 printAllOwners emits one line per
// owner and nothing for an empty list. Verify the positive structure
// of a full policy dump, including its owner and active-admin sections.
fn unmanaged_dump(dump: &str) -> bool {
    let rows: Vec<_> = dump
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let first = "Current Device Policy Manager state:";
    let header = "Enabled Device Admins (User 0, provisioningState: 0):";
    if rows.first() != Some(&first)
        || rows
            .iter()
            .filter(|s| s.starts_with("Enabled Device Admins (User "))
            .count()
            != 1
    {
        return false;
    }
    let Some(i) = rows.iter().position(|x| *x == header) else {
        return false;
    };
    if rows.get(i + 1) != Some(&"mPasswordOwner=-1") {
        return false;
    }
    let required = [
        "Immutable state:",
        "mHasFeature=true",
        "mAppsSuspended=false",
        "mUserSetupComplete=true",
        "mAffiliationIds={}",
        "Constants:",
        "Stats:",
    ];
    if !required.iter().all(|v| rows.contains(v))
        || !rows.iter().any(|s| s.starts_with("Encryption Status: "))
        || !rows.iter().any(|s| s.starts_with("Logout user: "))
    {
        return false;
    }
    !rows.iter().any(|s| {
        let l = s.to_ascii_lowercase();
        l.starts_with("device owner:")
            || l.starts_with("profile owner")
            || l.starts_with("is device managed: true")
            || l.starts_with("removing device admins")
            || l.starts_with("mdelegationmap=")
            || l.contains("permission denial")
            || l.contains("permission denied")
            || l.contains("securityexception")
    })
}
const SUPERVISION_PRELOAD: &str = "com.google.android.gms.supervision";
const FAMILY_MARKERS: &[&str] = &["familylink", "kidsmanagement", "parentalcontrols"];

// Android 16 stock devices can have the Google supervision infrastructure
// preinstalled even when nobody is supervised. Accept only a complete,
// explicit inactive state for the sole owner user; unknown formats fail closed.
// This is the layout observed on stock Motorola, with no device/model exception.
fn inactive_supervision_dump(dump: &str) -> bool {
    dump.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .eq([
            "SupervisionService state:",
            "User 0:",
            "supervisionEnabled: false",
            "supervisionAppPackage: null",
            "supervisionLockScreenEnabled: false",
            "supervisionLockScreenOptions: null",
        ])
}
impl Device {
    pub fn connect(expected: Option<&str>) -> Result<Self> {
        let (serial_key, transport, stable_serial) = select(&run(&["devices", "-l"])?, expected)?;
        let mut d = Device {
            serial_key,
            stable_serial,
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
    pub fn require_identity(&self) -> Result<()> {
        ensure!(self.stable_serial && !self.build.is_empty(), "Read-only. USB serial looks generic or build identity is incomplete. Use Check or Family scan.");
        Ok(())
    }
    pub fn owners(&self) -> Result<String> {
        let first = self.shell("dpm list-owners");
        if let Ok(output) = &first {
            if !output.is_empty() && !output.to_ascii_lowercase().starts_with("unknown command") {
                return Ok(output.clone());
            }
        }
        let second = self.shell("cmd device_policy list-owners");
        if let Ok(output) = &second {
            if !output.is_empty() {
                return Ok(output.clone());
            }
        }
        if self.api < 31
            && first
                .as_ref()
                .is_ok_and(|s| s.to_ascii_lowercase().starts_with("unknown command"))
        {
            return first;
        }
        if self.api >= 36
            && first.as_ref().is_ok_and(String::is_empty)
            && second.as_ref().is_ok_and(String::is_empty)
            && self
                .shell("dumpsys device_policy")
                .as_ref()
                .is_ok_and(|s| unmanaged_dump(s))
        {
            return Ok(VALIDATED_EMPTY.into());
        }
        // A policy-disabled ROM may omit both the service and the admin feature.
        // Require independent explicit readings. Empty output alone is never clearance.
        if self
            .shell("pm has-feature android.software.device_admin")
            .as_deref()
            .ok()
            == Some("false")
            && self.shell("service check device_policy").as_deref().ok()
                == Some("Service device_policy: not found")
        {
            return Ok("no policy service or admin feature".into());
        }
        anyhow::bail!("Read-only. Owner query returned no conclusive answer. Use I for read-only root inspection.")
    }
    pub fn explicit_no_owners(&self) -> bool {
        self.owners().as_ref().is_ok_and(|s| no_owners(s))
    }
    pub fn personal(&self) -> Result<()> {
        self.require_identity()?;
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
        let owners = self.owners()?;
        let absent = owners == "no policy service or admin feature";
        let raw_policy = if absent {
            String::new()
        } else {
            self.shell("dumpsys device_policy")?
        };
        ensure!(
            owners != VALIDATED_EMPTY || unmanaged_dump(&raw_policy),
            "Read-only. Management state changed or dump incomplete."
        );
        let policy = raw_policy.to_ascii_lowercase();
        let legacy = self.api < 31
            && policy.contains("enabled device admins")
            && !policy.contains("admin=componentinfo")
            && !policy.contains("componentinfo{")
            && owners.to_ascii_lowercase().starts_with("unknown command");
        ensure!(
            no_owners(&owners) || legacy || absent,
            "Read-only. Device/profile owner found or unable to confirm ownership status."
        );
        let apps = self
            .shell("pm list packages --user 0")?
            .to_ascii_lowercase();
        ensure!(
            apps.lines().any(|line| line.trim() == "package:android")
                && (absent || policy.len() > 60)
                && !policy.contains("permission denial"),
            "Read-only. Cannot check management."
        );
        ensure!(
            !FAMILY_MARKERS.iter().any(|k| apps.contains(k))
                && !policy.lines().any(|l| {
                    (l.contains("componentinfo") || l.contains("admin="))
                        && (l.contains(SUPERVISION_PRELOAD)
                            || FAMILY_MARKERS.iter().any(|k| l.contains(k)))
                })
                && !policy.lines().map(str::trim).any(|l| {
                    l.starts_with("msupervisioncomponent=") && l != "msupervisioncomponent=null"
                })
                && !policy.contains("device owner:")
                && !policy.contains("profile owner (user"),
            "Read-only. Possible supervision or device management."
        );
        let preload = apps
            .lines()
            .any(|line| line.trim().strip_prefix("package:") == Some(SUPERVISION_PRELOAD));
        // A present service is checked even without the Google package.
        // Do not infer an inactive state from a missing or failed query.
        ensure!(
            !apps.contains(SUPERVISION_PRELOAD) || preload,
            "Read-only. Unrecognized supervision package."
        );
        let needs_dump = if preload {
            true
        } else if self.api >= 35 {
            match self.shell("service check supervision")?.as_str() {
                "Service supervision: found" => true,
                "Service supervision: not found" => false,
                _ => bail!("Read-only. Supervision service status unavailable."),
            }
        } else {
            false
        };
        if needs_dump {
            ensure!(
                self.shell("dumpsys supervision")
                    .is_ok_and(|dump| inactive_supervision_dump(&dump)),
                "Read-only. Supervision active or could not confirm an inactive owner state."
            );
        }
        Ok(())
    }
    pub fn verify_connection(&self) -> Result<()> {
        ensure!(
            select(&run(&["devices", "-l"])?, Some(&self.serial_key))?
                == (
                    self.serial_key.clone(),
                    self.transport.clone(),
                    self.stable_serial
                )
                && self.build_hash()? == self.build,
            "Device or build changed. Rescan."
        );
        Ok(())
    }
    pub fn guard(&self) -> Result<()> {
        self.verify_connection()?;
        self.personal()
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
    fn ambiguous_devices() {
        for serial in [
            "0123456789abcdef",
            "0123456789ABCDEF",
            "Unknown",
            "0000000000",
            "XXXXX",
        ] {
            assert!(!stable_serial(serial));
        }
        let list =
            "List of devices attached\nPHONE1 device transport_id:3\nPHONE2 device transport_id:03";
        assert!(select(list, Some(&digest("PHONE1"))).is_err());
        assert!(select(list, Some(&digest("PHONE3"))).is_err());
    }
    #[test]
    fn supervision_is_explicit() {
        let valid = include_str!("../tests/fixtures/android16-supervision-inactive.txt");
        assert!(inactive_supervision_dump(valid));
        for bad in [
            String::new(),
            valid.replace("supervisionEnabled: false", "supervisionEnabled: true"),
            valid.replace(
                "supervisionAppPackage: null",
                "supervisionAppPackage: example",
            ),
            valid.replace(
                "supervisionLockScreenEnabled: false",
                "supervisionLockScreenEnabled: true",
            ),
            valid.replace(
                "supervisionLockScreenOptions: null",
                "supervisionLockScreenOptions: {}",
            ),
            valid.replace("User 0:", "User 10:"),
            valid.replace("supervisionAppPackage: null", ""),
            format!("{valid}\n  User 10:\n    supervisionEnabled: true"),
            format!("{valid}\nPermission Denial"),
        ] {
            assert!(!inactive_supervision_dump(&bad), "{bad}");
        }
    }
    #[test]
    fn selection() {
        let a = "List of devices attached\nABCD123 device product:kebab transport_id:3\n";
        assert_eq!(select(a, None).unwrap().1, "3");
        for list in [
            a.replace(" device ", " unauthorized "),
            format!("{a}ABCD123 device transport_id:5"),
            a.replace("ABCD123", "10.0.0.1:5555"),
            a.replace("id:3", "id:-6"),
            a.replace("id:3", "id:0"),
            a.replace("id:3", "id:3 transport_id:4"),
            a.replace("List of devices attached", "noise"),
        ] {
            assert!(select(&list, None).is_err());
        }
    }
}
