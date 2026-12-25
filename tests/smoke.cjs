const vm=require('vm'),fs=require('fs'),assert=require('assert'),code=fs.readFileSync(require('path').join(__dirname,'..','Toolkit.js'),'utf8');
const files={};let t=0;
function phone(id,model,api){return {id,model,api,pk:{'com.amazon.kindle':'0','com.amazon.widgets':'3','com.google.android.gms':'1','com.facebook.services':'1'},wm:{size:'reset',density:'reset'},kv:{window_animation_scale:'0',transition_animation_scale:'1.0'}}}
function test(d,menu,answers,err=false,other=null){
let logs=[],mock={GetParentFolderName:()=>'.',FolderExists:()=>true,FileExists:x=>x in files,CreateTextFile(x){assert(!(x in files));return {Write:s=>files[x]=s,Close(){}}},MoveFile(x,y){files[y]=files[x];delete files[x]},OpenTextFile(x){let a=files[x].trim().split('\r\n');return {ReadLine:()=>a.shift(),get AtEndOfStream(){return !a.length},Close(){}}},Exec(cmd){
let a=cmd.split(' '),p=a.at(-1),r='';if(p=='devices')r='List of devices attached\n'+(other?other.id+' device\n':'')+d.id+' device';
else if(other&&a[2]==other.id){assert.equal(p,'ro.product.model');r=other.model}
else{
 assert.equal(a[2],d.id);a=a.slice(4);
 if(p=='get-serialno')r=d.id;
 else if(a[0]=='su'){
  assert(['6','7'].includes(menu));
  (d.calls ||= []).push(cmd);
  r=cmd.includes('id -u')?(d.root?'0':'2000'):'fixture';
 }
 else if(a[0]=='getprop')r=p.endsWith('sdk')?d.api:p.endsWith('model')?d.model:'test';
 else if(p=='get-current-user')r=d.user||'0';
 else if(a[1]=='list')r=Object.keys(d.pk).filter(k=>d.pk[k]!='3').map(x=>'package:'+x).join('\n');
 else if(a[1]=='package'&&a[0]=='dumpsys')r='User 0: installed=true enabled='+d.pk[p];
 else if(a[0]=='pm')d.pk[p]={'disable-user':'3',enable:'1','default-state':'0'}[a[1]];
 else if(a[0]=='settings'){if(a[1]=='get')r=d.kv[p]??'null';else if(a[1]=='delete')delete d.kv[p];else d.kv[a[3]]=p;}
 else if(a[0]=='wm'){let k=a[1];if(a.length==3){if(d.broken&&k=='density')throw Error('denied');d.wm[k]=p;}else r='Physical '+k+': '+(k=='size'?'1080x2160':'480')+(d.wm[k]=='reset'?'':'\nOverride '+k+': '+d.wm[k]);}
 else if(a[2]=='resolve-activity')r='com.example.launcher/.Home';else if(a[0]=='dumpsys'&&a[1]=='gfxinfo')r='Total frames rendered: 150';
 else if(p=='help')r='speed-profile';
 else if(a[2]=='compile'){d.compiled=p;r='Success';}
 else r='Unavailable';
}
return {Status:1,ExitCode:0,StdOut:{ReadAll:()=>r},StdErr:{ReadAll:()=>''}}}};
let failed=false;vm.runInNewContext(code,{ActiveXObject:function(){return mock},WScript:{Arguments:function(x){return menu},Echo:s=>logs.push(s),StdIn:{ReadLine(){assert(answers.length);return answers.shift()}},Quit(){failed=true}}});
assert.equal(failed,err,logs.join('\n'));assert.equal(answers.length,0);console.log(++t,d.model,logs.at(-1))}
let a=phone('aa','SM-F936U','35'),b=phone('bb','SM-G960U','29'),c=phone('cc','PH-1','29'),d=phone('dd','Phone 2','28'),m=phone('mm','XT1929-4','28');
m.wm={size:'810x1620',density:'360'};
test(a,'2',['2','a','a','y','APPLY'],false,b);assert.equal(a.wm.size,'reset');assert.equal(a.pk['com.google.android.gms'],'1');
test(b,'2',['a','a','y','y','APPLY']);assert.equal(b.wm.size,'810x1620');assert.equal(b.wm.density,'360');
test(a,'2',[],true);test(a,'3',['RESTORE']);assert.equal(a.pk['com.amazon.widgets'],'3');assert.equal(a.pk['com.facebook.services'],'1');assert.equal(a.kv.window_animation_scale,'0');assert.equal(a.kv.animator_duration_scale,undefined);assert.equal(b.pk['com.amazon.kindle'],'3');
test(b,'3',['RESTORE']);assert.equal(b.wm.size,'reset');
test(c,'2',['a','','y','y','']);assert.equal(c.pk['com.amazon.kindle'],'0');
test(d,'4',['com.google.android.gms','P','COMPILE']);assert.equal(d.compiled,'com.google.android.gms');
test(m,'2',['a','','y','y','APPLY']);assert.equal(m.wm.density,'360');test(m,'3',['RESTORE']);assert.equal(m.wm.size,'810x1620');
d.broken=true;test(d,'2',['a','','y','y','APPLY'],true);d.broken=false;test(d,'3',['RESTORE']);assert.equal(d.wm.size,'reset');
c.user='10';test(c,'2',[],true);test(c,'1',[]);c.user='0';test(c,'4',['evil;cmd'],true)
test(c,'5',['y','']);
test(c,'6',['']);assert(!c.calls);
test(c,'7',['ROOT'],true);assert.equal(c.calls.length,1);
c.root=true;c.calls=[];test(c,'6',['ROOT']);assert.equal(c.calls.length,5);assert(c.calls.some(x=>x.includes('/proc/swaps')));
c.calls=[];test(c,'7',['ROOT']);assert.equal(c.calls.length,3);assert(c.calls.some(x=>x.includes('scaling_governor')));
assert(c.calls.every(x=>!/\b(put|setprop|disable-user|rm|chmod)\b/.test(x)));
console.log('Passed '+t+' mock runs.');
