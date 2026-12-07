// Voicelet 后端→前端桥接（init 脚本，先于页面脚本运行，只定义接收函数）。
(function(){
  if(!window.ipc) return;
  var send=function(o){ try{ window.ipc.postMessage(JSON.stringify(o)); }catch(e){} };
  window.__send=send;
  window.__real=true;
  // 后端推送真实配置：合并进 S 并重渲染（保留页面渲染函数）
  window.__realConfig=function(c){
    try{
      var mv=window.__mv; if(!mv||!mv.S)return;
      var S=mv.S;
      if(c.settings)S.settings=Object.assign(S.settings,c.settings);
      if(c.hotwords)S.hotwords=c.hotwords;
      if(c.history)S.history=c.history;
      if(c.candidates)S.candidates=c.candidates;
      if(c.downloaded)S.downloaded=c.downloaded;
      if(c.logs)S.logs=c.logs;
      if(typeof c.onboarded==='boolean')S.onboarded=c.onboarded;
      if(mv.renderAll)mv.renderAll();
      if(!S.onboarded&&mv.obOpen&&!mv.OB.open)mv.obOpen();
    }catch(e){}
  };
  window.__realState=function(st,msg){ try{ if(window.__mv&&__mv.setState)__mv.setState(st,msg); }catch(e){} };
  window.__realResult=function(r){
    try{
      var mv=window.__mv; if(!mv)return;
      mv.S.history.unshift(r);
      if(mv.S.history.length>100)mv.S.history.pop();
      if(mv.renderHist)mv.renderHist(); if(mv.renderStats)mv.renderStats(); if(mv.renderHeat)mv.renderHeat(); if(mv.renderProx)mv.renderProx();
      if(mv.OB&&mv.OB.open&&mv.SP&&mv.SP.idx===3){mv.OB.tried=true;mv.obRender();}
    }catch(e){}
  };
  window.__realToast=function(m,k){ try{ toast(m,k||'ok'); }catch(e){} };
  window.__realLevel=function(v){
    try{
      window.__level=v;
      var bar=document.getElementById('levelbar'),num=document.getElementById('levelnum'),meter=document.getElementById('meter');
      var p=Math.round(v*100);
      if(bar)bar.style.width=p+'%';
      if(num)num.textContent=p+'%';
      if(meter)meter.setAttribute('aria-valuenow',p);
    }catch(e){}
  };
  window.__realMem=function(mb){ try{ var el=document.getElementById('memval'); if(el)el.textContent='内存占用 '+mb+'MB'; }catch(e){} };
  window.__realDevices=function(list){
    try{
      window.__devices=list;
      var sel=document.getElementById('dev'); if(!sel)return;
      var cur=sel.value;
      sel.textContent='';
      list.forEach(function(n){ var o=document.createElement('option'); o.value=n; o.textContent=n; sel.append(o); });
      // 尽量保留当前选择
      var match=list.find(function(n){return n===cur;})||list.find(function(n){return /CABLE Output/i.test(n);})||list[0];
      if(match){ sel.value=match; if(window.__mv&&__mv.S){__mv.S.settings.dev=match;} }
      if(window.__mv&&__mv.refreshChips)__mv.refreshChips();
      if(window.__mv&&__mv.OB&&__mv.OB.open&&__mv.obRender)__mv.obRender();
    }catch(e){}
  };
  window.__realLog=function(lines){ try{ if(window.__mv&&__mv.S){__mv.S.logs=lines;} }catch(e){} };
})();
