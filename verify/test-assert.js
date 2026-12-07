(async function(){
  setTimeout(()=>{if(!document.getElementById('testresult')){const p=document.createElement('pre');p.id='testresult';p.textContent='TESTRESULT:'+JSON.stringify([{name:'TIMEOUT',pass:false}]);document.body.appendChild(p)}},60000);
  const R=[];const t=(n,c,d)=>R.push({name:n,pass:!!c,detail:c?'':(d||'')});
  const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)];
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  const mv=window.__mv;
  try{
    mv.resetAll();
    /* ===== 原有闭环回归 ===== */
    t('初始化无异常',$$('.page').length===5,'pages='+$$('.page').length);
    t('热词表已删权重列',$$('#p-hot thead th').length===4,'th='+$$('#p-hot thead th').length);
    t('热词行单元格数一致',$$('#hw-body tr')[0].children.length===4,'td='+$$('#hw-body tr')[0].children.length);
    /* ===== 本轮官方真值校准 ===== */
    mv.goPage('p-hist');await sleep(420);
    const dot=document.getElementById('navdot');
    t('⑫弹跳侧栏改为高亮圆点',!!dot&&dot.classList.contains('on'),dot?'exists':'missing');
    const y1=dot?dot.style.transform:'';
    mv.goPage('p-hot');await sleep(420);
    const dbg=(function(){var nav=document.querySelector('.sidenav');return ['tab-hist','tab-hot'].map(function(id){var e=document.getElementById(id);var y=0,n=e;while(n&&n!==nav){y+=n.offsetTop;n=n.offsetParent}return id+':off='+e.offsetTop+',acc='+y+',h='+e.offsetHeight}).join(' | ')})();
    t('⑫圆点随选中项滑动',dot&&dot.style.transform!==y1,y1+' -> '+(dot?dot.style.transform:'')+' || '+dbg);
    t('⑫圆点为滑动非缩放',dot&&!/scale/.test(dot.style.transform),dot?dot.style.transform:'');
    const spDot=document.querySelector('.steply .spdot');
    if(spDot){const tr=getComputedStyle(spDot).transitionDuration;
      t('⑩步骤宽度弹簧.42s',tr.includes('0.42'),tr)}
    const gnBtn=document.querySelector('.gooey button');
    if(gnBtn){const tf=getComputedStyle(gnBtn).transitionTimingFunction;
      t('⑭黏性导航官方阻尼曲线',tf.includes('0.2, 0.9, 0.3, 1'),tf)}
    const hg=document.querySelector('.heat .hgrid');
    if(hg)t('⑯热力格距官方3px',getComputedStyle(hg).gap.startsWith('3px'),getComputedStyle(hg).gap);
    const dl=document.querySelector('.delb .dpanel');
    if(dl)t('③删除面板带轻微回弹',getComputedStyle(dl).transitionTimingFunction.includes('1.3'),getComputedStyle(dl).transitionTimingFunction);
    mv.goPage('p-set');await sleep(300);
    /* 热键 */
    mv.beginHotkeyRec();document.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyV',key:'v',ctrlKey:true,shiftKey:true,bubbles:true,cancelable:true}));
    t('热键组合仍可用',mv.S.settings.hotkey.label==='Ctrl + Shift + V',mv.S.settings.hotkey.label);
    mv.beginHotkeyRec();document.dispatchEvent(new KeyboardEvent('keydown',{code:'AltRight',key:'Alt',altKey:true,bubbles:true,cancelable:true}));
    document.dispatchEvent(new KeyboardEvent('keyup',{code:'AltRight',key:'Alt',bubbles:true,cancelable:true}));
    t('热键恢复右Alt',mv.S.settings.hotkey.label==='右Alt',mv.S.settings.hotkey.label);
    /* 设置持久化 */
    const oc=$('input[name=out][value=clip]');oc.checked=true;oc.dispatchEvent(new Event('change'));
    mv.load();t('设置持久化',mv.S.settings.out==='clip');
    const ot=$('input[name=out][value=type]');ot.checked=true;ot.dispatchEvent(new Event('change'));
    mv.S.settings.speed='fast';

    /* ===== ② Model Picker ===== */
    $('#mpill').click();await sleep(420);
    t('②选择器展开',$('#mpick').classList.contains('open'));
    t('②三模型行',$$('#mprows .mrow').length===3,'n='+$$('#mprows .mrow').length);
    const row=$$('#mprows .mrow')[0],rr=row.getBoundingClientRect();
    const nm=row.querySelector('.mnm2').getBoundingClientRect(),rtb=row.querySelector('.mrt').getBoundingClientRect();
    const cs=getComputedStyle(row),pl=parseFloat(cs.paddingLeft),pr=parseFloat(cs.paddingRight);
    t('②评分靠右等距',Math.abs((rr.right-rtb.right-pr)-(nm.left-rr.left-pl))<1.6,'L='+(nm.left-rr.left-pl).toFixed(1)+' R='+(rr.right-rtb.right-pr).toFixed(1));
    const host=$('#mpick').closest('.group');
    t('②图层解除裁切',getComputedStyle(host).overflow==='visible');
    t('②卡片层级抬升',Number(getComputedStyle(host).zIndex)>=50,getComputedStyle(host).zIndex);
    $('#mpq').value='qwen';$('#mpq').dispatchEvent(new Event('input'));
    t('②搜索过滤',$$('#mprows .mrow').length===1);
    $('#mpq').value='';$('#mpq').dispatchEvent(new Event('input'));
    t('②未下载有下载按钮',$$('#mprows .mdl').length===2,'n='+$$('#mprows .mdl').length);
    /* ⑥ Toast promise 原地变形（借下载验证，追踪同一元素） */
    /* 清掉前几步残留提示，只考察下载这一条 */
    $$('#tstack .tst').forEach(x=>x.remove());
    if(window.__mv&&window.__tclear)window.__tclear();
    const nBefore=$$('#tstack .tst').length;
    $$('#mprows .mdl')[0].click();await sleep(200);
    const loadEl=$('#tstack .tst.load');
    t('⑥下载中loading提示',!!loadEl,'has='+!!loadEl);
    const nAtLoad=$$('#tstack .tst').length;
    await sleep(1500);
    t('⑥同一元素原地morph为成功',!!loadEl&&loadEl.classList.contains('ok')&&loadEl.isConnected,'cls='+(loadEl?loadEl.className:'null'));
    t('⑥morph未新建条数',$$('#tstack .tst').length===nAtLoad,nAtLoad+'->'+$$('#tstack .tst').length);
    t('模型下载完成',mv.S.downloaded.qwen===true);
    $$('#mprows .mrow')[1].click();await sleep(300);
    t('②选中落回胶囊',mv.S.settings.engine==='qwen'&&!$('#mpick').classList.contains('open'),$('#mpname').textContent);
    mv.switchEngine('sensevoice');

    /* ===== ① Voice note + ⑪ Matrix orb + ④ AI Status ===== */
    mv.S.sentIdx=1; /* 用含热词误识的句子，确保产生纠错与来源检索 */
    mv.startRec();await sleep(1300);
    t('①语音条进入录音',$('#fp').classList.contains('rec'));
    const fpR=$('#fp').getBoundingClientRect();
    t('①胶囊保持紧凑(≤180px)',fpR.width<=180,'w='+fpR.width);
    t('①只显时间不显状态文案',/^\d+:\d\d$/.test($('#fpst').textContent),$('#fpst').textContent);
    t('①实时采样',window.__vn.live.length>10,'n='+window.__vn.live.length);
    const cv=$('#fpcv'),g=cv.getContext('2d'),d=g.getImageData(0,0,cv.width,cv.height).data;
    let px=0,right=0;for(let y=0;y<cv.height;y++)for(let x=0;x<cv.width;x++){if(d[(y*cv.width+x)*4+3]>8){px++;if(x>right)right=x}}
    t('①波形有绘制',px>60,'px='+px);
    t('①波形贴右流逝',cv.width-right<10,'gap='+(cv.width-right));
    t('①计时递增',$('#fpst').textContent!=='0:00',$('#fpst').textContent);
    t('⑪点阵球聆听态',window.__mo.st==='listening',window.__mo.st);
    const mc=$('#morb'),mg=mc.getContext('2d'),md=mg.getImageData(0,0,176,176).data;
    let mp=0;for(let i=3;i<md.length;i+=4)if(md[i]>8)mp++;
    t('⑪点阵有绘制',mp>400,'px='+mp);
    t('④状态行聆听微光',$('#ais').classList.contains('act')&&$('#aislb').textContent.includes('聆听'),$('#aislb').textContent);
    await mv.stopRec();await sleep(2600);
    t('①停止后rAF归零',window.__vn.raf===0,'raf='+window.__vn.raf);
    t('④状态行完成态',$('#ais').classList.contains('done'),$('#aislb').textContent);
    t('⑪点阵回待机',window.__mo.st==='idle',window.__mo.st);
    /* ⑤ 流式显影 */
    t('⑤流式逐词显影',$$('#fixline .sw').length>0,'n='+$$('#fixline .sw').length);
    t('⑤词已对焦',$$('#fixline .sw.set').length>0);
    t('⑤光标已移除',$$('#fixline .scaret').length===0);
    /* ⑮ 本地来源 */
    t('⑮来源检索出现',$('#wsrc').style.display!=='none');
    t('⑮三张来源卡',$$('#wcards .wcd.in').length===3,'n='+$$('#wcards .wcd.in').length);
    /* ⑦ 计数滚轮 */
    t('⑦统计用滚轮',$$('#stat-count .ct .cdg').length>0,'n='+$$('#stat-count .ct .cdg').length);
    const before=$('#stat-count .ct').dataset.v;
    mv.startRec();await mv.stopRec();await sleep(2400);
    t('⑦滚轮数值变化',$('#stat-count .ct').dataset.v!==before,before+'->'+$('#stat-count .ct').dataset.v);

    /* ===== ③ Delete button ===== */
    mv.goPage('p-hot');await sleep(200);
    const db=$('#hw-body .delb');
    t('③原地删除控件存在',!!db);
    db.querySelector('.dbin').click();
    t('③桶盖旋开面板滑出',db.classList.contains('arm'));
    await sleep(340); /* 等宽度过渡结束再量 */
    t('③面板宽度展开',db.querySelector('.dpanel').getBoundingClientRect().width>40,'w='+db.querySelector('.dpanel').getBoundingClientRect().width);
    db.querySelector('.dno').click();
    t('③取消收回',!db.classList.contains('arm'));
    const hwN=mv.S.hotwords.length;
    db.querySelector('.dbin').click();db.querySelector('.dyes').click();await sleep(200);
    t('③确认删除生效',mv.S.hotwords.length===hwN-1,hwN+'->'+mv.S.hotwords.length);
    /* 清空历史用原地确认 */
    mv.goPage('p-hist');await sleep(200);
    t('③清空为原地确认',$('#clearbtn .delb')!==null);

    /* ===== ⑧ Theme selector ===== */
    mv.goPage('p-about');await sleep(200);
    t('⑧主题三选项',$$('#thsel .thopt').length===3);
    $$('#thsel .thopt')[1].click();await sleep(200);
    t('⑧切深色真生效',document.documentElement.classList.contains('dark'));
    t('⑧主题持久化',mv.S.settings.theme==='dark');
    $$('#thsel .thopt')[0].click();await sleep(200);
    t('⑧切回浅色',!document.documentElement.classList.contains('dark'));

    /* ===== ⑨ Code block ===== */
    $('#logbtn').click();await sleep(250);
    t('⑨日志用代码块',$('#logmodal .cblk')!==null);
    t('⑨有着色行号',$$('#logmodal .cbln').length>0,'n='+$$('#logmodal .cbln').length);
    $('#logmodal .cbcp').click();await sleep(150);
    t('⑨复制弹成勾',$('#logmodal .cbcp').innerHTML.includes('M20 6'));
    $('#logclose').click();await sleep(150);

    /* ===== ⑩ 首启向导（真实功能，非演示动画） ===== */
    t('⑩设置页无演示引导',!$('#p-set').textContent.includes('首次使用引导')&&!$('#p-set .steply'));
    t('⑩关于页无演示引导',!$('#p-about').textContent.includes('首次使用引导')&&!$('#p-about .steply'));
    mv.resetAll();await sleep(200);
    t('⑩重置后首启自动弹出',$('#obmodal').classList.contains('open'));
    t('⑩第1步模型已就绪可下一步',!$('#ob-next').disabled);
    $('#ob-next').click();await sleep(150);
    t('⑩第2步热键',$('#obbody').textContent.includes('设置触发热键'));
    $('#ob-hk').click();
    document.dispatchEvent(new KeyboardEvent('keydown',{code:'Space',key:' ',bubbles:true,cancelable:true}));
    await sleep(150);
    t('⑩向导内录热键生效',mv.S.settings.hotkey.label==='空格',mv.S.settings.hotkey.label);
    $('#ob-next').click();await sleep(150);
    t('⑩第3步设备',$('#ob-dev')!==null);
    $('#ob-dev').value='usb';$('#ob-dev').dispatchEvent(new Event('change'));
    t('⑩向导选设备真生效',mv.S.settings.dev==='usb');
    $('#ob-next').click();await sleep(150);
    t('⑩第4步未试说不能完成',$('#ob-next').disabled);
    const oh=$('#ob-hold');
    oh.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true,cancelable:true}));
    oh.dispatchEvent(new PointerEvent('pointerup',{bubbles:true}));
    await sleep(6000);
    t('⑩试说成功后可完成',!$('#ob-next').disabled,'state='+mv.runtime.state+' tried='+mv.OB.tried);
    $('#ob-next').click();await sleep(200);
    t('⑩完成后关闭并记忆',!$('#obmodal').classList.contains('open')&&mv.S.onboarded===true);
    mv.load();await sleep(100);
    t('⑩重载不再弹引导',!$('#obmodal').classList.contains('open'));
    $('#rerun-ob').click();await sleep(150);
    t('⑩关于页可重跑引导',$('#obmodal').classList.contains('open'));
    $('#ob-skip').click();await sleep(150);
    t('⑩跳过也记忆',mv.S.onboarded===true&&!$('#obmodal').classList.contains('open'));

    /* ===== ⑯ 热力图（历史页 + 11px + 真实聚合） ===== */
    mv.goPage('p-hist');await sleep(200);
    t('⑯热力图在历史页',!!$('#p-hist #heat'));
    t('⑯热力图不在关于页',!$('#p-about #heat'));
    t('⑯热力格84',$$('#heatgrid b').length===84,'n='+$$('#heatgrid b').length);
    const cell=$('#heatgrid b').getBoundingClientRect();
    t('⑯格子11px比例',Math.abs(cell.width-11)<1&&Math.abs(cell.height-11)<1,cell.width+'x'+cell.height);
    const beforeTotal=$('#heattotal').textContent;
    mv.S.history.unshift({ts:'23:59',date:new Date().toISOString().slice(0,10),dur:1,engine:'x',device:'CPU',ms:1,text:'测试加热力图字数一二三',fix:0});
    mv.renderHeat();
    t('⑯热力图随真实历史变化',$('#heattotal').textContent!==beforeTotal,beforeTotal+' -> '+$('#heattotal').textContent);
    $('#heatchev').click();
    t('⑯排行面板展开',$('#heat').classList.contains('open'));
    t('⑯排行为真实日期',$('#heatpanel').textContent.includes('输入最多的日期'));
    $('#heatchev').click();

    /* ===== ⑥ Toast 堆叠不闪 ===== */
    mv.TOASTS.slice().forEach(x=>{clearTimeout(x.timer);x.el.remove()});mv.TOASTS.length=0;mv.tLayout();
    mv.toast('甲','ok');mv.toast('乙','ok');mv.toast('丙','ok');await sleep(120);
    const ts=$('#tstack');
    ts.dispatchEvent(new PointerEvent('pointerenter',{bubbles:false}));
    await sleep(500);
    const hExpanded=parseFloat(ts.style.height);
    const tops=mv.TOASTS.map(x=>x.el.getBoundingClientRect().top);
    let gapless=true;
    for(let i=1;i<tops.length;i++){if(tops[i]-tops[i-1] < (mv.TOASTS[i-1].el.offsetHeight+4))gapless=false}
    t('⑥展开后条目无缝隙',gapless,JSON.stringify(tops));
    t('⑥展开堆叠有高度',hExpanded>80,'h='+hExpanded);
    await sleep(2600);
    t('⑥悬停期间不自动消失',mv.TOASTS.length===3,'n='+mv.TOASTS.length);
    ts.dispatchEvent(new PointerEvent('pointerleave',{bubbles:false}));
    await sleep(300);
    t('⑥移开后塌缩',parseFloat(ts.style.height)<hExpanded,ts.style.height);
    await sleep(2800);
    t('⑥移开后恢复自动消失',mv.TOASTS.length===0,'n='+mv.TOASTS.length);

    /* ===== ⑫ Bounce sidebar ===== */
    mv.goPage('p-set');await sleep(400);
    t('⑫导航高亮圆点存在',!!document.getElementById('navdot')&&document.getElementById('navdot').classList.contains('on'));

    /* ===== ⑭ Gooey nav ===== */
    mv.goPage('p-hist');await sleep(200);
    t('⑭黏性导航四项',$$('#hrange button').length===4);
    $$('#hrange button')[1].click();await sleep(200);
    t('⑭选中拔出',$$('#hrange button')[1].classList.contains('on')&&!$$('#hrange button')[0].classList.contains('on'));
    $$('#hrange button')[3].click();await sleep(200);

    /* ===== ⑬ Proximity sidebar ===== */
    t('⑬缩略导航有线条',$$('#proxrail .pdash').length>0,'n='+$$('#proxrail .pdash').length);
    const el=$('#main');el.scrollTop=el.scrollHeight;el.dispatchEvent(new Event('scroll'));await sleep(120);
    t('⑬滚动脉冲',$$('#proxrail .pdash.pulse').length>0);
    el.scrollTop=0;

    /* ===== 学习闭环回归 ===== */
    mv.S.history.unshift({ts:'20:00',dur:1.5,engine:'SenseVoice-Small',device:'CPU',ms:100,text:'这个魔型很强。',fix:0});
    mv.renderHist();mv.renderProx();await sleep(150);
    const nb=mv.S.candidates.length;
    $$('#histlist .editbtn')[0].click();
    const ta=$('#histlist textarea');ta.value=ta.value.replace('魔型','模型');
    $$('#histlist .ops .btn').find(b=>b.textContent.includes('保存修正')).click();
    t('修正生成候选',mv.S.candidates.length===nb+1,'nb='+nb+' now='+mv.S.candidates.length);
    const ci=mv.S.candidates.findIndex(c=>c.wrong==='魔型'&&c.right==='模型');
    mv.adoptCandidate(ci);
    t('采纳进词库',ci>=0&&mv.S.hotwords.some(h=>h.word==='模型'&&h.wrong==='魔型'));
    t('采纳后纠错生效',mv.applyCorrections('魔型很好用').text==='模型很好用');
    /* 重置 */
    mv.resetAll();await sleep(150);
    t('重置恢复',mv.S.history.length===8&&mv.S.hotwords.length===3,'hist='+mv.S.history.length);
    t('重置后首启再弹',$('#obmodal').classList.contains('open'));
    $('#ob-skip').click();await sleep(120);
  }catch(e){R.push({name:'EXCEPTION',pass:false,detail:String(e&&e.stack||e)})}
  const p=document.createElement('pre');p.id='testresult';p.textContent='TESTRESULT:'+JSON.stringify(R);document.body.appendChild(p);
})();
