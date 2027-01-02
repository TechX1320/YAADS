# YAADS field guide

## First run

1. Extract the entire portable package to a trusted folder. Connect by USB. Use a current copy of Android Platform-Tools. YAADS looks beside the executable, in its platform-tools subfolder, in the existing YAADS platform-tools installation and on PATH. Avoid running it directly from a shared downloads folder containing other executables.
2. Enable USB debugging, unlock the device and approve the PC. Leave OEM unlocking alone. No-root use needs neither an unlocked bootloader nor a boot image. Select the intended device if several are attached. Offline, ambiguous or unsupported transports are rejected.
3. Start-YAADS.cmd opens no-root mode. It checks for an ordinary ADB shell and won't call su. If adbd is already elevated, switch off rooted debugging or use `adb unroot` on a compatible build and reconnect. Family-Scan.cmd only reads the chosen device, omits app labels and exits. Android itself can still run adbd as root if you enabled that separately.
4. Run 1 before any changes. For children, shared devices and school or employer devices, use only the family scan where authorized. Additional profiles, non-owner users, device management and some supervision indicators can block changes. Detection varies by ROM. Never bypass parental controls. A read-only report can still identify the hardware and include numeric UIDs.
5. Close USB debugging after use. Revoke Shell root approvals as well. Reports are stored locally. Avoid sharing backup JSON, serials, full bug reports and ZIPs. Check text reports for package names before sharing.

## Test compatibility

Open Test-Device.cmd for a deliberately device-blind report under Studio/Feedback. It checks which aggregate metrics can be read, omits identifiers, app names and raw device output, never requests root or changes settings, and requires the ordinary ADB shell.

If the scan says ownership is inconclusive, YAADS tries the alternate Android device-policy command. The Android 16 QPR2 owner-list implementation can return a successful empty response when there are no owners. YAADS requires successful empty results from both commands plus a complete, corroborating policy dump. A recognized owner or active admin, incomplete setup, or unexpected dump remains read-only. Stock Android may include Google’s supervision infrastructure even on personal devices. Alpha 4 additionally inspects the supervision service when present, requiring the complete inactive state for user 0. Other supervision indicators or a missing/inconclusive state where the infrastructure is present remain read-only. The generated Magisk service repeats owner and supervision checks at boot. If the device explicitly lacks both the Android device-admin feature and its policy service, non-persistent changes can be reviewed. For diagnostics on a personal device, use I or `yaads root-info` to inspect CPU data without offering any changes.

## Measure first

- **Standby.** Use 3, unplug, and leave the device in the same spot with the same radios, notifications and always-on display overnight. Reconnect briefly and use 4. Avoid charging, large downloads, active music and reboots during the test. Android can reset its counters at high charge. Type RESTART at 3 to archive an invalid run.
- **Active use.** Keep brightness, app, scene, signal, refresh rate and test duration as similar as possible. Run a second pair of intervals. Compare screen-on and screen-off discharge separately. A difference of one percentage point can be gauge rounding. Repeat before keeping an adjustment.
- **Smoothness.** Use 5, return to Home, type START and perform the same ten swipes on the same display. Press Enter. Fewer janky frames across comparable runs is encouraging. This measures the launcher only. Some renderers expose no data.
- **After a ROM change.** Let initial setup finish. Capture a new baseline. Save old reports for manual comparison. Automatic comparisons stay within the same USB identity and build. A dirty upgrade, hardware wear or weak signal can confound a ROM comparison. YAADS cannot repair a broken Android data migration.

## Risk and undo

Scores are review categories for how disruptive a change could be. They do not estimate battery savings or a probability of failure.

| Score | Example | Undo |
| --- | --- | --- |
| 1/5 | Shorter screen timeout or disabling the always-on clock | 8, then RESTORE |
| 2/5 | Refresh limit, Wi-Fi or BLE scans, some optional preloads | 8, then RESTORE |
| 3/5 | Apps with sync consequences, temporary CPU limit | 8 for apps, reboot for CPU |
| 4/5 | Fixed or screen-dependent Magisk module | Disable or remove in Magisk and reboot |
| 5/5 | Thermal bypass, modifying partitions or disabling security controls | Excluded |

The tool skips missing settings. A setting that reads back successfully may still be ignored by a vendor service. Check the real display and location behavior. Turning off scanning can impair location and nearby-device features. Leave refresh rate alone if the panel or ROM behaves unexpectedly. Settings are backed up individually before writing. The app list only covers exact optional system package IDs. App data is kept, but a disabled app can miss notifications, updates and backups.

If the firmware reports a package is non-disable and its previous state is verified unchanged, YAADS records the refusal for this build and skips the package in future reviews. It never tries a forced uninstall or alternate command. If state cannot be verified, keep the undo record.

If disconnected mid-write, reconnect the same build and review 8. An interrupted write may leave an undo record even when rollback succeeded. Restore checks current state before retiring that file. If a value changed elsewhere it is skipped. Avoid competing tuners. Restore changes, disable the module and reboot before switching builds. Save backups separately before wiping the PC.

## Optional root experiments

1. On an already-rooted personal device, open Root-Tools.cmd. Enter PERSONAL then ROOT and approve Shell temporarily if requested. YAADS can also use an already-root ADB daemon. It does not root a device, turn on root debugging or install a module for you. On supported userdebug builds, enable rooted debugging yourself and run `adb root` followed by `adb shell id` to check for uid 0. This path does not need a Magisk Shell grant. Run `adb unroot` afterward. An ADB shell with root alone can run a trial when management checks pass. ZIP generation checks for Magisk.
2. Record the governor, frequency limits and policy number. Start with one high-frequency policy if active use is the issue. A policy can control several cores. The candidate ceiling is one advertised step below the uncapped maximum, never a reduction larger than 15%. Unknown, already capped, incomplete or widely spaced tables are skipped.
3. Type TRIAL to write that single maximum until reboot or a ROM override. Check responsiveness, audio, calls and notifications. Reboot even if verification fails. Recheck the original limit.
4. Reopen Root-Tools.cmd, select the same policy, then choose exactly one output. MODULE caps this policy once after boot. SCREEN lowers the maximum during non-interactive periods only. For SCREEN, lock the device for five seconds and unlock before entering CHECK. The ROM must report an awake state and a new timestamped sleep then wake pair that occurred during the test. Unsupported ROMs get no screen ZIP.
5. The ZIP is in the printed reports folder. Inspect it, copy it to this device and use **Magisk → Modules → Install from storage**. It is for the Magisk app only. Do not flash it through recovery. The two modes share an ID. Remove the previous one and reboot before testing a different mode. Always keep the original working boot image and a tested recovery route for your exact device. No generic boot image is supplied.
6. Reboot and inspect status in Root-Tools.cmd. For SCREEN, check for the listener, lock for 10 seconds, wake and reopen the tool. Look for a restored maximum and a nonzero cycle count. The status reflects the last action. Compare actual current policy limits. If the ceiling stays low, or if the phone lags, misses notifications or gets hot, disable the module and reboot. If Android cannot start normally, use the Magisk recovery or safe-mode procedure for that device.

### Screen mode limits

Android reports interactive state. Always-on display can count as Dozing. A proximity sensor blanking the display during a call can leave the device interactive. The module reduces a CPU ceiling only. The governor still decides current frequency. Deep sleep has little active CPU time to save.

The listener waits for filtered power events on the phone. No PC, Tasker, network, alarm or wake lock is needed after installation. It waits two seconds before applying, checks current state and restores on wake. While capped, it checks again after a 60-second event timeout when the CPU is running. This is not a guaranteed wake deadline. The listener costs some energy. Missing events, a killed process or competing firmware can leave a limit active. Detection cannot distinguish an external controller choosing the identical value, or fully eliminate races with firmware. The module stops on observed drift. Never combine it with another clock controller. Disable and reboot if in doubt.
