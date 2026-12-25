# YAADS
**Yet Another Android Debloat Script**

Clean up a drawer full of Android phones from one Windows PC. YAADS shows which optional apps it found, lets you choose what to disable, and keeps a separate undo file for each phone. **No root required.**

## Start in PowerShell

Open **PowerShell** on Windows as your regular user. Paste this line and press Enter.

~~~powershell
irm https://raw.githubusercontent.com/TechX1320/YAADS/main/start.ps1 | iex
~~~

This runs the [PowerShell launcher](start.ps1) from this repository. Review it first if you prefer. It downloads a pinned copy of YAADS, checks its SHA-256 hash and starts the menu. No manual ZIP download or administrator access needed.

If ADB is missing, the launcher offers to download [Android Platform Tools](https://developer.android.com/tools/releases/platform-tools) from Google. Review Google's terms and type **ACCEPT** to proceed. If you already have ADB on PATH, YAADS can use it.

### Connect your phone

1. Open **Settings → About phone**. Tap **Build number** seven times. On Samsung, look under **Software information**.
2. Turn on **USB debugging** in Developer options. Leave OEM unlocking alone.
3. Connect with a USB data cable, unlock the screen and approve debugging for your computer.
4. Run the PowerShell command. If you opened YAADS before connecting, run it again. If several phones appear, choose the correct model and serial.

## First cleanup

Choose **2**. Only enabled system apps that match the built-in list appear. Press **P** to pick apps individually, **A** for the whole group, or **Enter** to skip. Start small. Disabling Amazon Photos stops its backups, for example.

Skip the display prompts on your first pass. Review the final list and type **APPLY** to change the phone. Press Enter to cancel. Afterward, check calls, messages, notifications and widgets. Turn off USB debugging when done.

| Menu | What it does |
| --- | --- |
| 1 · Health | Save a snapshot of RAM, swap, battery, CPU, storage and display settings. |
| 2 · Preview and tune | Choose Amazon, Audible, Meta, Motorola and Samsung packages. Optionally shorten animations to 0.5× or scale a conventional display to 75% per side. |
| 3 · Restore | Review the saved states and type **RESTORE** to put them back. |
| 4 · Compile one app | Optional Android runtime optimization. Enter an installed package ID such as `com.android.settings`. Profile mode uses available usage data. Full mode takes more storage. |
| 5 · Launcher test | Measure home screen rendering. Repeat the same swipes before and after tuning to compare. |
| 6 · Root: swap | Read swap usage, ZRAM capacity, compression statistics and algorithms. |
| 7 · Root: CPU | Read online cores, governors and current, minimum and maximum frequencies. |

YAADS uses Android's disable-for-user command. It leaves app data in place. Google Play Services, dialers and core Android packages are outside the disable list. Some manufacturers block individual commands. Performance improvements vary.

**Foldables and dual screens:** skip display scaling even if prompted. YAADS skips recognized Fold models and existing display overrides. Model detection is imperfect. Scaling can blur text or affect layout.

### On a rooted phone

Options **6** and **7** are read-only diagnostics. Type **ROOT** and approve temporary Shell access in your root manager. Revoke that permission afterward. Unavailable readings are normal on some kernels. YAADS never roots your phone or changes root settings. Options 1–5 don't request root.

## Undo changes

Reconnect the same phone, run the same command and choose **3**. Keep the **Devices** folder. Each phone gets one active backup. Restore it before another tuning pass or an Android upgrade. If a change fails midway, reconnect and restore. The backup covers package and display/animation states only. Android manages compiled code separately.

The launcher keeps everything under **%LOCALAPPDATA%\YAADS**. Paste that path into File Explorer to see reports and backups. Keep these private because they can include serials and process names. For an older portable installation, use its original Restore.cmd before switching.

## Troubleshooting

- **No device:** unlock the phone, accept the USB prompt, try a data cable or install the manufacturer's Windows USB driver.
- **No packages offered:** the matching apps may already be disabled or absent. YAADS skips unknown packages.
- **PowerShell or Script Host blocked:** use a PC where Windows Script Host and PowerShell are allowed. There is no need to change system execution policy.
- **Prefer a manual download?** [Download the ZIP](https://github.com/TechX1320/YAADS/archive/refs/heads/main.zip), extract it, put Google's platform-tools folder beside Start.cmd and double-click **Start.cmd**. Portable backups stay beside Toolkit.js. Health.cmd and Restore.cmd open those actions directly.

## Compatibility and testing

Designed for Windows PowerShell 5.1 or PowerShell 7 on Windows with Windows Script Host and USB ADB. Tuning requires Android 8+ and primary user 0. Use your own unmanaged phone. A locked bootloader is fine.

Run `node tests/smoke.cjs` from the repository root to test simulated devices without a phone. Fixtures include a Moto Z3 Play, Galaxy Fold, Galaxy S9, Essential PH-1 and Razer Phone 2. Real devices and vendor firmware can behave differently.

For contributors: after editing Toolkit.js, commit that file first. Update the revision and SHA-256 in start.ps1 to publish the new toolkit through the one-line launcher. Test the menu and restore path before publishing.
