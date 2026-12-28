
const invoke=window.__TAURI__.core.invoke;
const $=id=>document.getElementById(id);
function setStatus(t){$('status').textContent=t||''}
function show(r){const out=[r.stdout,r.stderr].filter(Boolean).join('\n');$('output').textContent=out||('退出码 exit code: '+r.exit_code);setStatus('完成，退出码 '+r.exit_code+(r.exit_code===0?' ✅':'（非 0 请看下方说明）'))}
async function run(args){setStatus('运行中…');try{const r=await invoke('run_cli',{args});show(r);return r}catch(e){setStatus('出错：'+e);$('output').textContent=String(e);return null}}
let lang='zh';$('langBtn').onclick=()=>{lang=lang==='zh'?'en':'zh';document.documentElement.lang=lang==='zh'?'zh-CN':'en';document.querySelectorAll('[data-en]').forEach(el=>{if(!el.dataset.zh)el.dataset.zh=el.textContent;el.textContent=lang==='zh'?el.dataset.zh:el.dataset.en});$('langBtn').textContent=lang==='zh'?'English':'中文'};
if(window.__TAURI__.event){window.__TAURI__.event.listen("enclofit"+'://drag-state',e=>{const z=$('dropZone');if(z)z.classList.toggle('over',!!e.payload)});window.__TAURI__.event.listen("enclofit"+'://file-dropped',e=>{if(window.onDrop)window.onDrop(e.payload)})}

const PRESETS={pi:{inner_length:90,inner_width:62,inner_height:28,wall_thickness:2,corner_radius:4,screw_hole_diameter:3,screw_post_inset:6,vent_slot_count:8,cable_width:12,cable_height:8,vent_enabled:true,cable_enabled:true},
uno:{inner_length:74,inner_width:59,inner_height:32,wall_thickness:2,corner_radius:4,screw_hole_diameter:3,screw_post_inset:6,vent_slot_count:6,cable_width:14,cable_height:8,vent_enabled:true,cable_enabled:true},
nano:{inner_length:51,inner_width:24,inner_height:16,wall_thickness:1.6,corner_radius:3,screw_hole_diameter:2.5,screw_post_inset:5,vent_slot_count:3,cable_width:10,cable_height:6,vent_enabled:true,cable_enabled:true},
esp32:{inner_length:58,inner_width:38,inner_height:20,wall_thickness:1.6,corner_radius:3,screw_hole_diameter:2.5,screw_post_inset:5,vent_slot_count:3,cable_width:10,cable_height:6,vent_enabled:false,cable_enabled:true},
large:{inner_length:160,inner_width:110,inner_height:55,wall_thickness:3,corner_radius:6,screw_hole_diameter:4,screw_post_inset:8,vent_slot_count:12,cable_width:20,cable_height:12,vent_enabled:true,cable_enabled:true}};
$('preset').onchange=()=>{const p=PRESETS[$('preset').value];for(const k in p){const el=$(k);if(el.type==='checkbox')el.checked=p[k];else el.value=p[k]}};
async function generate(outDir){
 const num=id=>parseFloat($(id).value);
 const params={inner_length:num('inner_length'),inner_width:num('inner_width'),inner_height:num('inner_height'),wall_thickness:num('wall_thickness'),corner_radius:num('corner_radius'),screw_hole_diameter:num('screw_hole_diameter'),screw_post_inset:num('screw_post_inset'),vent_enabled:$('vent_enabled').checked,vent_slot_count:parseInt($('vent_slot_count').value,10),cable_enabled:$('cable_enabled').checked,cable_width:num('cable_width'),cable_height:num('cable_height'),cable_position:num('inner_length')/2};
 if(Object.values(params).some(v=>typeof v==='number'&&isNaN(v))){setStatus('有参数没填数字，请检查');return}
 const pf=await invoke('write_temp',{name:'enclofit-params.json',content:JSON.stringify(params,null,2)});
 const sep=outDir.includes('\\')?'\\':'/';
 const r=await run(['--params',pf,'--out',outDir+sep+'enclosure','--lang',lang]);
 if(r&&r.exit_code===0){try{const rep=await invoke('read_text',{path:outDir+sep+'enclosure-report.txt'});$('output').textContent=rep+'\n\n文件在：'+outDir}catch(e){}}
}
$('genBtn').onclick=async()=>{generate(await invoke('downloads_dir'))};
$('genPickBtn').onclick=async()=>{const d=await invoke('pick_folder',{title:'选输出文件夹'});if(d)generate(d)};
