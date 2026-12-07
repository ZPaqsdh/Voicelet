// 页面加载完成后注入：把定稿 UI 内部模拟函数整体替换为真实后端 IPC。
(function(){
  if(!window.ipc||!window.__mv) return;
  var send=window.__send||function(o){ try{window.ipc.postMessage(JSON.stringify(o));}catch(e){} };
  var mv=window.__mv, S=mv.S;
  function collect(){ return {onboarded:S.onboarded,settings:S.settings,hotwords:S.hotwords,history:S.history,candidates:S.candidates,downloaded:S.downloaded,logs:S.logs}; }

  // 持久化：真实写 config.json（后端），不再 localStorage
  window.save=function(){ send({cmd:'saveConfig',config:collect()}); };
  window.log=function(msg){ var line='['+new Date().toTimeString().slice(0,8)+'] '+msg; S.logs.push(line); if(S.logs.length>200)S.logs.shift(); send({cmd:'log',msg:msg}); };

  // 录音：真实 WASAPI 采集
  window.startRec=function(){ if(mv.runtime.state==='rec'||mv.runtime.busy)return false; send({cmd:'startRec'}); mv.setState('rec'); return true; };
  window.stopRec=function(){ if(mv.runtime.state!=='rec')return Promise.resolve(false); send({cmd:'stopRec'}); mv.setState('busy'); return Promise.resolve(true); };

  // 上屏：真实 SendInput / 剪贴板（不再写演示输入框）
  window.outputText=function(text){ send({cmd:'output',text:text}); return Promise.resolve(true); };
  window.copyText=function(text){ send({cmd:'copy',text:text}); return Promise.resolve(true); };
  window.srShow=function(){ return Promise.resolve(); };

  // 热词 / 候选 / 重置 / 导出：真实落盘
  window.addHotword=function(h,silent){
    if(!h||!h.word||!h.word.trim()){ if(!silent)toast('请先填写正确词'); return false; }
    h.word=h.word.trim();
    if(S.hotwords.some(function(x){return x.word===h.word;})){ if(!silent)toast('词库已存在：'+h.word); return false; }
    S.hotwords.push({word:h.word,wrong:(h.wrong||'').trim(),py:h.py||'',src:h.src||'手动'});
    window.save(); mv.renderHot(); if(!silent){toast('已添加：'+h.word); window.log('热词添加 '+h.word);}
    return true;
  };
  window.adoptCandidate=function(i){ var c=S.candidates[i]; if(!c)return; window.addHotword({word:c.right,wrong:c.wrong,py:'',src:'自动学习'},true); S.candidates.splice(i,1); window.save(); mv.renderCandidates(); toast('已加入纠错词库：'+c.wrong+' → '+c.right); };
  window.resetAll=function(){ send({cmd:'reset'}); };
  window.exportHistory=function(){ send({cmd:'exportHistory'}); return ''; };

  // 引擎切换 / 下载
  window.switchEngine=function(k){ if(!S.downloaded[k]){toast('请先下载该模型再切换');return false;} S.settings.engine=k; window.save(); mv.renderEngines(); mv.mpSync(); mv.refreshChips(); toast('引擎切换：'+mv.ENGINES[k].name); return true; };
  window.downloadEngine=function(k){
    if(S.downloaded[k])return Promise.resolve();
    if(k!=='sensevoice'){ toast('该引擎下载暂未开放，当前内置 SenseVoice-Small','err'); return Promise.resolve(); }
    send({cmd:'download',engine:k}); return Promise.resolve();
  };
  window.mpDownload=function(k){ return window.downloadEngine(k); };

  // 电平：真实录音电平驱动波形（替换模拟 vnSim）
  window.vnSim=function(dt){ var v=window.__level||0; VN.lv+=(v-VN.lv)*Math.min(1,dt*22); return VN.lv; };

  // 内存徽章：真实值由后端推送，这里不再写死
  var _rc=mv.refreshChips;
  window.refreshChips=function(){ _rc(); var el=document.getElementById('memval'); if(el&&window.__memMB)el.textContent='内存占用 '+window.__memMB+'MB'; };

  // 设备下拉：用真实设备列表（后端推送后重建）
  window.__rebuildDev=function(){ if(window.__devices)window.__realDevices(window.__devices); };

  // 首启向导设备步：改用真实设备列表
  var _obRender=mv.obRender;
  mv.obRender=function(){
    _obRender();
    var sel=document.getElementById('ob-dev');
    if(sel&&window.__devices&&window.__devices.length){
      var cur=S.settings.dev;
      sel.textContent='';
      window.__devices.forEach(function(n){ var o=document.createElement('option'); o.value=n; o.textContent=n; sel.append(o); });
      var match=window.__devices.find(function(n){return n===cur;})||window.__devices.find(function(n){return /CABLE Output/i.test(n);})||window.__devices[0];
      if(match){ sel.value=match; S.settings.dev=match; }
    }
  };

  // 测试电平：真实短暂采集
  var lb=document.getElementById('levelbtn');
  if(lb){ lb.onclick=function(){ send({cmd:'levelTest'}); toast('正在采集真实输入电平…'); }; }

  // 浏览模型目录：真实文件夹选择
  var bb=document.getElementById('browsebtn');
  if(bb){ bb.onclick=function(){ send({cmd:'browseDir'}); }; }
  window.__realDir=function(p){ if(p){ var mi=document.getElementById('mdir'); if(mi){mi.value=p; S.settings.mdir=p; window.save(); mv.refreshChips(); toast('模型目录：'+p);} } };

  // 托盘（页面内悬浮按钮）：真实窗口控制
  var tb=document.getElementById('traybtn');
  if(tb){ tb.onclick=function(e){ e.stopPropagation(); document.getElementById('traymenu').classList.toggle('open'); }; }
  document.querySelectorAll('#traymenu button').forEach(function(b){
    b.onclick=function(){
      var act=b.dataset.act; document.getElementById('traymenu').classList.remove('open');
      if(act==='open'){ send({cmd:'showWindow'}); }
      if(act==='rec'){ mv.runtime.state==='rec'?window.stopRec():window.startRec(); }
      if(act==='hist'){ send({cmd:'showWindow'}); mv.goPage('p-hist'); }
      if(act==='reload'){ send({cmd:'getConfig'}); toast('配置已重载'); }
      if(act==='exit'){ send({cmd:'hideWindow'}); toast('已最小化到托盘，点击右下角图标恢复'); }
    };
  });

  // 同步 __mv 钩子
  mv.save=window.save; mv.startRec=window.startRec; mv.stopRec=window.stopRec;
  mv.addHotword=window.addHotword; mv.adoptCandidate=window.adoptCandidate; mv.resetAll=window.resetAll;
  mv.exportHistory=window.exportHistory; mv.switchEngine=window.switchEngine; mv.downloadEngine=window.downloadEngine;
  mv.outputText=window.outputText; mv.copyText=window.copyText;

  window.__realReady=true;
  // 拉取真实配置 / 设备 / 内存
  send({cmd:'getConfig'}); send({cmd:'listDevices'}); send({cmd:'mem'});
})();
