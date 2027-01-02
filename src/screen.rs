// The shell event snapshot is read-only. Never clear device logs.
use crate::ask;
use anyhow::{ensure, Context, Result};
const EVENTS: &str =
    "logcat -b events -v threadtime -v epoch -d -s power_screen_state:I | tail -n 12";
const WAKE: &str = "dumpsys power | grep -m1 -E '^[[:space:]]*mWakefulness='";

fn events(s: &str) -> Vec<(u64, u8)> {
    s.lines()
        .filter_map(|l| {
            let (head, event) = l.split_once("power_screen_state:")?;
            let time = head
                .split_whitespace()
                .next()?
                .split('.')
                .next()?
                .parse()
                .ok()?;
            let state = match event.trim().get(..3)? {
                "[0," => 0,
                "[1," => 1,
                _ => return None,
            };
            Some((time, state))
        })
        .collect()
}

pub fn cycle(mut read: impl FnMut(&str) -> Result<String>) -> Result<bool> {
    ensure!(
        read(WAKE)?.trim() == "mWakefulness=Awake",
        "Start the test while awake."
    );
    let before = events(&read(EVENTS)?);
    let started: u64 = read("date +%s")?
        .parse()
        .context("Cannot verify phone clock.")?;
    if ask("Turn the screen off for five seconds, unlock, then type CHECK (Enter cancels)")?
        != "CHECK"
    {
        return Ok(false);
    }
    let after = events(&read(EVENTS)?);
    let ended: u64 = read("date +%s")?
        .parse()
        .context("Cannot verify phone clock.")?;
    let last = after
        .get(after.len().saturating_sub(2)..)
        .unwrap_or_default();
    ensure!(
        ended >= started
            && last.len() == 2
            && last[0].1 == 0
            && last[1].1 == 1
            && last[0].0 >= started
            && last[1].0 >= last[0].0.saturating_add(2)
            && last[1].0 <= ended
            && before.last().is_none_or(|v| v.0 < last[0].0)
            && read(WAKE)?.trim() == "mWakefulness=Awake",
        "Could not verify a fresh sleep/wake cycle. Existing log history is insufficient."
    );
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_timestamps() {
        assert_eq!(events("--------- beginning of events\n1700000000.123  101  202 I power_screen_state: [0,3,0,0,34]\n1700000005.321 101 202 I power_screen_state: [1,0,0,0,34]\n[1,0]"), vec![(1700000000,0),(1700000005,1)]);
    }
}
