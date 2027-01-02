"""Offline CLI integration tests. Requires Python 3 and POSIX sh, no phone."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
import zipfile

REPO = Path(__file__).resolve().parents[1]
BIN = REPO / "target/debug/yaads"
ANDROID16_POLICY = (REPO / "tests/fixtures/android16-empty-owners.txt").read_text()
SUPERVISION_INACTIVE = (REPO / "tests/fixtures/android16-supervision-inactive.txt").read_text()
START = "9,0,l,bt,1,3600000,400,1,1,111,3000000,5000\n9,0,l,dc,1,2,1,1\n9,10455,l,awl,10000,0\n"
END = "9,0,l,bt,1,10800000,1000,1,1,111,10200000,305000\n9,0,l,dc,1,2,1,3\n9,10455,l,awl,130000,0\n"


class Scenarios(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tmp = Path(folder.name)
        self.bin = self.tmp / "yaads"
        shutil.copy(BIN, self.bin)
        shutil.copy(REPO / "tests/fake-adb.sh", self.tmp / "adb")
        (self.tmp / "adb").chmod(0o755)
        for name, val in {"FAKE": "", "app": "0", "stats": START, "screen_off_timeout": "60000",
                          "min_refresh_rate": "120.0", "peak_refresh_rate": "120.0"}.items():
            self.write(name, val)
        self.policy = self.tmp / "cpu/policy7"
        self.policy.mkdir(parents=True)
        for name, value in {"scaling_max_freq": "2841600", "scaling_min_freq": "300000",
                            "scaling_governor": "schedutil", "cpuinfo_max_freq": "2841600",
                            "scaling_available_frequencies": "2841600 2745600 300000"}.items():
            (self.policy / name).write_text(value + "\n")
        for k, body in {"id":"echo 0", "su": 'exec /bin/sh "$@"', "magisk": "echo 28000",
                        "getprop": 'case "$1" in ro.boot.serialno) echo "${SERIAL:-TESTPHONE1}";; ro.build.version.sdk) echo "${API:-36}";; sys.boot_completed) echo 1;; *) echo "${BUILD:-123}";; esac',
                        "am": "echo 0",
                        "pm": 'case "$*" in "list users") echo "UserInfo{0:Owner:13}";; "list packages --user 0") printf "package:android\\npackage:%s\\n" "${FAMILY:-com.test}";; *) exit 81;; esac',
                        "service": 'echo "Service supervision: ${SUPERVISION_SERVICE:-not found}"',
                        "dpm": 'echo "${DPM-no owners}"', "cmd": 'echo "${CMD_DPM-${DPM-no owners}}"'}.items():
            self.write(k, "#!/bin/sh\n"+body+"\n")
            (self.tmp / k).chmod(0o755)

    def write(self, name, value=""):
        (self.tmp / name).write_text(value)

    def env(self, **over):
        return {**os.environ, "PATH": str(self.tmp)+":/usr/bin:/bin", **over}

    def call(self, cmd, answer="", fail=False, **kwargs):
        run = subprocess.run([self.bin, cmd], input=answer, text=True, cwd=self.tmp,
                             env=self.env(**kwargs), capture_output=True, timeout=20)
        out = run.stdout + run.stderr
        self.assertEqual(run.returncode != 0, fail, out)
        self.assertFalse((self.tmp/"unknown").exists(), out)
        return out

    def files(self, pat):
        return list(self.tmp.rglob(pat))

    def test_family_no_root(self):
        out=self.call("family", MODEL="Kids Tablet", FORM="tablet")
        self.assertIn("Kids Tablet",out)
        log=(self.tmp/"calls").read_text()
        self.assertNotIn("su -c",log)
        self.assertNotIn("pm list packages",log)
        self.assertNotIn("org.private",out)
        self.assertNotIn(" put ",log)
        self.assertIn("Storage nearly full",out)

    def test_rootless_mode(self):
        out=self.call("no-root","R\n1\n\n")
        self.assertIn("Root tools are disabled",out)
        self.assertNotIn("su -c",(self.tmp/"calls").read_text())
        self.call("no-root","R\n",UIDTEST="0",fail=True)

    def test_multiple(self):
        self.write("multiple")
        self.assertIn("OnePlus",self.call("family","1\n"))
        self.assertNotIn("-t 7",(self.tmp/"calls").read_text())

    def test_frames(self):
        out=self.call("frames","START\n\n")
        self.assertIn("10 of 200 frames janky (5.0%)",out)

    def test_legacy_policy(self):
        self.call("tune","PERSONAL\n1\nAPPLY\n",DPM="Unknown command",API="28")
        self.assertTrue(self.files("undo*"))

    def test_analyze(self):
        out=self.call("scan",MODEL="Galaxy Z Fold6", DEVICE="q6q")
        self.assertIn("org.private.game",out)
        self.assertIn("Allow 60 Hz",out)
        self.assertNotIn("Limit peak",out)
        self.assertIn("1 optional",out)
        self.assertNotIn("TESTPHONE1",self.files("*.html")[0].read_text())
        self.assertNotIn("su -c",(self.tmp/"calls").read_text())

    def test_policy_gates(self):
        for mode in [dict(FAMILY="com.google.android.apps.kids.familylinkhelper"),
                     dict(DPM="1 owner:"),dict(USERTEST="10"),dict(DPM="Unknown command")]:
            self.call("root","PERSONAL\nROOT\n",fail=True,**mode)
        self.write("multiuser")
        self.call("tune","PERSONAL\n1\nAPPLY\n",fail=True)
        self.write("multiple")
        self.call("scan",fail=True)
        log=(self.tmp/"calls").read_text()
        self.assertNotIn("su -c",log)
        self.assertNotIn(" put ",log)

    def test_stock_supervision_preload(self):
        env=dict(API="36", MODEL="Stock Android", FAMILY="com.google.android.gms.supervision",
                 SUPERVISION_SERVICE="found", SUPERVISION_DUMP=SUPERVISION_INACTIVE)
        self.assertIn("Personal device checks passed", self.call("scan", **env))
        self.call("tune", "PERSONAL\n1\nAPPLY\n", **env)
        self.call("restore", "PERSONAL\nRESTORE\n", **env)
        self.assertFalse(self.files("undo*"))
        for bad in [
            dict(SUPERVISION_DUMP=""),
            dict(SUPERVISION_DUMP=SUPERVISION_INACTIVE.replace("supervisionEnabled: false", "supervisionEnabled: true")),
            dict(SUPERVISION_DUMP=SUPERVISION_INACTIVE.replace("supervisionAppPackage: null", "supervisionAppPackage: example")),
            dict(SUPERVISION_DUMP=SUPERVISION_INACTIVE.replace("supervisionLockScreenEnabled: false", "supervisionLockScreenEnabled: true")),
            dict(DPM="1 owner:"),
            dict(FAMILY="com.google.android.apps.kids.familylinkhelper"),
            dict(POLICY_DUMP=ANDROID16_POLICY+"\n  admin=ComponentInfo{com.google.android.gms.supervision/.Admin}"),
        ]:
            self.call("tune", "PERSONAL\n1\nAPPLY\n", fail=True, **{**env, **bad})
        self.assertFalse(self.files("undo*"))

    def test_supervision_without_preload(self):
        env=dict(API="36", SUPERVISION_SERVICE="found")
        self.call("tune", "PERSONAL\n1\nAPPLY\n", fail=True, **env)
        self.call("tune", "PERSONAL\n1\nAPPLY\n",
                  SUPERVISION_DUMP=SUPERVISION_INACTIVE, **env)
        self.assertTrue(self.files("undo*"))

    def test_refresh_order(self):
        self.call("tune","PERSONAL\n2\nAPPLY\n")
        self.call("tune","PERSONAL\n2\nAPPLY\n")
        self.assertEqual(len(self.files("undo*")),2)
        out=self.call("restore","PERSONAL\n\nRESTORE\n")
        self.assertIn("Restore the peak",out)
        self.call("restore","PERSONAL\nRESTORE\nRESTORE\n")
        self.assertFalse(self.files("undo*"))

    def test_undo(self):
        self.call("tune","PERSONAL\n1\n\n")
        self.assertFalse(self.files("undo*"))
        self.call("tune","PERSONAL\n1\nAPPLY\n")
        self.assertEqual((self.tmp/"screen_off_timeout").read_text().strip(),"30000")
        for other in [dict(SERIAL="OTHERDEVICE"),dict(BUILD="new")]:
            self.call("restore","PERSONAL\nRESTORE\n",**other)
            self.assertTrue(self.files("undo*"))
        self.call("restore","PERSONAL\nRESTORE\n")
        self.assertEqual((self.tmp/"screen_off_timeout").read_text().strip(),"60000")
        self.assertFalse(self.files("undo*"))

    def test_rollback(self):
        self.write("fail")
        self.call("tune","PERSONAL\n1\nAPPLY\n",fail=True)
        self.assertEqual((self.tmp/"screen_off_timeout").read_text().strip(),"60000")
        self.assertTrue(self.files("undo*"))

    def test_drift_and_tamper(self):
        self.call("tune","PERSONAL\n1\nAPPLY\n")
        self.write("screen_off_timeout","45000")
        self.assertIn("Skipped",self.call("restore","PERSONAL\nRESTORE\n"))
        backup=self.files("undo*")[0]
        backup.write_text(backup.read_text().replace("60000","60000;id"))
        self.call("restore","PERSONAL\nRESTORE\n",fail=True)
        self.assertEqual((self.tmp/"screen_off_timeout").read_text(),"45000")

    def test_apps(self):
        for before in ("0","1"):
            self.write("app",before)
            self.call("apps","PERSONAL\n1\nDISABLE\n")
            self.assertEqual((self.tmp/"app").read_text().strip(),"3")
            self.call("restore","PERSONAL\nRESTORE\n")
            self.assertEqual((self.tmp/"app").read_text().strip(),before)

    def test_firmware_protected_app(self):
        for exit_status, build in [("0", "123"), ("1", "456")]:
            self.write("app", "1")
            env=dict(NON_DISABLE=exit_status, BUILD=build)
            out=self.call("apps", "PERSONAL\n1\nDISABLE\n", **env)
            self.assertIn("Verified unchanged", out)
            self.assertEqual((self.tmp/"app").read_text().strip(), "1")
            self.assertFalse(self.files("app-*.json"))
            self.assertIn("previously rejected", self.call("apps", "PERSONAL\n", **env))
            self.assertIn("previously rejected", self.call("scan", **env))
        self.assertEqual(len(self.files("protected-*.json")), 2)
        log=(self.tmp/"calls").read_text()
        self.assertEqual(log.count("pm disable-user --user 0 com.facebook.services"),2)
        self.assertNotIn("pm uninstall",log)
        # New firmware has no rejection record and can use the normal workflow.
        self.call("apps", "PERSONAL\n1\nDISABLE\n",BUILD="789")
        self.assertEqual((self.tmp/"app").read_text().strip(),"3")

    def test_intervals(self):
        self.call("start")
        self.call("finish",fail=True,BOOT="bbbbbbbb-bbbb-cccc-1111-123456789abc")
        self.write("stats",END.replace(",111,",",114,"))
        self.call("finish",fail=True)
        self.write("stats",END)
        out=self.call("finish",TRANSPORT="45")
        self.assertIn("1.00 points/hour",out)
        self.assertIn("2.0 min",out)
        self.assertNotIn("--reset",(self.tmp/"calls").read_text())

    def test_denial(self):
        self.write("denied")
        self.call("root","PERSONAL\nROOT\n",fail=True)
        self.assertFalse(self.files("*.zip"))

    def test_root_adbd(self):
        self.assertIn("policy7",self.call("root","PERSONAL\nROOT\n\n",UIDTEST="0"))
        self.assertNotIn("su -c",(self.tmp/"calls").read_text())

    def test_trial(self):
        self.call("root","PERSONAL\nROOT\n1\nTRIAL\n")
        self.assertEqual((self.policy/"scaling_max_freq").read_text().strip(),"2745600")
        self.assertIn("No complete",self.call("root","PERSONAL\nROOT\n"))
        self.assertFalse(self.files("*.zip"))

    def add_watch_fixtures(self):
        self.write("state","Awake")
        self.write("logcat",'''#!/bin/sh
case "$*" in
  *" -d "*)
    if [ ! -e snapshot ]; then
        touch snapshot
        echo '1699999990.000 101 202 I power_screen_state: [0,3,0,0,34]'
        echo '1699999995.000 101 202 I power_screen_state: [1,0,0,0,34]'
    elif [ -e stale ]; then
        echo '1699999990.000 101 202 I power_screen_state: [0,3,0,0,34]'
        echo '1699999995.000 101 202 I power_screen_state: [1,0,0,0,34]'
    else
        [ -e missing ] || echo '1700000001.000 101 202 I power_screen_state: [0,3,0,0,34]'
        echo '1700000006.000 101 202 I power_screen_state: [1,0,0,0,34]'
        touch fresh_snapshot
    fi
    exit 0;;
esac
echo Asleep >state
echo '[0,3,0,0,34]'
for i in $(seq 1 70);do
    if grep -q 'screen off, verified' status.txt;then break;fi
    sleep .1
done
cat cpu/policy7/scaling_max_freq >captured
if [ -f drift ];then echo 2300000 >cpu/policy7/scaling_max_freq; fi
if [ -f dropped ];then exit 0; fi
echo Awake >state
echo '[1,0,0,0,34]'
sleep .2
''')
        self.write("dumpsys",'#!/bin/sh\necho "  mWakefulness=$(cat state)"\n')
        self.write("date",'#!/bin/sh\nif [ -e fresh_snapshot ]; then echo 1700000008; else echo 1700000000; fi\n')
        for script in ["logcat","dumpsys","date"]:
            (self.tmp/script).chmod(0o755)

    def test_stale_screen_signal(self):
        self.add_watch_fixtures()
        self.write("stale")
        self.call("root","PERSONAL\nROOT\n1\nSCREEN\nCHECK\n",fail=True)
        self.assertFalse(self.files("*.zip"))

    def test_blind_report(self):
        self.call("check",MODEL="Secret model",DEVICE="secret-product",DPM="",CMD_DPM="")
        report=self.files("Blind-*.txt")[0].read_text()
        self.assertIn("Explicit owner status = unavailable",report)
        for secret in ("Secret model","secret-product","TESTPHONE1","org.private.game"):
            self.assertNotIn(secret,report)
        log=(self.tmp/"calls").read_text()
        self.assertNotIn("su -c",log)
        self.assertNotIn(" put ",log)
        self.assertNotIn("pm list packages",log)

    def test_blank_owner(self):
        self.call("tune","PERSONAL\n1\nAPPLY\n",DPM="",CMD_DPM="",fail=True)
        self.assertFalse(self.files("undo*"))
        info=self.call("root-info","ROOT\n",DPM="",CMD_DPM="")
        self.assertIn("policy7",info)
        self.assertIn("Read-only inspection finished",info)
        self.assertFalse(self.files("*.zip"))
        self.assertEqual((self.policy/"scaling_max_freq").read_text().strip(),"2841600")
        self.call("tune","PERSONAL\n1\nAPPLY\n",DPM="",CMD_DPM="no owners")
        self.assertTrue(self.files("undo*"))

    def test_android16_empty_owners(self):
        env = dict(API="36", DPM="", CMD_DPM="", POLICY_DUMP=ANDROID16_POLICY)
        out=self.call("root","PERSONAL\nROOT\n",**env)
        self.assertIn("policy7",out)
        self.call("tune","PERSONAL\n1\nAPPLY\n",**env)
        self.assertTrue(self.files("undo*"))
        self.call("restore","PERSONAL\nRESTORE\n",**env)
        self.assertFalse(self.files("undo*"))

    def test_android16_managed_or_incomplete(self):
        for policy in [
            "",
            ANDROID16_POLICY.split("Constants:")[0],
            ANDROID16_POLICY.replace("Enabled Device Admins", "Device Owner:\n    admin=example/.Admin\n  Enabled Device Admins"),
            ANDROID16_POLICY.replace("mPasswordOwner=-1", "example/.Admin:\n      uid=12345\n    mPasswordOwner=-1"),
            ANDROID16_POLICY.replace("mPasswordOwner=-1","Removing Device Admins (User 0): [example/.Admin]\n    mPasswordOwner=-1"),
            ANDROID16_POLICY.replace("mUserSetupComplete=true","mUserSetupComplete=false"),
            ANDROID16_POLICY.replace("provisioningState: 0","provisioningState: 3"),
            ANDROID16_POLICY.replace("Stats:", "Is Device Managed: true\n  Stats:"),
        ]:
            self.call("root","PERSONAL\nROOT\n",API="36",DPM="",CMD_DPM="",POLICY_DUMP=policy,fail=True)
            self.assertFalse(self.files("*.zip"))

    def test_android16_module_boot_check(self):
        env=dict(API="36",DPM="",CMD_DPM="",POLICY_DUMP=ANDROID16_POLICY)
        self.call("root","PERSONAL\nROOT\n1\nMODULE\n",**env)
        with zipfile.ZipFile(self.files("*.zip")[0]) as z:
            service=z.read("service.sh").decode()
        self.write("service.sh",service.replace("/sys/devices/system/cpu/cpufreq",str(self.tmp/"cpu")))
        self.write("dumpsys",'#!/bin/sh\nprintf "%s\\n" "$POLICY_DUMP"\n')
        (self.tmp/"dumpsys").chmod(0o755)
        for delta in [dict(POLICY_DUMP=""),dict(POLICY_DUMP=ANDROID16_POLICY.replace("Stats:", "Device Owner:\n  Stats:")),dict(DPM="User 0: admin=example/.Admin,DeviceOwner"),{}]:
            subprocess.run(["sh","./service.sh"],cwd=self.tmp,env=self.env(**{**env,**delta}),check=True,timeout=8)
            self.assertEqual((self.policy/"scaling_max_freq").read_text().strip(),
                             "2841600" if delta else "2745600")
    def test_module_supervision_boot_check(self):
        env=dict(API="36", FAMILY="com.google.android.gms.supervision",
                 SUPERVISION_SERVICE="found", SUPERVISION_DUMP=SUPERVISION_INACTIVE)
        self.call("root","PERSONAL\nROOT\n1\nMODULE\n",**env)
        with zipfile.ZipFile(self.files("*.zip")[0]) as z:
            service=z.read("service.sh").decode()
        self.write("service.sh",service.replace("/sys/devices/system/cpu/cpufreq",str(self.tmp/"cpu")))
        self.write("dumpsys",'#!/bin/sh\nprintf "%s\\n" "$SUPERVISION_DUMP"\n')
        (self.tmp/"dumpsys").chmod(0o755)
        for dump in ["", SUPERVISION_INACTIVE.replace("supervisionEnabled: false","supervisionEnabled: true"), SUPERVISION_INACTIVE]:
            subprocess.run(["sh","./service.sh"],cwd=self.tmp,env=self.env(**{**env,"SUPERVISION_DUMP":dump}),check=True,timeout=8)
            self.assertEqual((self.policy/"scaling_max_freq").read_text().strip(),
                             "2745600" if dump==SUPERVISION_INACTIVE else "2841600")
            self.assertIn("verified" if dump==SUPERVISION_INACTIVE else "supervision-check-failed",
                          (self.tmp/"status.txt").read_text())

    def test_policy_service_absent(self):
        self.call("tune","PERSONAL\n1\nAPPLY\n",DPM="",CMD_DPM="",ADMIN_FEATURE="false",POLICY_SERVICE="not found")
        self.assertTrue(self.files("undo*"))

    def test_generic_serial(self):
        self.call("check",SERIAL="0123456789ABCDEF")
        self.call("tune","PERSONAL\n1\nAPPLY\n",SERIAL="0123456789ABCDEF",fail=True)
        self.call("start",SERIAL="0123456789ABCDEF",fail=True)
        self.assertFalse(self.files("undo*"))

    def test_no_screen_signal(self):
        self.add_watch_fixtures()
        self.write("missing")
        self.call("root","PERSONAL\nROOT\n1\nSCREEN\nCHECK\n",fail=True)
        self.assertFalse(self.files("*.zip"))

    def screen_run(self, mode):
        self.add_watch_fixtures()
        if mode:
            self.write(mode)
        self.call("root","PERSONAL\nROOT\n1\nSCREEN\nCHECK\n")
        with zipfile.ZipFile(self.files("*.zip")[0]) as z:
            self.assertIsNone(z.testzip())
            service=z.read("service.sh").decode()
            self.assertNotIn("@",service)
            self.assertNotIn("TESTPHONE1",service)
            self.write("service.sh",service.replace("/sys/devices/system/cpu/cpufreq",str(self.tmp/"cpu")))
        busybox=shutil.which("busybox")
        shell=[busybox,"ash"] if busybox else ["bash"]
        subprocess.run(shell+["./service.sh"],cwd=self.tmp,env=self.env(),check=True,timeout=13)
        self.assertEqual((self.tmp/"captured").read_text().strip(),"2745600")
        self.assertEqual((self.policy/"scaling_max_freq").read_text().strip(),
                         "2300000" if mode=="drift" else "2841600")
        self.assertFalse(self.files(".yaads-events-*"))

    def test_screen_restore(self):
        self.screen_run("")

    def test_screen_drift(self):
        self.screen_run("drift")

    def test_screen_listener_exit(self):
        self.screen_run("dropped")

    def test_module(self):
        self.call("root","PERSONAL\nROOT\n1\nMODULE\n")
        with zipfile.ZipFile(self.files("*.zip")[0]) as z:
            self.assertIsNone(z.testzip())
            self.assertEqual(set(z.namelist()),{"module.prop","skip_mount","customize.sh","service.sh"})
            for name in z.namelist():
                s=z.read(name).decode()
                self.assertNotIn("TESTPHONE1",s)
                self.assertNotIn("\r",s)
                self.assertNotIn("@",s)
                self.write(name,s.replace("/sys/devices/system/cpu/cpufreq",str(self.tmp/"cpu")))
        install='abort(){ exit 1; }; ui_print(){ :; }; BOOTMODE=true; . ./customize.sh'
        for env in [{},{"SERIAL":"WRONGPHONE"},{"BUILD":"new"}]:
            p=subprocess.run(["sh","-c",install],cwd=self.tmp,env=self.env(**env))
            self.assertEqual(p.returncode,1 if env else 0)
        for env in [{"SERIAL":"WRONGPHONE"},{"BUILD":"new"},{"DPM":"1 owner:"},{}]:
            subprocess.run(["sh","./service.sh"],cwd=self.tmp,env=self.env(**env),check=True)
            self.assertEqual((self.policy/"scaling_max_freq").read_text().strip(),"2841600" if env else "2745600")
        self.assertIn("verified",(self.tmp/"status.txt").read_text())


if __name__ == "__main__":
    unittest.main(verbosity=2)
