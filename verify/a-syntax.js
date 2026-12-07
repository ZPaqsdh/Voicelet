
'use strict';
/* ================= 状态与持久化 ================= */
const LS_KEY='minivoco_proto_a_v1';
const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
/* 提示条挂到主窗口内部底部居中；最小化到托盘时跟随到屏幕底部 */
const toastEl=document.createElement('div');toastEl.className='toast';toastEl.id='toast';toastEl.setAttribute('role','status');toastEl.setAttribute('aria-live','polite');
$('#window').appendChild(toastEl);
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const now=()=>{const d=new Date();const p=n=>String(n).padStart(2,'0');return p(d.getHours())+':'+p(d.getMinutes())+':'+p(d.getSeconds())};
const ICONS={
  mic:'<path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" x2="12" y1="19" y2="22"/>',
  check:'<path d="M20 6 9 17l-5-5"/>',
  download:'<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/>',
  pencil:'<path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/>',
  copy:'<rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  type:'<polyline points="4 7 4 4 20 4 20 7"/><line x1="9" x2="15" y1="20" y2="20"/><line x1="12" x2="12" y1="4" y2="20"/>',
  trash:'<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/>',
  sparkles:'<path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z"/>',
  clock:'<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>',
  cpu:'<rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 2v2"/><path d="M15 2v2"/><path d="M9 20v2"/><path d="M15 20v2"/><path d="M2 9h2"/><path d="M2 15h2"/><path d="M20 9h2"/><path d="M20 15h2"/>',
  alert:'<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"/><path d="M12 9v4"/><path d="M12 17h.01"/>',
  book:'<path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20"/>',
  user:'<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>'
};
const icon=(n,cls)=>'<svg class="ic'+(cls?' '+cls:'')+'" viewBox="0 0 24 24" aria-hidden="true">'+ICONS[n]+'</svg>';
const ENGINES={
  sensevoice:{name:'SenseVoice-Small',ds:'中英混说 · 自带标点 · 极速',meta:'约240MB · CPU 约0.1秒/句',gpu:false},
  qwen:{name:'Qwen3-ASR-1.7B',ds:'千问语音 · 上下文热词',meta:'约1.2GB · 建议GPU',gpu:true},
  firered:{name:'FireRedASR-AED-L',ds:'中文准确率天花板 · 中英',meta:'约1.1GB · 建议GPU',gpu:true}
};
const FUZZY_PAIRS=[['前文','千问'],['克里珀','Klipper'],['塞奥','SayAll']];
const SENTENCES=[
  '帮我把这段代码重构一下，注意保留原来的接口。',
  '打开前文工作助理，查一下最近的崩溃日志。',
  '明天上午十点提醒我开项目评审会。',
  '把 SayAll 的麦克风切换到塞奥模式试试。',
  '这个模型的中文理解能力最强，附加一点英文。',
  '前文说的那个方案再改一版，克里珀配置也同步更新。',
  '把音量调小一点'
];
function seed(){return {
  settings:{hotkey:{mods:[],code:'AltRight',label:'右Alt',modifierOnly:true},mode:'hold',dev:'cable',engine:'sensevoice',compute:'cpu',out:'type',speed:'normal',fallback:true,punc:true,fuzzy:true,learn:true,llm:false,mdir:'D:\\AAA\\APP\\Voicelet',llmCfg:{provider:'ollama',url:'http://localhost:11434/v1',key:'',model:'qwen2.5:7b'}},
  downloaded:{sensevoice:true,qwen:false,firered:false},
  hotwords:[
    {word:'千问工作助理',wrong:'前文工作助理',py:'qian wen',weight:'高',src:'导入'},
    {word:'SayAll',wrong:'塞奥',py:'say all',weight:'中',src:'手动'},
    {word:'Klipper',wrong:'clipper',py:'klipper',weight:'中',src:'导入'}
  ],
  history:[
    {ts:'16:31',dur:2.4,engine:'SenseVoice-Small',device:'CPU',ms:110,text:'帮我把这段代码重构一下，注意保留原来的接口。',fix:0},
    {ts:'16:30',dur:1.8,engine:'SenseVoice-Small',device:'CPU',ms:96,text:'打开千问工作助理，查一下最近的崩溃日志。',fix:1},
    {ts:'11:52',dur:3.1,engine:'SenseVoice-Small',device:'CPU',ms:137,text:'明天上午十点提醒我开项目评审会。',fix:0}
  ],
  candidates:[{wrong:'前文',right:'千问',count:2}],
  logs:['[init] 引擎 SenseVoice-Small 已加载（CPU）','[init] 音频设备 CABLE Output 就绪','[init] 全局热键 右Alt 已注册'],
  sentIdx:0
}}
let S=seed();
function save(){try{localStorage.setItem(LS_KEY,JSON.stringify(S))}catch(e){}}
function load(){try{const raw=localStorage.getItem(LS_KEY);if(raw){const o=JSON.parse(raw);S=Object.assign(seed(),o);S.settings=Object.assign(seed().settings,o.settings||{})}}catch(e){S=seed()}}
function log(msg){S.logs.push('['+now()+'] '+msg);if(S.logs.length>200)S.logs.shift();save()}
/* ================= Toast（官方：堆叠扇形/悬停展开/promise原地morph/滑走） ================= */
const tstack=document.createElement('div');tstack.className='tstack';tstack.id='tstack';
$('#window').appendChild(tstack);
const TOASTS=[];
function tLayout(){
  const hov=tstack.matches(':hover');
  TOASTS.forEach((t,i)=>{
    const fb=TOASTS.length-1-i;
    if(hov){t.el.style.transform='translateY('+(-fb*54)+'px) scale(1)';t.el.style.opacity='1'}
    else{t.el.style.transform='translateY('+(-fb*10)+'px) scale('+(1-fb*.05)+')';t.el.style.opacity=fb>2?'0':String(1-fb*.25)}
    t.el.style.zIndex=String(10+i);
  });
}
tstack.addEventListener('mouseenter',tLayout);
tstack.addEventListener('mouseleave',tLayout);
function tPush(kind,title,sub,action){
  const el=document.createElement('div');el.className='tst '+kind;
  const ic=kind==='ok'?'check':kind==='err'?'alert':'clock';
  el.innerHTML='<span class="tti">'+icon(ic,kind==='load'?'spin':'')+'</span><span class="ttx"></span>';
  const tx=el.querySelector('.ttx');tx.textContent=title;
  if(sub){const s=document.createElement('div');s.className='tsub';s.textContent=sub;tx.append(s)}
  if(action){const b=document.createElement('button');b.className='tact';b.textContent=action.label;b.onclick=()=>{action.onClick();tDrop(t)};el.append(b)}
  const x=document.createElement('button');x.className='tclose';x.setAttribute('aria-label','关闭提示');x.innerHTML=icon('alert');
  x.innerHTML='<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12"/></svg>';
  el.append(x);
  tstack.append(el);
  const t={el};TOASTS.push(t);x.onclick=()=>tDrop(t);
  tLayout();
  tstack.classList.toggle('detached',$('#window').classList.contains('hidden'));
  return t;
}
function tMorph(t,kind,title,sub){
  t.el.className='tst '+kind;
  t.el.querySelector('.tti').innerHTML=icon(kind==='ok'?'check':'alert');
  const tx=t.el.querySelector('.ttx');tx.textContent=title;
  if(sub){const s=document.createElement('div');s.className='tsub';s.textContent=sub;tx.append(s)}
}
function tDrop(t){
  const i=TOASTS.indexOf(t);if(i<0)return;TOASTS.splice(i,1);
  t.el.style.opacity='0';t.el.style.transform+=' translateX(48px)';
  setTimeout(()=>t.el.remove(),300);tLayout();
}
let toastTimer=null;
function toast(msg,kind,sub,action){
  const t=tPush(kind||'ok',msg,sub,action);
  clearTimeout(toastTimer);
  toastTimer=setTimeout(()=>tDrop(t),2400);
  return t;
}
async function toastPromise(task,msgs){
  const t=tPush('load',msgs.loading,msgs.sub);
  try{const r=await task();tMorph(t,'ok',msgs.success,msgs.oksub);setTimeout(()=>tDrop(t),2200);return r}
  catch(e){tMorph(t,'err',msgs.error||'操作失败',String(e&&e.message||e));setTimeout(()=>tDrop(t),3200);throw e}
}
/* ================= 导航 ================= */
const tabs=$$('#tablist [role=tab]');
function goPage(id){
  tabs.forEach(t=>{const on=t.dataset.page===id;t.classList.toggle('active',on);t.setAttribute('aria-selected',on);t.tabIndex=on?0:-1;
    /* ⑫ Bounce sidebar：选中弹一下 */
    if(on&&!REDUCE){t.classList.remove('bnc');void t.offsetWidth;t.classList.add('bnc')}});
  $$('.page').forEach(p=>p.classList.toggle('active',p.id===id));
  const pb=$('#tab-proto');if(pb)pb.classList.toggle('active',id==='p-demo');
  if(id==='p-hist'&&typeof renderProx==='function')renderProx();
}
tabs.forEach(t=>t.addEventListener('click',()=>goPage(t.dataset.page)));
const protoBtn=$('#tab-proto');if(protoBtn)protoBtn.addEventListener('click',()=>goPage('p-demo'));
$('#tablist').addEventListener('keydown',e=>{
  const i=tabs.indexOf(document.activeElement);if(i<0)return;let n=null;
  if(e.key==='ArrowDown'||e.key==='ArrowRight')n=(i+1)%tabs.length;
  if(e.key==='ArrowUp'||e.key==='ArrowLeft')n=(i-1+tabs.length)%tabs.length;
  if(e.key==='Home')n=0;if(e.key==='End')n=tabs.length-1;
  if(n!==null){e.preventDefault();tabs[n].focus();goPage(tabs[n].dataset.page)}
});
/* ================= 状态条 / 悬浮窗 ================= */
let runtime={state:'idle',device:'CPU',busy:false};
function runtimeDevice(){const c=S.settings.compute,e=ENGINES[S.settings.engine];if(c==='gpu')return e.gpu?'GPU':'CPU';if(c==='auto')return e.gpu?'GPU':'CPU';return 'CPU'}
function setState(st,msg){
  runtime.state=st;
  const chip=$('#chip-state');
  const map={idle:['● 就绪','pill ok'],rec:['● 录音中','pill rec'],busy:['● 识别中','pill gpu'],err:['● 错误','pill err']};
  const m=map[st]||map.idle;chip.textContent=m[0];chip.className=m[1];
  const fp=$('#fp');fp.classList.toggle('rec',st==='rec');
  $('#fpst').textContent=st==='rec'?'正在聆听… 松开结束':st==='busy'?'识别中…':st==='err'?(msg||'出错'):'待机 · 按'+S.settings.hotkey.label+'开始';
  $('#demowave').classList.toggle('on',st==='rec');
  const ds=$('#demostatus');ds.classList.toggle('err',st==='err');
  if(msg!==undefined)ds.textContent=msg;
  else ds.textContent=st==='rec'?'正在聆听… 松开热键或按钮结束':st==='busy'?'本地识别中…':st==='idle'?'待机 · 按住按钮或全局热键开始':ds.textContent;
  $('#holdbtn').classList.toggle('rec',st==='rec');
  $('#holdbtn').innerHTML=icon('mic','lg')+(st==='rec'?'松开结束录音':'按住说话（松开结束）');
  /* ① 语音条 ⑪ 点阵球 ④ 状态行 联动 */
  const fpico=$('#fpico');
  if(fpico)fpico.innerHTML=st==='rec'?'<rect x="6" y="4" width="4" height="16" fill="currentColor" stroke="none"/><rect x="14" y="4" width="4" height="16" fill="currentColor" stroke="none"/>':ICONS.mic;
  if(typeof VN!=='undefined'){if(st==='rec'&&!VN.on)vnStart();else if(st!=='rec'&&VN.on)vnStop()}
  if(typeof moSet==='function')moSet(st==='rec'?'listening':st==='busy'?'thinking':'idle');
  if(typeof aisSet==='function'){
    if(st==='rec')aisSet({lb:'正在聆听',ico:'mic',pulse:true,act:true});
    else if(st==='busy')aisSet({lb:'本地识别中',ico:'cpu',spin:true,act:true});
    else if(st==='err')aisSet({lb:msg||'出错',ico:'alert',err:true});
    else if(msg&&msg.startsWith('完成'))aisSet({lb:'完成',ico:'check',done:true,dt:msg.replace('完成 · ','')});
    else aisSet({lb:'待机',ico:'cpu'});
  }
}
function refreshChips(){
  $('#chip-engine').textContent=ENGINES[S.settings.engine].name;
  runtime.device=runtimeDevice();
  $('#chip-device').innerHTML=icon('cpu')+runtimeDevice();
  $('#chip-hotkey').textContent=S.settings.hotkey.label+(S.settings.mode==='hold'?' 按住':' 切换');
  $('#chip-dev-audio').textContent=$('#dev').selectedOptions[0].textContent.split(' (')[0];
  $('#keycap').textContent=S.settings.hotkey.label;
  $('#memval').textContent='内存占用 '+(S.settings.engine==='sensevoice'?310:1180)+'MB';
  const dd=$('#dl-dest');if(dd)dd.textContent=S.settings.mdir;
}
/* ================= 设置控件绑定 ================= */
function bindSettings(){
  $$('input[name=mode]').forEach(r=>{r.checked=r.value===S.settings.mode;r.onchange=()=>{S.settings.mode=r.value;save();refreshChips();log('触发模式='+r.value)}});
  $$('input[name=cpu]').forEach(r=>{r.checked=r.value===S.settings.compute;r.onchange=()=>{S.settings.compute=r.value;save();refreshChips();log('计算设备='+r.value+' → 运行 '+runtimeDevice());toast('计算设备：'+runtimeDevice())}});
  $$('input[name=out]').forEach(r=>{r.checked=r.value===S.settings.out;r.onchange=()=>{S.settings.out=r.value;save();log('输出方式='+r.value)}});
  $('#dev').value=S.settings.dev;$('#dev').onchange=e=>{S.settings.dev=e.target.value;save();refreshChips();log('输入设备='+e.target.value)};
  $('#speed').value=S.settings.speed;$('#speed').onchange=e=>{S.settings.speed=e.target.value;save()};
  $('#mdir').value=S.settings.mdir;$('#mdir').onchange=e=>{S.settings.mdir=e.target.value;save();refreshChips();log('模型目录='+e.target.value)};
  const sw={'sw-fallback':'fallback','sw-punc':'punc','sw-fuzzy':'fuzzy','sw-learn':'learn','sw-llm':'llm'};
  Object.entries(sw).forEach(([id,key])=>{const el=$('#'+id);el.checked=S.settings[key];el.onchange=()=>{S.settings[key]=el.checked;save();log(key+'='+el.checked);if(key==='llm')syncLlmGroup()}});
  syncLlmGroup();bindLlm();
}
/* ================= LLM API 接入 ================= */
const LLM_DEFAULTS={ollama:{url:'http://localhost:11434/v1',model:'qwen2.5:7b'},openai:{url:'https://api.openai.com/v1',model:'gpt-4o-mini'},dashscope:{url:'https://dashscope.aliyuncs.com/compatible-mode/v1',model:'qwen-plus'},deepseek:{url:'https://api.deepseek.com/v1',model:'deepseek-chat'},zhipu:{url:'https://open.bigmodel.cn/api/paas/v4',model:'glm-4-flash'},silicon:{url:'https://api.siliconflow.cn/v1',model:'Qwen/Qwen2.5-7B-Instruct'}};
function syncLlmGroup(){$('#llm-group').style.display=S.settings.llm?'':'none'}
function bindLlm(){
  const c=S.settings.llmCfg;
  $('#llm-provider').value=c.provider;$('#llm-url').value=c.url;$('#llm-key').value=c.key;$('#llm-model').value=c.model;
  $('#llm-provider').onchange=e=>{c.provider=e.target.value;const d=LLM_DEFAULTS[c.provider];c.url=d.url;c.model=d.model;$('#llm-url').value=d.url;$('#llm-model').value=d.model;save();log('LLM 服务商='+c.provider)};
  $('#llm-url').onchange=e=>{c.url=e.target.value;save()};
  $('#llm-key').onchange=e=>{c.key=e.target.value;save()};
  $('#llm-model').onchange=e=>{c.model=e.target.value;save()};
}
$('#llm-key-toggle').addEventListener('click',e=>{const i=$('#llm-key');const show=i.type==='password';i.type=show?'text':'password';e.currentTarget.textContent=show?'隐藏':'显示'});
$('#llm-test').addEventListener('click',async()=>{
  const c=S.settings.llmCfg;const st=$('#llm-status');
  if(c.provider!=='ollama'&&!c.key){st.textContent='请先填写 API Key（仅存本地）';toast('请先填写 API Key');return}
  st.textContent='连接中…';await sleep(600);
  st.textContent='连接成功（原型模拟）：'+c.provider+' / '+c.model+' @ '+c.url;
  toast('LLM 接口连接成功（模拟）');log('LLM 测试连接 '+c.provider);
});
$('#browsebtn').addEventListener('click',()=>toast('原型示意：实际版本打开目录选择器'));
$('#levelbtn').addEventListener('click',async()=>{
  for(let i=0;i<6;i++){const v=Math.floor(15+Math.random()*75);$('#levelbar').style.width=v+'%';$('#levelnum').textContent=v+'%';$('#meter').setAttribute('aria-valuenow',v);await sleep(180)}
  toast('电平测试完成（模拟 SayAll 链路输入）');log('电平测试完成');
});
/* ================= 引擎卡 ================= */
function renderEngines(){
  const box=$('#engines');box.textContent='';
  Object.entries(ENGINES).forEach(([key,e])=>{
    const card=document.createElement('div');card.className='engine'+(S.settings.engine===key?' on':'');card.dataset.eng=key;
    card.setAttribute('role','radio');card.setAttribute('aria-checked',S.settings.engine===key);card.tabIndex=0;
    const badge=document.createElement('span');badge.className='badge';
    badge.innerHTML=S.settings.engine===key?icon('check')+'使用中':(S.downloaded[key]?icon('check')+'已下载':icon('download')+'未下载');
    const nm=document.createElement('div');nm.className='nm';nm.innerHTML=icon('cpu')+e.name;
    const ds=document.createElement('div');ds.className='ds';ds.textContent=e.ds;
    const meta=document.createElement('div');meta.className='meta';meta.textContent=e.meta+(e.gpu?' · 支持GPU':' · CPU优化');
    card.append(badge,nm,ds,meta);
    if(!S.downloaded[key]){
      const dl=document.createElement('button');dl.className='mini dl';dl.innerHTML=icon('download')+'下载模型';
      dl.addEventListener('click',ev=>{ev.stopPropagation();downloadEngine(key)});
      const prog=document.createElement('div');prog.className='prog';const bar=document.createElement('i');prog.append(bar);
      card.append(dl,prog);
    }
    const pick=()=>switchEngine(key);
    card.addEventListener('click',pick);
    card.addEventListener('keydown',ev=>{if(ev.key==='Enter'||ev.key===' '){ev.preventDefault();pick()}});
    box.append(card);
  });
}
async function downloadEngine(key){
  if(S.downloaded[key])return;
  /* ⑥ Toast promise：同一条原地 加载中→完成 */
  const t=tPush('load','下载模型中…',ENGINES[key].name);
  log('开始下载模型 '+ENGINES[key].name);
  for(let p=0;p<=100;p+=10){await sleep(REDUCE?10:90)}
  S.downloaded[key]=true;save();
  tMorph(t,'ok','模型下载完成','已存入 '+S.settings.mdir);
  setTimeout(()=>tDrop(t),2200);
  renderEngines();mpRender();mpSync();log('模型下载完成 '+ENGINES[key].name);
}
function switchEngine(key){
  if(!S.downloaded[key]){toast('请先下载该模型再切换');return false}
  if(S.settings.engine===key)return true;
  S.settings.engine=key;save();renderEngines();refreshChips();
  toast('引擎切换：'+ENGINES[key].name);log('引擎切换 '+ENGINES[key].name+'（'+runtimeDevice()+'）');
  return true;
}
/* ================= 热键录制 ================= */
const CONFLICTS=['Ctrl + C','Ctrl + V','Ctrl + X','Ctrl + Z','Ctrl + A','Alt + Tab','Win + D','Ctrl + Shift + Esc'];
const KEYNAME={Space:'空格',Enter:'回车',Escape:'Esc',Tab:'Tab',Backspace:'退格',Delete:'Del',ArrowUp:'↑',ArrowDown:'↓',ArrowLeft:'←',ArrowRight:'→'};
function codeName(code){if(KEYNAME[code])return KEYNAME[code];if(code.startsWith('Key'))return code.slice(3);if(code.startsWith('Digit'))return code.slice(5);if(code==='AltRight')return '右Alt';if(code==='AltLeft')return '左Alt';if(code==='ControlRight')return '右Ctrl';if(code==='ControlLeft')return '左Ctrl';if(code==='ShiftRight')return '右Shift';if(code==='ShiftLeft')return '左Shift';if(code==='MetaRight')return '右Win';if(code==='MetaLeft')return '左Win';return code}
let hkRec=null;
const REC_BTN_HTML=icon('mic')+'录制新热键';
function beginHotkeyRec(){
  if(hkRec)return;
  hkRec={main:null};
  const b=$('#recbtn');b.classList.add('recording');b.innerHTML=icon('mic')+'按下任意键…';$('#rechint').textContent='正在录制，Esc 取消';
}
function endHotkeyRec(){hkRec=null;const b=$('#recbtn');b.classList.remove('recording');b.innerHTML=REC_BTN_HTML;$('#rechint').textContent='点击后按下任意键或组合键，Esc 取消'}
function hkMods(e){
  const m=[];
  if(e.ctrlKey)m.push(e.code==='ControlRight'?'右Ctrl':'Ctrl');
  if(e.shiftKey)m.push(e.code==='ShiftRight'?'右Shift':'Shift');
  if(e.altKey)m.push(e.code==='AltRight'?'右Alt':'左Alt');
  if(e.metaKey)m.push('Win');
  return m;
}
function commitHotkey(hk){
  const mods=hk.mods||[];
  const label=hk.main?(mods.length?mods.join(' + ')+' + ':'')+codeName(hk.main):(mods[0]?codeName(mods[0]):'');
  if(!label){toast('未识别到按键');return}
  if(CONFLICTS.includes(label)){toast('冲突热键（系统/编辑常用）：'+label+'，请换一个');return}
  const modCodes={Ctrl:'ControlLeft',右Ctrl:'ControlRight',Shift:'ShiftLeft',右Shift:'ShiftRight',左Alt:'AltLeft',右Alt:'AltRight',Win:'MetaLeft'};
  S.settings.hotkey={mods:mods.map(m=>modCodes[m]||m),code:hk.main||modCodes[mods[0]]||mods[0],label,modifierOnly:!hk.main};
  save();refreshChips();endHotkeyRec();toast('热键已设为：'+label);log('热键注册 '+label);
}
$('#recbtn').addEventListener('click',beginHotkeyRec);
function hkMatch(e){
  const hk=S.settings.hotkey;
  if(hk.modifierOnly)return e.code===hk.code;
  const got=hkMods(e);
  return e.code===hk.code&&hk.mods.length===got.length&&hk.mods.every(x=>got.includes(x));
}
/* ================= 录音 / 识别 / 纠错 / 上屏 ================= */
function applyCorrections(raw){
  let text=raw;const changes=[];
  S.hotwords.forEach(h=>{if(h.wrong&&text.includes(h.wrong)){text=text.split(h.wrong).join(h.word);changes.push({from:h.wrong,to:h.word,layer:'词库'})}});
  if(S.settings.fuzzy){FUZZY_PAIRS.forEach(([a,b])=>{if(text.includes(a)&&!changes.some(c=>c.from===a)){text=text.split(a).join(b);changes.push({from:a,to:b,layer:'拼音'})}})}
  return {text,changes};
}
function polish(text){let t=text.trim();if(!/[。！？.!?]$/.test(t))t+='。';return t}
let recStart=0;
function startRec(){
  if(runtime.busy||runtime.state==='rec')return false;
  setState('rec');recStart=Date.now();log('开始录音（'+$('#dev').value+'）');
  return true;
}
async function stopRec(){
  if(runtime.state!=='rec')return false;
  const dur=Math.max(0.4,(Date.now()-recStart)/1000);
  setState('busy');runtime.busy=true;
  const fault=$('#fault').value;
  const eng=ENGINES[S.settings.engine];
  let device=runtimeDevice();
  await sleep(350);
  if(fault==='device'){runtime.busy=false;setState('err','输入设备断开：请检查 SayAll 与 VB-Cable 链路');log('错误：输入设备断开');return false}
  if(fault==='gpu'&&device==='GPU'){
    setState('err','GPU 超时（TDR），已自动降级 CPU 重试');log('GPU 超时，自动降级 CPU');
    device='CPU';runtime.device='CPU';$('#chip-device').innerHTML=icon('cpu')+'CPU';
    await sleep(400);setState('busy');
  }
  const raw=SENTENCES[S.sentIdx%SENTENCES.length];S.sentIdx++;save();
  if(fault==='empty'){runtime.busy=false;setState('idle','未检测到语音，请靠近麦克风再试');log('识别空结果（静音）');return false}
  const base=device==='GPU'?320:(S.settings.engine==='sensevoice'?110:850);
  const ms=base+Math.floor(Math.random()*40);
  await sleep(200);
  let {text,changes}=applyCorrections(raw);
  let polished=false;
  if(S.settings.llm){const p=polish(text);if(p!==text){polished=true;text=p}}
  if(!S.settings.punc)text=text.replace(/[。，！？、]/g,'');
  renderRaw(raw,changes);
  /* ④ 纠错阶段 ⑮ 本地来源检索 */
  if(changes.length)aisSet({lb:'热词纠错',ico:'book',pulse:true,act:true,dt:changes.length+' 处'});
  showSources(changes);
  /* ⑤ 流式显影 */
  const fl=$('#fixline');
  const caret=document.createElement('span');caret.className='scaret';
  fl.textContent='';fl.append(caret);
  const holder=document.createElement('span');fl.insertBefore(holder,caret);
  await srShow(holder,text);
  caret.remove();
  if(polished){const tag=document.createElement('span');tag.className='polish';tag.textContent='LLM润色';fl.append(tag)}
  if(changes.length){const tag=document.createElement('span');tag.className='polish';tag.textContent='纠错'+changes.length+'处';fl.append(tag)}
  aisSet({lb:'打字上屏',ico:'type',pulse:true,act:true});
  const ok=await outputText(text);
  if(ok){
    S.history.unshift({ts:now(),dur:+dur.toFixed(1),engine:eng.name,device,ms,text,fix:changes.length});
    if(S.history.length>100)S.history.pop();
    save();renderHist();renderStats();
    log('识别完成 '+ms+'ms 纠错'+changes.length+'处 输出'+text.length+'字');
  }
  runtime.busy=false;setState('idle','完成 · 耗时'+ms+'ms'+(changes.length?' · 纠错'+changes.length+'处':''));
  return ok;
}
function renderRaw(raw,changes){
  const el=$('#rawline');el.textContent='';
  el.append(document.createTextNode('原始识别：'));
  let rest=raw;
  if(!changes.length){el.append(document.createTextNode(raw));return}
  changes.forEach(c=>{
    const i=rest.indexOf(c.from);
    if(i<0)return;
    el.append(document.createTextNode(rest.slice(0,i)));
    const mk=document.createElement('mark');mk.textContent=c.from;mk.title=c.layer+'纠错 → '+c.to;el.append(mk);
    rest=rest.slice(i+c.from.length);
  });
  el.append(document.createTextNode(rest));
}
const SPEEDMS={fast:8,normal:18,slow:40};
async function outputText(text){
  const target=$('#demoTarget');
  if(S.settings.out==='clip'){
    const ok=await copyText(text);
    target.value+=text;updateTargetCount();
    toast(ok?'已剪贴板粘贴 '+text.length+' 字':'粘贴完成（剪贴板写入受限，已直接注入）');
    return true;
  }
  try{
    for(const ch of text){target.value+=ch;updateTargetCount();target.scrollTop=target.scrollHeight;await sleep(SPEEDMS[S.settings.speed]||18)}
    return true;
  }catch(e){
    if(S.settings.fallback){target.value+=text;updateTargetCount();toast('直输失败，已回退剪贴板粘贴');return true}
    setState('err','文字输出失败');return false;
  }
}
function updateTargetCount(){$('#targetcount').textContent=$('#demoTarget').value.length+' 字'}
async function copyText(text){
  try{
    if(navigator.clipboard&&navigator.clipboard.writeText){
      const ok=await Promise.race([navigator.clipboard.writeText(text).then(()=>true),sleep(600).then(()=>false)]);
      if(ok)return true;
    }
  }catch(e){}
  try{const ta=document.createElement('textarea');ta.value=text;ta.style.position='fixed';ta.style.opacity='0';document.body.append(ta);ta.select();const ok=document.execCommand('copy');ta.remove();return ok}catch(e){return false}
}
/* 演示按钮 */
const hb=$('#holdbtn');
hb.addEventListener('pointerdown',e=>{e.preventDefault();startRec()});
hb.addEventListener('pointerup',()=>stopRec());
hb.addEventListener('pointerleave',()=>{if(runtime.state==='rec')stopRec()});
hb.addEventListener('keydown',e=>{if((e.key===' '||e.key==='Enter')&&!e.repeat){e.preventDefault();startRec()}});
hb.addEventListener('keyup',e=>{if(e.key===' '||e.key==='Enter')stopRec()});
$('#clearTarget').addEventListener('click',()=>{$('#demoTarget').value='';updateTargetCount()});
$('#demoTarget').addEventListener('input',updateTargetCount);
$('#fp').addEventListener('click',()=>{runtime.state==='rec'?stopRec():startRec()});
/* 全局热键 */
document.addEventListener('keydown',e=>{
  if(hkRec){
    e.preventDefault();e.stopPropagation();
    if(e.key==='Escape'){endHotkeyRec();toast('已取消录制');return}
    const isMod=['Control','Alt','Shift','Meta'].includes(e.key);
    if(isMod){hkRec.mods=hkMods(e);return}
    hkRec.main=e.code;hkRec.mods=hkMods(e);commitHotkey(hkRec);return;
  }
  if(e.key==='Escape'){closeLog();$('#traymenu').classList.remove('open');return}
  const t=e.target;
  const inField=(t.tagName==='INPUT'||t.tagName==='TEXTAREA'||t.tagName==='SELECT'||t.isContentEditable)&&t.id!=='demoTarget';
  if(inField)return;
  if(!hkMatch(e))return;
  e.preventDefault();
  if(S.settings.mode==='hold'){if(!e.repeat)startRec()}
  else{runtime.state==='rec'?stopRec():startRec()}
},true);
document.addEventListener('keyup',e=>{
  if(hkRec){
    const isMod=['Control','Alt','Shift','Meta'].includes(e.key);
    if(isMod&&!hkRec.main&&hkRec.mods&&hkRec.mods.length){commitHotkey(hkRec)}
    return;
  }
  if(S.settings.mode==='hold'&&runtime.state==='rec'&&hkMatch(e))stopRec();
},true);
/* ================= 历史 ================= */
function renderStats(){
  const h=S.history;
  /* ⑦ Animated counter：数字滚轮 */
  const vals=[['stat-count',h.length,''],['stat-ms',h.length?Math.round(h.reduce((a,b)=>a+b.ms,0)/h.length):0,'ms'],
              ['stat-chars',h.reduce((a,b)=>a+b.text.length,0),''],['stat-fix',h.reduce((a,b)=>a+(b.fix||0),0),'']];
  vals.forEach(([id,v,suf])=>{
    const el=$('#'+id);if(!el)return;
    let ct=el.querySelector('.ct');
    if(!ct){el.textContent='';ct=document.createElement('span');ct.className='ct';el.append(ct)}
    if(typeof ctSet==='function')ctSet(ct,v,suf);
  });
}
function renderCandidates(){
  const box=$('#learnbar');box.textContent='';
  S.candidates.forEach((c,idx)=>{
    const d=document.createElement('div');d.className='learn-banner';
    const tag=document.createElement('span');tag.innerHTML=icon('sparkles')+' 学习候选';tag.style.cssText='font-size:11px;color:var(--warn);font-weight:600;display:inline-flex;align-items:center;gap:4px';
    const tx=document.createElement('span');tx.append(document.createTextNode('“'+c.wrong+'” → '));const b=document.createElement('b');b.textContent='“'+c.right+'”';tx.append(b,document.createTextNode('（拼音一致，已出现'+c.count+'次）'));
    const acts=document.createElement('span');acts.className='acts';
    const ok=document.createElement('button');ok.className='btn';ok.style.cssText='padding:6px 14px;min-height:30px;font-size:12px';ok.innerHTML=icon('check')+'采纳进词库';
    ok.addEventListener('click',()=>adoptCandidate(idx));
    const no=document.createElement('button');no.className='btn gray';no.style.cssText='padding:6px 14px;min-height:30px;font-size:12px';no.textContent='忽略';
    no.addEventListener('click',()=>{S.candidates.splice(idx,1);save();renderCandidates();toast('已忽略该候选')});
    acts.append(ok,no);d.append(tag,tx,acts);box.append(d);
  });
}
function adoptCandidate(idx){
  const c=S.candidates[idx];if(!c)return;
  addHotword({word:c.right,wrong:c.wrong,py:'',weight:'中',src:'自动学习'},true);
  S.candidates.splice(idx,1);save();renderCandidates();
  toast('已加入纠错词库：'+c.wrong+' → '+c.right);log('学习候选采纳 '+c.wrong+'→'+c.right);
}
function renderHist(){
  const q=($('#hsearch').value||'').trim();
  const box=$('#histlist');box.textContent='';
  const list=S.history.filter(h=>inRange(h)&&(!q||h.text.includes(q)));
  const rc=$('#hrangecount');if(rc)rc.textContent='共 '+list.length+' 条';
  if(!list.length){const e=document.createElement('div');e.style.cssText='color:var(--faint);font-size:13px;padding:24px;text-align:center';e.textContent=q?'没有匹配的历史记录':'暂无识别记录，去演示页说一句话试试';box.append(e);return}
  list.forEach(h=>{
    const idx=S.history.indexOf(h);
    const art=document.createElement('article');art.className='hist-item';
    const tm=document.createElement('div');tm.className='tm';tm.innerHTML=icon('clock')+'<span>'+h.ts+' · '+h.dur+'秒 · '+h.engine+' · '+h.device+' · 耗时'+h.ms+'ms'+(h.fix?' · 纠错'+h.fix+'处':'')+'</span>';
    const tx=document.createElement('p');tx.className='tx';tx.textContent=h.text;
    const ops=document.createElement('div');ops.className='ops';
    const edit=document.createElement('button');edit.className='mini editbtn';edit.innerHTML=icon('pencil')+'修正';
    edit.addEventListener('click',()=>beginEdit(art,tx,edit,idx));
    const cp=document.createElement('button');cp.className='mini copybtn';cp.innerHTML=icon('copy')+'复制';
    cp.addEventListener('click',async()=>{const ok=await copyText(h.text);toast(ok?'已复制到剪贴板':'复制失败，请手动选择文本')});
    const re=document.createElement('button');re.className='mini rebtn';re.innerHTML=icon('type')+'重新上屏';
    re.addEventListener('click',async()=>{goPage('p-demo');await outputText(h.text);toast('已重新输出到目标输入框')});
    ops.append(edit,cp,re);art.append(tm,tx,ops);box.append(art);
  });
}
function beginEdit(art,tx,editBtn,idx){
  if(art.querySelector('textarea'))return;
  const old=S.history[idx].text;
  const ta=document.createElement('textarea');ta.value=old;ta.setAttribute('aria-label','修正识别文本');
  const saveB=document.createElement('button');saveB.className='btn';saveB.style.cssText='padding:6px 14px;min-height:30px;font-size:12px';saveB.innerHTML=icon('check')+'保存修正';
  const cancelB=document.createElement('button');cancelB.className='mini';cancelB.textContent='取消';
  tx.replaceWith(ta);editBtn.replaceWith(saveB);ta.focus();
  const restore=()=>{const p=document.createElement('p');p.className='tx';p.textContent=S.history[idx].text;ta.replaceWith(p);saveB.replaceWith(editB);cancelB.remove()};
  cancelB.addEventListener('click',restore);
  saveB.addEventListener('click',()=>{
    const nv=ta.value.trim();
    if(!nv){toast('修正内容不能为空');return}
    S.history[idx].text=nv;
    if(S.settings.learn&&nv!==old){
      const c=diffCandidate(old,nv);
      if(c){const ex=S.candidates.find(x=>x.wrong===c.wrong&&x.right===c.right);if(ex)ex.count++;else S.candidates.push(c);log('学习候选提取 '+c.wrong+'→'+c.right)}
    }
    save();renderHist();renderCandidates();renderStats();
    toast('已保存'+(S.settings.learn?'，修正差异已进入学习候选':''));
  });
}
function diffCandidate(a,b){
  /* a=原始识别(可能误识别) b=用户修正(正确词)：候选方向为 误→正 */
  let p=0;while(p<a.length&&p<b.length&&a[p]===b[p])p++;
  let sa=a.length,sb=b.length;while(sa>p&&sb>p&&a[sa-1]===b[sb-1]){sa--;sb--}
  const rawW=a.slice(p,sa),rawR=b.slice(p,sb);
  if(!rawW||!rawR||rawW===rawR)return null; /* 纯追加/删除不产生替换候选 */
  /* 词级候选：在字符级差异右侧补一字共享词尾（同音误识通常只错一字） */
  const han=ch=>/[一-鿿]/.test(ch||'');
  let eA=sa,eB=sb;
  if(han(a[eA])&&han(b[eB])){eA++;eB++}
  const wrong=a.slice(p,eA),right=b.slice(p,eB);
  if(wrong&&right&&wrong!==right&&wrong.length<=12&&right.length<=12)return {wrong,right,count:1};
  return null;
}
$('#hsearch').addEventListener('input',renderHist);
function exportHistory(){
  const content=S.history.map(h=>JSON.stringify(h)).join('\n');
  downloadBlob('history.jsonl',content);return content;
}
$('#exportbtn').addEventListener('click',()=>{exportHistory();toast('已导出 history.jsonl（'+S.history.length+' 条）')});
let clearArm=false;
const CLEAR_HTML=icon('trash')+'清空';
$('#clearbtn').addEventListener('click',e=>{
  const b=e.currentTarget;
  if(!clearArm){clearArm=true;b.innerHTML=icon('alert')+'确认清空？';b.classList.add('danger');setTimeout(()=>{clearArm=false;b.innerHTML=CLEAR_HTML;b.classList.remove('danger')},3000);return}
  clearArm=false;b.innerHTML=CLEAR_HTML;b.classList.remove('danger');
  S.history=[];save();renderHist();renderStats();toast('历史已清空');log('历史清空');
});
function downloadBlob(name,content){
  try{const blob=new Blob([content],{type:'text/plain;charset=utf-8'});const url=URL.createObjectURL(blob);const a=document.createElement('a');a.href=url;a.download=name;document.body.append(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(url),1000)}catch(e){}
}
/* ================= 热词 ================= */
function renderHot(){
  const body=$('#hw-body');body.textContent='';
  $('#hw-count').textContent='共'+S.hotwords.length+'条 · '+S.hotwords.filter(h=>h.src==='自动学习').length+'条自动学习';
  S.hotwords.forEach((h,idx)=>{
    const tr=document.createElement('tr');
    const t1=document.createElement('td');t1.textContent=h.word;
    const t2=document.createElement('td');t2.textContent=(h.wrong||'—')+(h.py?' · '+h.py:'');
    const t4=document.createElement('td');const src=document.createElement('span');src.className='src '+(h.src==='自动学习'?'learned':h.src==='导入'?'import':'manual');src.innerHTML=(h.src==='自动学习'?icon('sparkles'):h.src==='导入'?icon('download'):icon('user'))+h.src;t4.append(src);
    /* ③ Delete button：原地确认删除（权重列已按方案A移除） */
    const t5=document.createElement('td');
    t5.append(makeDelete(()=>{S.hotwords.splice(idx,1);save();renderHot();renderProx();toast('已删除词条：'+h.word);log('热词删除 '+h.word)},'删除 '+h.word));
    tr.append(t1,t2,t4,t5);body.append(tr);
  });
}
function addHotword(h,silent){
  if(!h.word||!h.word.trim()){if(!silent)toast('请先填写正确词');return false}
  h.word=h.word.trim();
  if(S.hotwords.some(x=>x.word===h.word)){if(!silent)toast('词库已存在：'+h.word);return false}
  S.hotwords.push({word:h.word,wrong:(h.wrong||'').trim(),py:h.py||'',weight:h.weight||'中',src:h.src||'手动'});
  save();renderHot();if(!silent){toast('已添加，拼音校验通过（模拟）');log('热词添加 '+h.word)}
  return true;
}
$('#hw-add').addEventListener('click',()=>{
  const ok=addHotword({word:$('#hw-new').value,wrong:$('#hw-err').value});
  if(ok){$('#hw-new').value='';$('#hw-err').value=''}
});
$('#hw-import-btn').addEventListener('click',()=>$('#hw-import').click());
$('#hw-import').addEventListener('change',async e=>{
  const f=e.target.files[0];if(!f)return;
  const text=await f.text();let n=0;
  text.split(/\r?\n/).forEach(line=>{
    line=line.trim();if(!line||line.startsWith('#'))return;
    const parts=line.split(/[|→\t]/).map(s=>s.trim());
    if(addHotword({word:parts[0],wrong:parts[1]||'',src:'导入'},true))n++;
  });
  save();renderHot();toast('导入完成：新增 '+n+' 条');log('词库导入 +'+n);
  e.target.value='';
});
$('#hw-export').addEventListener('click',()=>{
  downloadBlob('hotwords.txt',S.hotwords.map(h=>h.word+'|'+(h.wrong||'')+'|'+h.weight+'|'+h.src).join('\n'));
  toast('已导出 hotwords.txt（'+S.hotwords.length+' 条）');
});
/* ================= 托盘 / 日志 / 重置 ================= */
$('#traybtn').addEventListener('click',e=>{e.stopPropagation();$('#traymenu').classList.toggle('open')});
document.addEventListener('click',e=>{if(!e.target.closest('#tray'))$('#traymenu').classList.remove('open')});
$$('#traymenu button').forEach(b=>b.addEventListener('click',()=>{
  const act=b.dataset.act;$('#traymenu').classList.remove('open');
  if(act==='open'){$('#window').classList.remove('hidden');$('#pagehead').style.display='';$('#legend').style.display='';toast('主窗口已恢复')}
  if(act==='rec'){runtime.state==='rec'?stopRec():startRec()}
  if(act==='hist'){$('#window').classList.remove('hidden');goPage('p-hist')}
  if(act==='reload'){load();renderAll();toast('配置已重载');log('配置重载')}
  if(act==='exit'){$('#window').classList.add('hidden');$('#pagehead').style.display='none';$('#legend').style.display='none';toast('已最小化到托盘，点击右下角图标恢复')}
}));
function openLog(){renderLogBlock();$('#logmodal').classList.add('open');$('#logclose').focus()}
function closeLog(){$('#logmodal').classList.remove('open')}
$('#logbtn').addEventListener('click',openLog);
$('#logclose').addEventListener('click',closeLog);
$('#logmodal').addEventListener('click',e=>{if(e.target.id==='logmodal')closeLog()});
$('#logexport').addEventListener('click',()=>{downloadBlob('minivoco.log',S.logs.join('\n'));toast('日志已导出')});
$('#updbtn').addEventListener('click',()=>toast('当前已是最新版本 v0.1.0（模拟）'));
let resetArm=false;
const RESET_HTML=icon('clock')+'重置全部数据';
$('#resetbtn').addEventListener('click',e=>{
  const b=e.currentTarget;
  if(!resetArm){resetArm=true;b.innerHTML=icon('alert')+'确认重置？';b.classList.add('danger');setTimeout(()=>{resetArm=false;b.innerHTML=RESET_HTML;b.classList.remove('danger')},3000);return}
  resetArm=false;b.innerHTML=RESET_HTML;b.classList.remove('danger');
  resetAll();toast('已恢复初始数据');
});
function resetAll(){try{localStorage.removeItem(LS_KEY)}catch(e){}S=seed();save();renderAll();log('数据重置')}
/* ==================== 16 个选定动效的实现 ==================== */
const REDUCE=matchMedia('(prefers-reduced-motion: reduce)').matches;

/* ① Voice note：实时音量→柱高，从右往左流逝；仅录音跑rAF */
const VN={live:[],raf:0,last:0,acc:0,el:0,syl:0,phrase:1,sil:0,lv:0,on:false};
const VN_STEP=1/30,VN_MAX=90;
function vnSim(dt){
  if(VN.sil>0){VN.sil-=dt;VN.lv+=(0.04-VN.lv)*Math.min(1,dt*12);return VN.lv}
  VN.syl+=dt*(5.4+Math.sin(VN.el*0.7)*1.3);VN.phrase-=dt;
  if(VN.phrase<=0){VN.sil=0.16+Math.random()*0.34;VN.phrase=0.7+Math.random()*1.5;return VN.lv}
  const env=Math.pow(Math.abs(Math.sin(VN.syl*Math.PI)),0.65);
  const stress=0.62+0.38*Math.abs(Math.sin(VN.el*1.9));
  const target=Math.min(1,0.1+env*stress*(0.86+Math.random()*0.28)*0.95);
  VN.lv+=(target-VN.lv)*Math.min(1,dt*22);return VN.lv;
}
function vnDraw(){
  const cv=$('#fpcv'),wrap=cv.parentElement;
  const w=wrap.clientWidth||104,h=wrap.clientHeight||18;
  const dpr=Math.min(2,devicePixelRatio||1);
  if(cv.width!==Math.round(w*dpr)||cv.height!==Math.round(h*dpr)){cv.width=Math.round(w*dpr);cv.height=Math.round(h*dpr)}
  const g=cv.getContext('2d');g.setTransform(dpr,0,0,dpr,0,0);g.clearRect(0,0,w,h);
  const bw=1.5,gap=.5,unit=bw+gap;
  const n=Math.min(VN.live.length,Math.floor(w/unit));
  const start=w-n*unit;
  const rec=VN.on;
  for(let k=0;k<n;k++){
    const v=VN.live[VN.live.length-n+k];
    const bh=Math.max(1.5,v*(h-2));
    const age=(n-1-k)/Math.max(1,n-1);
    g.fillStyle=rec?(age<.12?'#dc2626':'rgba(220,38,38,'+Math.max(.16,.82-age*.5)+')')
                   :('rgba(134,133,147,'+Math.max(.2,.55-age*.3)+')');
    const x=start+k*unit,y=(h-bh)/2;
    if(g.roundRect){g.beginPath();g.roundRect(x,y,bw,bh,1);g.fill()}else g.fillRect(x,y,bw,bh);
  }
}
function vnLoop(ts){
  if(!VN.on){VN.raf=0;return}
  if(!VN.last)VN.last=ts;
  const dt=Math.min(.1,(ts-VN.last)/1000);VN.last=ts;VN.el+=dt;VN.acc+=dt;
  const lv=vnSim(dt);
  while(VN.acc>=VN_STEP){VN.acc-=VN_STEP;VN.live.push(lv);if(VN.live.length>VN_MAX)VN.live.shift()}
  vnDraw();
  const s=Math.floor(VN.el);$('#fpst').textContent=Math.floor(s/60)+':'+String(s%60).padStart(2,'0');
  VN.raf=requestAnimationFrame(vnLoop);
}
function vnStart(){
  VN.on=true;VN.live=[];VN.last=0;VN.acc=0;VN.el=0;VN.syl=0;VN.phrase=.9;VN.sil=0;VN.lv=0;
  const cap=Math.max(8,Math.floor(($('#fpcv').parentElement.clientWidth||104)/2));
  for(let i=0;i<cap;i++)VN.live.push(.035);
  vnDraw();$('#fpst').textContent='0:00';
  cancelAnimationFrame(VN.raf);VN.raf=REDUCE?0:requestAnimationFrame(vnLoop);
}
function vnStop(){VN.on=false;cancelAnimationFrame(VN.raf);VN.raf=0;vnDraw()}
$('#fpbtn').addEventListener('click',()=>{runtime.state==='rec'?stopRec():startRec()});

/* ⑪ Matrix orb：三态点阵，聆听态由实时音量驱动 */
const MO={st:'idle',raf:0,t:0};
function moDraw(){
  const cv=$('#morb');if(!cv)return;const g=cv.getContext('2d');
  const S2=176,R=76,N=17;
  g.clearRect(0,0,S2,S2);
  const lv=MO.st==='listening'?Math.max(.12,VN.lv):MO.st==='thinking'?(.5+Math.sin(MO.t*1.6)*.18):.16;
  for(let i=0;i<N;i++)for(let j=0;j<N;j++){
    const x=(i-(N-1)/2)/((N-1)/2),y=(j-(N-1)/2)/((N-1)/2),d=Math.hypot(x,y);
    if(d>1)continue;
    const wave=MO.st==='thinking'?Math.sin(d*7-MO.t*3)*.5+.5:Math.sin(d*5-MO.t*5)*.5+.5;
    const amp=(1-d)*lv*(.55+wave*.65);
    const px=S2/2+x*R*(1+amp*.16),py=S2/2+y*R*(1+amp*.16);
    const rr=1.4+amp*3.4;
    const dark=document.documentElement.classList.contains('dark');
    g.fillStyle=MO.st==='listening'?('rgba(220,38,38,'+(.28+amp*.7)+')'):(dark?'rgba(250,250,250,'+(.2+amp*.72)+')':'rgba(24,24,27,'+(.2+amp*.72)+')');
    g.beginPath();g.arc(px,py,rr,0,7);g.fill();
  }
}
function moLoop(){MO.t+=.016;moDraw();MO.raf=requestAnimationFrame(moLoop)}
function moSet(st){
  MO.st=st;cancelAnimationFrame(MO.raf);MO.raf=0;
  const cap=$('#morbcap');
  if(cap)cap.textContent={idle:'待机 · 点阵收拢',listening:'聆听 · 点阵随音量绽放',thinking:'识别中 · 点阵环形波动'}[st]||'';
  if(st==='idle'||REDUCE)moDraw();else MO.raf=requestAnimationFrame(moLoop);
}

/* ④ Inline AI Status */
function aisSet(o){
  const el=$('#ais');if(!el)return;
  el.className='ais'+(o.act?' act':'')+(o.done?' done':'')+(o.err?' err':'');
  $('#aisico').innerHTML=icon(o.ico||'cpu',o.spin?'spin':o.pulse?'apulse':'');
  $('#aislb').textContent=o.lb;
  $('#aisdt').textContent=o.dt||'';
}

/* ⑤ Streaming Response：逐词 blur+y 显影、标点停顿、竖光标 */
let srRun=false;
async function srShow(el,text){
  if(!el)return;srRun=true;
  el.textContent='';
  const words=text.match(/[一-鿿]{1,3}|[，。、！？]|[A-Za-z0-9]+|\s/g)||[text];
  for(const w of words){
    const s=document.createElement('span');s.className='sw';s.textContent=w;el.append(s);
    requestAnimationFrame(()=>requestAnimationFrame(()=>s.classList.add('set')));
    const pause=/[。！？]/.test(w)?240:/[，、]/.test(w)?90:Math.min(60,16+Math.random()*44);
    await sleep(REDUCE?4:pause);
  }
  srRun=false;
}

/* ⑦ Animated counter */
function ctSet(el,val,suffix){
  if(!el)return;const str=String(val);
  if(el.dataset.v===str)return;
  const old=[...el.querySelectorAll('.cdg')];
  el.dataset.v=str;el.textContent='';
  [...str].forEach((ch,idx)=>{
    if(!/[0-9]/.test(ch)){const m=document.createElement('span');m.className='csuf';m.textContent=ch;el.append(m);return}
    const dg=document.createElement('span');dg.className='cdg';
    const roll=document.createElement('span');roll.className='croll';
    for(let i=0;i<=9;i++){const s=document.createElement('span');s.textContent=String(i);roll.append(s)}
    dg.append(roll);el.append(dg);
    const target=-Number(ch)*1.5;
    const prev=old[idx];
    if(prev&&!REDUCE){const pr=prev.querySelector('.croll').style.transform;roll.style.transition='none';roll.style.transform=pr||'translateY(0)';
      requestAnimationFrame(()=>{roll.style.transition='';roll.style.transform='translateY('+target+'em)'})}
    else roll.style.transform='translateY('+target+'em)';
  });
  if(suffix){const s=document.createElement('span');s.className='csuf';s.textContent=suffix;el.append(s)}
}

/* ② Model Picker */
const MP_META={sensevoice:{speed:5,intel:3,size:'240MB'},qwen:{speed:3,intel:4,size:'1.2GB'},firered:{speed:2,intel:5,size:'1.1GB'}};
let mpOpen=false;
function mpDots(n){let s='<span class="mdots">';for(let i=1;i<=5;i++)s+='<b class="'+(i<=n?'f':'')+'"></b>';return s+'</span>'}
function mpRender(){
  const q=($('#mpq').value||'').trim().toLowerCase();
  const box=$('#mprows');box.textContent='';
  const list=Object.entries(ENGINES).filter(([k,e])=>!q||e.name.toLowerCase().includes(q));
  if(!list.length){const d=document.createElement('div');d.style.cssText='padding:14px;font-size:12px;color:var(--faint);text-align:center';d.textContent='没有匹配的模型';box.append(d);return}
  list.forEach(([key,e])=>{
    const m=MP_META[key];
    const b=document.createElement('button');b.className='mrow'+(S.settings.engine===key?' sel':'');
    b.setAttribute('role','option');b.setAttribute('aria-selected',S.settings.engine===key);b.dataset.eng=key;
    b.innerHTML='<span class="mhl"></span><span class="mnm2">'+e.name+'</span>';
    if(!S.downloaded[key]){
      const dl=document.createElement('button');dl.className='mdl';dl.textContent='下载';
      dl.addEventListener('click',ev=>{ev.stopPropagation();mpDownload(key,b)});
      b.append(dl);
    }
    const rt=document.createElement('span');rt.className='mrt';
    rt.innerHTML='<span>快'+mpDots(m.speed)+'</span><span>准'+mpDots(m.intel)+'</span>';
    b.append(rt);
    const show=()=>{$('#mpfoot').textContent=e.ds+' · '+m.size+(S.downloaded[key]?'':' · 未下载')};
    b.addEventListener('mouseenter',show);b.addEventListener('focus',show);
    b.addEventListener('click',()=>{if(switchEngine(key)){mpToggle(false);mpSync()}});
    box.append(b);
  });
}
async function mpDownload(key,row){
  if(S.downloaded[key])return;
  const dl=row.querySelector('.mdl');if(dl){dl.disabled=true;dl.textContent='下载中'}
  let prog=row.querySelector('.mprog');
  if(!prog){prog=document.createElement('div');prog.className='mprog';prog.style.display='block';prog.innerHTML='<i></i>';row.append(prog)}
  const bar=prog.querySelector('i');
  const t=tPush('load','下载模型中…',ENGINES[key].name+' · '+MP_META[key].size);
  log('开始下载模型 '+ENGINES[key].name);
  for(let p=0;p<=100;p+=10){bar.style.width=p+'%';await sleep(REDUCE?10:90)}
  S.downloaded[key]=true;save();
  tMorph(t,'ok','模型下载完成','已存入 '+S.settings.mdir);setTimeout(()=>tDrop(t),2200);
  log('模型下载完成 '+ENGINES[key].name);
  mpRender();mpSync();renderEngines();
}
function mpSync(){
  const e=ENGINES[S.settings.engine];
  $('#mpname').textContent=e.name;
  $('#mpstate').textContent=S.downloaded[S.settings.engine]?'已下载':'未下载';
  $('#mpfoot').textContent=e.ds+' · '+MP_META[S.settings.engine].size;
}
function mpToggle(v){
  mpOpen=v===undefined?!mpOpen:v;
  $('#mpick').classList.toggle('open',mpOpen);
  $('#mpill').setAttribute('aria-expanded',mpOpen);
  const host=$('#mpick').closest('.group');
  if(host){host.classList.add('mp-host');host.classList.toggle('lift',mpOpen)}
  if(mpOpen){mpRender();setTimeout(()=>$('#mpq').focus(),120)}
  else mpSync();
}
$('#mpill').addEventListener('click',()=>mpToggle());
$('#mpq').addEventListener('input',mpRender);
document.addEventListener('click',e=>{if(!e.target.closest('#mpick')&&mpOpen)mpToggle(false)});

/* ③ Delete button：原地确认 */
function makeDelete(onConfirm,label){
  const wrap=document.createElement('span');wrap.className='delb';
  wrap.innerHTML='<button class="dbin" aria-label="'+(label||'删除')+'"><svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><g class="dlid"><path d="M3 6h18"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></g><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M10 11v6M14 11v6"/></svg></button>'+
    '<span class="dpanel"><button class="dyes" aria-label="确认删除">'+icon('check')+'</button><button class="dno" aria-label="取消删除"><svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12"/></svg></button></span>';
  const bin=wrap.querySelector('.dbin');
  const reset=()=>{wrap.classList.remove('arm','done');bin.innerHTML='<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><g class="dlid"><path d="M3 6h18"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></g><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M10 11v6M14 11v6"/></svg>'};
  bin.addEventListener('click',()=>{if(wrap.classList.contains('done')){reset();return}wrap.classList.toggle('arm')});
  wrap.querySelector('.dyes').addEventListener('click',()=>{wrap.classList.remove('arm');wrap.classList.add('done');bin.innerHTML=icon('check');onConfirm()});
  wrap.querySelector('.dno').addEventListener('click',()=>wrap.classList.remove('arm'));
  wrap.addEventListener('keydown',e=>{if(e.key==='Escape')wrap.classList.remove('arm')});
  return wrap;
}

/* ⑧ Theme selector */
const THEMES=[{v:'light',l:'浅色',bg:'#ffffff',side:'#f4f4f5',main:'#fafafa',bar:'#f4f4f5',ink:'#18181b',mut:'#d4d4d8'},
  {v:'dark',l:'深色',bg:'#18181b',side:'#27272a',main:'#1f1f23',bar:'#27272a',ink:'#fafafa',mut:'#52525b'},
  {v:'auto',l:'跟随系统',bg:'#ffffff',side:'#f4f4f5',main:'#1f1f23',bar:'#27272a',ink:'#18181b',mut:'#a1a1aa'}];
function applyTheme(v){
  const dark=v==='dark'||(v==='auto'&&matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.classList.toggle('dark',dark);
  const r=document.documentElement.style;
  if(dark){r.setProperty('--bg','#0c0c0e');r.setProperty('--card','#18181b');r.setProperty('--side','#141417');
    r.setProperty('--fg','#fafafa');r.setProperty('--muted','#a1a1aa');r.setProperty('--faint','#71717a');
    r.setProperty('--border','#27272a');r.setProperty('--border-strong','#3f3f46');r.setProperty('--input','#3f3f46');
    r.setProperty('--accent','#27272a');r.setProperty('--accent-fg','#fafafa');
    r.setProperty('--primary','#fafafa');r.setProperty('--primary-fg','#18181b');r.setProperty('--ring','#fafafa');
    r.setProperty('--ok','#4ade80');r.setProperty('--ok-bg','#14301f');r.setProperty('--ok-border','#166534');
    r.setProperty('--warn','#fbbf24');r.setProperty('--warn-bg','#332a17');r.setProperty('--warn-border','#78350f');
    r.setProperty('--rec','#f87171');r.setProperty('--rec-bg','#3a1d1d');r.setProperty('--rec-border','#7f1d1d')}
  else{['--bg','--card','--side','--fg','--muted','--faint','--border','--border-strong','--input','--accent','--accent-fg','--primary','--primary-fg','--ring','--ok','--ok-bg','--ok-border','--warn','--warn-bg','--warn-border','--rec','--rec-bg','--rec-border'].forEach(k=>r.removeProperty(k))}
  moDraw();
}
function renderThemes(){
  const box=$('#thsel');if(!box)return;box.textContent='';
  THEMES.forEach(t=>{
    const b=document.createElement('button');b.className='thopt';b.setAttribute('role','radio');
    b.setAttribute('aria-checked',(S.settings.theme||'light')===t.v);b.tabIndex=(S.settings.theme||'light')===t.v?0:-1;
    b.setAttribute('aria-label','主题 '+t.l);
    b.innerHTML='<span class="thprev" style="background:'+t.bg+'"><span class="thbar" style="background:'+t.bar+'"><i style="background:'+t.mut+'"></i><i style="background:'+t.mut+'"></i></span><span class="thbody"><span class="thside" style="background:'+t.side+'"><i style="background:'+t.mut+'"></i><i style="background:'+t.mut+'"></i><i style="background:'+t.mut+'"></i></span><span class="thmain" style="background:'+t.main+'"><i style="background:'+t.ink+';width:60%"></i><i style="background:'+t.mut+';width:85%"></i><i style="background:'+t.mut+';width:70%"></i></span></span></span><span class="thlb">'+t.l+'</span>';
    b.addEventListener('click',()=>{S.settings.theme=t.v;save();renderThemes();applyTheme(t.v);toast('主题：'+t.l);log('主题='+t.v)});
    box.append(b);
  });
  box.onkeydown=e=>{const a=[...box.children];const i=a.indexOf(document.activeElement);if(i<0)return;let n=null;
    if(e.key==='ArrowRight'||e.key==='ArrowDown')n=(i+1)%a.length;
    if(e.key==='ArrowLeft'||e.key==='ArrowUp')n=(i-1+a.length)%a.length;
    if(e.key==='Home')n=0;if(e.key==='End')n=a.length-1;
    if(n!==null){e.preventDefault();a[n].focus();a[n].click()}};
}

/* ⑨ Code block：日志弹窗着色 + 复制弹勾 */
function renderLogBlock(){
  const body=$('#logmodal .modal-body');if(!body)return;
  const accent='#1A73F2';
  const n=parseInt(accent.slice(1),16),r=n>>16,g=(n>>8)&255,b=n&255;
  const mix=(t,k)=>Math.round(t+(255-t)*k);
  const bg='rgb('+Math.round(r*.16)+','+Math.round(g*.16)+','+Math.round(b*.18)+')';
  const t1='rgb('+mix(r,.72)+','+mix(g,.72)+','+mix(b,.72)+')';
  const t2='rgb('+mix(r,.4)+','+mix(g,.4)+','+mix(b,.4)+')';
  const hd='rgb('+mix(r,.86)+','+mix(g,.86)+','+mix(b,.86)+')';
  body.textContent='';
  const wrap=document.createElement('div');wrap.className='cblk';wrap.style.background=bg;wrap.style.color=t1;
  const head=document.createElement('div');head.className='cbhd';
  head.innerHTML='<span class="cbfn">data\\logs\\minivoco.log</span><span class="cblang">log</span>';
  const cp=document.createElement('button');cp.className='cbcp';cp.setAttribute('aria-label','复制日志');cp.innerHTML=icon('copy');
  cp.onclick=async()=>{await copyText(S.logs.join('\n'));cp.innerHTML=icon('check');toast('日志已复制到剪贴板');setTimeout(()=>cp.innerHTML=icon('copy'),1400)};
  head.append(cp);
  const pre=document.createElement('pre');pre.id='logpre';
  pre.innerHTML=S.logs.slice(-60).map((l,i)=>{
    const m=l.match(/^(\[[^\]]+\])\s*([\s\S]*)$/);
    const stamp=m?m[1]:'',rest=m?m[2]:l;
    return '<span class="cbln">'+(i+1)+'</span><span style="color:'+t2+'">'+stamp+'</span> <span style="color:'+t1+'">'+rest.replace(/(引擎|热键|识别完成|纠错\d+处|上屏|降级|下载完成)/g,'<b style="color:'+hd+';font-weight:600">$1</b>')+'</span>';
  }).join('\n');
  wrap.append(head,pre);body.append(wrap);
}

/* ⑩ Step player */
const SP={idx:0,p:0,playing:false,timer:null,labels:['下载模型','设置热键','选择输入设备','试说一句']};
function spDraw(){
  const t=$('#sptrack');if(!t)return;t.textContent='';
  SP.labels.forEach((l,i)=>{
    const b=document.createElement('button');b.className='spdot'+(i<SP.idx?' done':'')+(i===SP.idx?' act':'');
    b.setAttribute('aria-label',l);
    if(i===SP.idx){const f=document.createElement('span');f.className='spfill';f.style.width=(SP.p*100)+'%';b.append(f)}
    b.addEventListener('click',()=>{SP.idx=i;SP.p=0;spDraw()});
    t.append(b);
  });
  $('#splb').textContent=SP.labels[SP.idx]+' · '+(SP.idx+1)+'/'+SP.labels.length;
  const done=SP.idx>=SP.labels.length-1&&SP.p>=1;
  $('#spctl').innerHTML=done?'<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>'
    :SP.playing?'<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><rect x="6" y="4" width="4" height="16" fill="currentColor" stroke="none"/><rect x="14" y="4" width="4" height="16" fill="currentColor" stroke="none"/></svg>'
    :'<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><polygon points="6 3 20 12 6 21 6 3" fill="currentColor" stroke="none"/></svg>';
}
function spTick(){
  clearInterval(SP.timer);if(!SP.playing)return;
  SP.timer=setInterval(()=>{
    SP.p+=.02;
    if(SP.p>=1){if(SP.idx<SP.labels.length-1){SP.idx++;SP.p=0}else{SP.p=1;SP.playing=false;clearInterval(SP.timer)}}
    spDraw();
  },REDUCE?10:40);
}

/* ⑭ Gooey nav：历史时间范围 */
let hRange='all';
function renderRange(){
  const box=$('#hrange');if(!box)return;box.textContent='';
  [['today','今天'],['week','本周'],['month','本月'],['all','全部']].forEach(([k,l])=>{
    const b=document.createElement('button');b.textContent=l;b.className=hRange===k?'on':'';
    b.setAttribute('role','tab');b.setAttribute('aria-selected',hRange===k);
    b.addEventListener('click',()=>{hRange=k;renderRange();renderHist();renderProx()});
    box.append(b);
  });
}
function inRange(h){
  if(hRange==='all')return true;
  if(hRange==='today')return /^\d{2}:\d{2}/.test(h.ts)||h.ts.includes('今天');
  return true; /* 原型示例数据均为近几日 */
}

/* ⑬ Proximity sidebar */
function renderProx(){
  const rail=$('#proxrail');if(!rail)return;rail.textContent='';
  const items=S.history.filter(inRange);
  const q=($('#hsearch').value||'').trim();
  const list=items.filter(h=>!q||h.text.includes(q));
  if(!list.length){rail.style.display='none';return}
  rail.style.display='';
  list.slice(0,22).forEach((h,i)=>{
    const b=document.createElement('button');
    b.className='pdash '+(i%4===0?'t':i%2===0?'s':'b');
    b.setAttribute('aria-label','跳到第'+(i+1)+'条：'+h.text.slice(0,12));
    b.addEventListener('click',()=>{const el=$('#histlist').children[i];if(el)el.scrollIntoView({block:'center',behavior:REDUCE?'auto':'smooth'})});
    rail.append(b);
  });
  rail.onpointermove=e=>{
    [...rail.children].forEach(b=>{
      const br=b.getBoundingClientRect();
      const d=Math.abs((br.top+br.height/2)-e.clientY);
      const k=Math.max(0,1-d/48);
      const base=b.classList.contains('b')?.32:b.classList.contains('s')?.6:1;
      b.style.transform='scaleX('+(1+k*1.1)+')';
      b.style.opacity=String(Math.min(1,base+k*.5));
    });
  };
  rail.onpointerleave=()=>[...rail.children].forEach(b=>{b.style.transform='';b.style.opacity=''});
}

/* ⑮ Web search → 本地纠错来源 */
async function showSources(changes){
  const box=$('#wsrc');if(!box)return;
  if(!changes.length){box.style.display='none';return}
  box.style.display='';box.classList.remove('done');
  $('#wlbl').textContent='检索本地纠错来源…';
  $('#wfav').textContent='';$('#wcards').style.display='none';$('#wcards').textContent='';
  const SRC=[{t:'热词库',u:'hotwords.txt · 命中'+changes.length+'条',c:'#18181b',i:'词'},
             {t:'学习记录',u:'corrections.json · 已采纳',c:'#2563eb',i:'学'},
             {t:'识别历史',u:'history.jsonl · 相似命中',c:'#16a34a',i:'史'}];
  SRC.forEach((s,i)=>{const b=document.createElement('b');b.textContent=s.i;b.style.background=s.c;b.style.setProperty('--fx',(i*7)+'px');$('#wfav').append(b)});
  for(const s of SRC){
    await sleep(REDUCE?10:300);
    const d=document.createElement('div');d.className='wcd';
    d.innerHTML='<div class="wt">'+s.t+'</div><div class="wu">'+s.u+'</div>';
    $('#wcards').style.display='';$('#wcards').append(d);
    requestAnimationFrame(()=>d.classList.add('in'));
  }
  box.classList.add('done');
  $('#wlbl').textContent='已检索 3 处本地来源';
}
$('#wpill').addEventListener('click',()=>{
  const c=$('#wcards');const open=c.style.display==='none';
  c.style.display=open?'':'none';$('#wpill').setAttribute('aria-expanded',open);
});

/* ⑯ 热力图 */
let heatData=null;
function renderHeat(){
  const g=$('#heatgrid');if(!g)return;
  if(!heatData){heatData=Array.from({length:84},()=>Math.random()<.22?0:Math.floor(Math.random()*900))}
  g.textContent='';let total=0;
  heatData.forEach((v,i)=>{
    total+=v;
    const b=document.createElement('b');
    const lv=v===0?0:v<200?1:v<450?2:v<700?3:4;
    b.style.background=['var(--accent)','#bbf7d0','#4ade80','#16a34a','#14532d'][lv];
    const d=new Date(Date.now()-(83-i)*864e5);
    b.dataset.t=v+' 字 · '+(d.getMonth()+1)+'/'+d.getDate();
    g.append(b);
  });
  $('#heattotal').textContent='近 12 周共输入 '+total.toLocaleString()+' 字';
  const RP=[{n:'代码注释',v:412},{n:'聊天消息',v:286},{n:'文档正文',v:174}];
  $('#heatpanel').innerHTML='<div style="font-size:11.5px;font-weight:600;margin-bottom:6px">输入最多的场景</div>'+
    RP.map(r=>'<div class="hrp"><span style="min-width:56px">'+r.n+'</span><span class="hbar"><i style="width:'+(r.v/412*100)+'%"></i></span><span style="font-variant-numeric:tabular-nums;color:var(--muted)">'+r.v+'</span></div>').join('');
}

/* ================= 总渲染 ================= */
function renderAll(){
  bindSettings();renderEngines();mpSync();refreshChips();renderHist();renderStats();renderCandidates();renderHot();
  updateTargetCount();renderThemes();applyTheme(S.settings.theme||'light');renderRange();renderProx();renderHeat();spDraw();moSet('idle');
  aisSet({lb:'待机',ico:'cpu'});setState('idle');vnDraw();
}
load();renderAll();
$('#spctl').addEventListener('click',()=>{
  if(SP.idx>=SP.labels.length-1&&SP.p>=1){SP.idx=0;SP.p=0;SP.playing=true}
  else SP.playing=!SP.playing;
  spDraw();spTick();
});
$('#heatchev').addEventListener('click',()=>$('#heat').classList.toggle('open'));
$('#main').addEventListener('scroll',()=>{
  const rail=$('#proxrail');if(!rail||!rail.children.length)return;
  const el=$('#main');const max=el.scrollHeight-el.clientHeight;
  const i=Math.min(rail.children.length-1,Math.round((max>0?el.scrollTop/max:0)*(rail.children.length-1)));
  const b=rail.children[i];if(b){b.classList.remove('pulse');void b.offsetWidth;b.classList.add('pulse')}
});
addEventListener('resize',()=>{vnDraw();moDraw()});
/* 测试钩子 */
window.__mv={get S(){return S},save,load,seed,resetAll,startRec,stopRec,downloadEngine,switchEngine,beginHotkeyRec,endHotkeyRec,commitHotkey,addHotword,adoptCandidate,renderAll,renderHist,renderHot,renderCandidates,exportHistory,copyText,toast,goPage,applyCorrections,diffCandidate,setState,runtimeDevice,get runtime(){return runtime},ENGINES,SENTENCES};
