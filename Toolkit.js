// Android Tune | Windows Script Host JScript. No internet, root or downloads.
var fs=new ActiveXObject("Scripting.FileSystemObject"), sh=new ActiveXObject("WScript.Shell");
var dir=fs.GetParentFolderName(WScript.ScriptFullName), adb=fs.FileExists(dir+"\\adb.exe")?'"'+dir+'\\adb.exe"':"adb.exe";
var id="", folder="", model="", device="", sdk="", brand="", signature="", fold=false;
var keys=["window_animation_scale","transition_animation_scale","animator_duration_scale"];
var groups=[
 ["Amazon + Audible (also stops Photos sync, Alexa shortcuts and widgets)","com.amazon.alphafirstrun com.amazon.appmanager com.amazon.avod.thirdpartyclient com.amazon.clouddrive.photos com.amazon.dee.app com.amazon.device.information.provider com.amazon.kindle com.amazon.mp3 com.amazon.mShop.android.shopping com.amazon.widgets com.audible.application com.motorola.motoalexa"],
 ["Meta preload services (may affect Facebook app updates)","com.facebook.appmanager com.facebook.services com.facebook.system"],
 ["Motorola retail demo","com.motorola.demo com.motorola.demo.env"],
 ["Motorola diagnostics (may affect support and bug reports)","com.motorola.motocare com.motorola.motocare.internal com.motorola.bug2go"],
 ["Samsung optional apps (review individually)","com.samsung.android.app.tips com.samsung.android.kidsinstaller com.samsung.android.app.spage com.samsung.android.arzone com.samsung.android.aremoji"]
];
function log(s){WScript.Echo(s);}
function fail(s){throw new Error(s);}
function trim(s){return s.replace(/^\s+|\s+$/g,"");}
function input(s){log(s);return trim(WScript.StdIn.ReadLine());}
function yes(s){return /^y(es)?$/i.test(input(s+" [y/N]"));}
function has(a,v){for(var i=0;i<a.length;i++)if(a[i]===v)return true;return false;}
function run(cmd){
 var p=sh.Exec(adb+(id?' -s '+id:'')+' '+cmd);
 var r=trim(p.StdOut.ReadAll()),err=trim(p.StdErr.ReadAll());
 while(p.Status===0)WScript.Sleep(30);
 if(p.ExitCode!==0 || /^(Error:|Failure|Exception occurred|SecurityException|java\.lang\.|Permission denied|Unknown command)/im.test(r) || /error:|denied|exception/i.test(err))
  fail(cmd+" failed. "+(err+" "+r).substr(0,240));
 return r;
}
function shell(c){return run("shell "+c);}
function prop(k){return shell("getprop ro."+k);}
function optional(c){try{return shell(c);}catch(e){return "Unavailable";}}
function select(){
 if(!fs.FileExists(dir+"\\adb.exe") && fs.FileExists(dir+"\\platform-tools\\adb.exe"))adb='"'+dir+'\\platform-tools\\adb.exe"';
 var lines=run("devices").split(/\r?\n/), ids=[], labels=[];
 for(var i=0;i<lines.length;i++){
  var m=lines[i].match(/^([a-zA-Z0-9_.-]+)\s+device\s*$/);
  if(m){ids.push(m[1]);id=m[1];labels.push(optional("getprop ro.product.model"));id="";}
 }
 if(!ids.length)fail("Connect a USB phone, unlock the screen and accept USB debugging. Check adb devices.");
 for(i=0;i<ids.length;i++)log("  "+(i+1)+"  "+labels[i]+"   "+ids[i]);
 var n=ids.length==1?1:Number(input("Select a device number"));
 if(!(n>=1&&n<=ids.length&&n==Math.floor(n)))fail("Invalid device.");
 id=ids[n-1];brand=prop("product.manufacturer");model=prop("product.model");device=prop("product.device");sdk=prop("build.version.sdk");
 if(!brand||!model||!device||!/^\d+$/.test(sdk))fail("Incomplete device identity.");
 signature=[id,model,device,sdk].join("|");
 fold=/fold|flip|SM-F\d|SM-W20|zfold|q[2-9]q|winner/i.test(model+" "+device);
 var slug="";for(i=0;i<id.length;i++)slug+=("000"+id.charCodeAt(i).toString(16)).slice(-4);
 folder=dir+"\\Devices";if(!fs.FolderExists(folder))fs.CreateFolder(folder);
 folder+="\\USB-"+slug;if(!fs.FolderExists(folder))fs.CreateFolder(folder);
 log("\n"+brand+" "+model+"   Android "+prop("build.version.release")+"   API "+sdk+"   "+device);
 log("Local files  "+folder);
}
function guard(){
 if(Number(sdk)<26)fail("Read-only mode below Android 8.");
 if(shell("am get-current-user")!="0")fail("Switch to the primary owner first.");
 if([run("get-serialno"),prop("product.model"),prop("product.device"),prop("build.version.sdk")].join("|")!==signature)fail("Device changed.");
}
function write(path,lines){
 var f=fs.CreateTextFile(path,false,true);
 f.Write(lines.join("\r\n")+"\r\n");f.Close();
}
function report(){
 var rows=[brand+" "+model+" / "+device+" / API "+sdk+" / "+new Date(),"Security patch "+optional("getprop ro.build.version.security_patch")];
 function collect(cmd,re,limit){
  var lines=optional(cmd).split(/\r?\n/),count=0;
  rows.push("\n"+cmd);
  for(var i=0;i<lines.length&&count<limit;i++)if(lines[i]=="Unavailable"||re.test(lines[i])){rows.push(lines[i]);count++;}
  if(!count)rows.push("No matching fields.");
 }
 collect("wm size",/./,3);collect("wm density",/./,3);
 collect("df -h /data",/./,3);
 collect("cat /proc/meminfo",/^(MemAvailable|MemTotal|SwapFree|SwapTotal):/,4);
 collect("dumpsys battery",/^\s*(status|level|temperature|health|USB powered|AC powered):/,6);
 collect("dumpsys cpuinfo",/./,10);
 for(var i=0;i<keys.length;i++)rows.push(keys[i]+" "+optional("settings get global "+keys[i]));
 rows.push("Battery saver "+optional("settings get global low_power"));
 log(rows.join("\n"));write(folder+"\\Report-"+new Date().getTime()+".txt",rows);
}
function pkgState(p){
 var m=shell("dumpsys package "+p).match(/User 0:[^\r\n]*\benabled=([0-4])\b/);
 if(!m)fail("Cannot verify package state for "+p);
 return m[1];
}
function allowed(p){
 for(var i=0;i<groups.length;i++)if(has(groups[i][1].split(" "),p))return true;
 return false;
}
function planApps(plan){
 var list=shell("pm list packages -s -e --user 0").split(/\r?\n/);
 for(var i=0;i<groups.length;i++){
  var names=groups[i][1].split(" "),found=[];
  for(var j=0;j<names.length;j++)if(has(list,"package:"+names[j]))found.push(names[j]);
  if(!found.length)continue;
  log("\n"+groups[i][0]+"\n  "+found.join("\n  "));
  var choice=input("A = disable group, P = pick individually, Enter = keep").toUpperCase();
  for(j=0;j<found.length;j++)if(choice=="A"||(choice=="P"&&yes("Disable "+found[j]+"?"))){
   var v=pkgState(found[j]);if(v=="0"||v=="1")plan.push([found[j],v,"3"]);
  }
 }
}
function display(k){
 var s=shell("wm "+k), pat=k=="size"?/(\d+x\d+)/:/(\d+)/;
 var base=s.split(/\r?\n/)[0].match(pat),over=s.match(/Override (?:size|density):\s*(\d+(?:x\d+)?)/i);
 if(!base||(!over&&/override/i.test(s)))fail("Unknown display format.");
 return [base[1],over?over[1]:"reset"];
}
function scale(a){return Math.round(Number(a)*.75);}
function resolution(plan){
 if(fold){log("Display scaling excluded for foldables.");return;}
 if(!yes("Is this a conventional single-screen phone AND do you want 75% resolution? May blur text or disrupt layout."))return;
 var a=display("size"),d=display("density"),parts=a[0].split("x"),w=scale(parts[0]),h=scale(parts[1]),dpi=scale(d[0]);
 if(a[1]!="reset"||d[1]!="reset"){log("Existing overrides preserved.");return;}
 if(w<720||h<w||dpi<160||dpi>800||w>2160||h>4320){log("Display outside supported range. Skipped.");return;}
 plan.push(["size","reset",w+"x"+h],["density","reset",String(dpi)]);
}
function value(k){
 if(allowed(k))return pkgState(k);
 if(has(keys,k))return shell("settings get global "+k);
 return display(k)[1];
}
function validate(a){
 var k=a[0],v=a[1],t=a[2];
 if(a.length!=3)fail("Invalid backup.");
 if(allowed(k)&&/^[01]$/.test(v)&&t=="3")return;
 if(has(keys,k)&&/^(null|\d+(\.\d+)?)$/.test(v)&&t=="0.5")return;
 if(!fold&&v=="reset"&&((k=="size"&&/^\d{3,4}x\d{3,4}$/.test(t))||(k=="density"&&/^\d{3}$/.test(t))))return;
 fail("Invalid or unsupported setting in backup.");
}
function setValue(k,v){
 if(allowed(k))shell("pm "+(v=="3"?"disable-user":v=="0"?"default-state":"enable")+" --user 0 "+k);
 else if(has(keys,k))shell("settings "+(v=="null"?"delete global "+k:"put global "+k+" "+v));
 else shell("wm "+k+" "+v);
 if(value(k)!==v)fail("Verification failed for "+k);
}
function change(undo){
 guard();
 var file=folder+"\\Undo.txt",plan=[],i,k,v,rows=[signature];
 if(undo){
  if(!fs.FileExists(file))fail("No active backup for this device.");
  var f=fs.OpenTextFile(file,1,false,-1);
  if(f.ReadLine()!==signature)fail("Backup does not match this device and Android API.");
  while(!f.AtEndOfStream)plan.push(f.ReadLine().split(" "));
  f.Close();plan.reverse();
 }else{
  if(fs.FileExists(file))fail("Active backup found. Restore before another tuning pass.");
  planApps(plan);
  if(yes("Shorten animations above 0.5x to 0.5x?")){
   for(i=0;i<keys.length;i++){
    k=keys[i];v=value(k);
    if(v=="null"||Number(v)>0.5)plan.push([k,v,"0.5"]);
   }
  }
  resolution(plan);
 }
 if(!plan.length){log("No changes selected or needed.");return;}
 log("\nReview for "+model+" ("+id+")   Package states: 0 default, 1 enabled, 3 disabled for owner.");
 for(i=0;i<plan.length;i++){
  var a=plan[i];validate(a);rows.push(a.join(" "));
  log(a[0]+"   "+a[undo?2:1]+" -> "+a[undo?1:2]);
 }
 var word=undo?"RESTORE":"APPLY";
 if(input("Type "+word+" to proceed, Enter to cancel.")!==word)return;
 guard();
 if(!undo)write(file,rows);
 var errors=0;
 for(i=0;i<plan.length;i++){
  var item=plan[i],dest=item[undo?1:2];
  try{
   if(value(item[0])!==dest)setValue(item[0],dest);
   log("Verified    "+item[0]);
  }catch(e){
   log("FAILED  "+item[0]+"  "+e.message);errors++;
   if(!undo)break;
  }
 }
 if(errors)fail("Incomplete. Backup retained. Reconnect the same phone and run Restore. Check any display changes.");
 if(undo)fs.MoveFile(file,folder+"\\Restored-"+new Date().getTime()+".txt");
 log(undo?"Restored and verified.":"Verified. Keep the Devices folder for Restore.");
}
function art(){
 guard();
 var help=optional("cmd package help");
 if(!/speed-profile/.test(help)){log("Profile compilation not advertised. Skipped.");return;}
 log("Optional ART compilation for one app. This uses CPU, storage and battery. Gains vary.");
 log("Android manages compiled code separately. Restore cannot undo compilation.");
 var name=input("Enter a package ID such as com.android.settings or press Enter to cancel.");
 if(!name)return;
 if(!/^[A-Za-z][A-Za-z0-9_]*(\.[A-Za-z0-9_]+)+$/.test(name)||!has(shell("pm list packages --user 0").split(/\r?\n/),"package:"+name))fail("Unknown package.");
 var mode=input("P = speed-profile, F = full speed compilation (more storage), Enter = cancel").toUpperCase();
 if(mode!="P"&&mode!="F")return;
 if(input("Type COMPILE for "+name+" on "+model)!="COMPILE")return;
 guard();
 var r=shell("cmd package compile -m "+(mode=="P"?"speed-profile":"speed")+" -f "+name);
 log(r||"No confirmation returned. Check device support.");
}
function benchmark(){
 guard();
 var info=shell("cmd package resolve-activity --brief --user 0 -a android.intent.action.MAIN -c android.intent.category.HOME");
 var match=info.match(/^([a-zA-Z][a-zA-Z0-9_.]+)\//m);
 if(!match||match[1]=="android")fail("Pick a default launcher first.");
 var pkg=match[1];
 if(!yes("Reset only the frame statistics for "+pkg+" and measure a fresh sample?"))return;
 shell("dumpsys gfxinfo "+pkg+" reset");
 input("Swipe around Home and open the app drawer repeatedly for 30 seconds. Press Enter when finished.");
 var lines=shell("dumpsys gfxinfo "+pkg).split(/\r?\n/),rows=[model+" / "+pkg+" / "+new Date(),optional("wm size"),optional("wm density")];
 for(var i=0;i<lines.length;i++)if(/Total frames rendered|Janky frames|percentile|Number (Missed|Slow|Frame|High)/i.test(lines[i]))rows.push(lines[i]);
 if(rows.length==3)fail("No frame statistics returned.");
 log(rows.join("\n"));write(folder+"\\Frames-"+new Date().getTime()+".txt",rows);
}
// Root is opt-in per report. Only fixed read commands reach su.
function rootReport(cpu){
 guard();
 var probes=cpu?[
  ["CPU frequency policies (kHz)", "for p in /sys/devices/system/cpu/cpufreq/policy*; do echo $p; for f in related_cpus scaling_governor scaling_cur_freq scaling_min_freq scaling_max_freq; do if [ -r $p/$f ]; then echo $f; cat $p/$f; fi; done; done"],
  ["Online CPU cores","cat /sys/devices/system/cpu/online"]
 ]:[
  ["Swap devices (KiB)","cat /proc/swaps"],
  ["ZRAM capacity (bytes)","cat /sys/block/zram*/disksize"],
  ["ZRAM mm_stat (first three fields are original, compressed and allocated bytes)","cat /sys/block/zram*/mm_stat"],
  ["Compression algorithms (active in brackets)","cat /sys/block/zram*/comp_algorithm"]
 ];
 log("Read-only root report for "+model+". Your root manager may prompt for Shell access.");
 log("Prefer a temporary grant. Revoke Shell access after use.");
 if(input("Type ROOT to request access, Enter to cancel.")!="ROOT")return;
 function su(cmd){return shell("su -c '"+cmd+"'");}
 try{if(su("id -u")!=="0")fail("Denied");}
 catch(e){fail("Root unavailable or denied. No changes made. Options 1-5 work without root.");}
 var rows=[model+" / "+device+" / "+new Date()],kind=cpu?"CPU":"Swap";
 for(var i=0;i<probes.length;i++){
  rows.push("\n"+probes[i][0]);
  try{rows.push(su(probes[i][1])||"Unavailable");}catch(e){rows.push("Unavailable or denied");}
 }
 log(rows.join("\n"));write(folder+"\\"+kind+"-"+new Date().getTime()+".txt",rows);
}
function main(){
 log("YAADS   /   Yet Another Android Debloat Script\n");
 select();
 var m=WScript.Arguments.length?WScript.Arguments(0):input("\n1  Health report\n2  Preview and tune\n3  Restore\n4  Compile one app\n5  Launcher frame test\n6  Root - swap and ZRAM report\n7  Root - CPU policy report\nEnter to exit");
 if(m=="1")report();
 else if(m=="2"||m=="3")change(m=="3");
 else if(m=="4")art();
 else if(m=="5")benchmark();
 else if(m=="6"||m=="7")rootReport(m=="7");
}
try{main();}catch(e){log("Stopped. "+e.message);WScript.Quit(1);}
