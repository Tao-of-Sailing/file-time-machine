// Temporary WebKit host. The responses come from two native MCP reads of a disposable project.
;(()=>{
  let current={waiting_for_project:true}, language='zh-CN'
  const send=msg=>window.postMessage({jsonrpc:'2.0',...msg},'*')
  window.addEventListener('message',({data:{id,method,params}})=>{
    if(method==='ui/initialize')send({id,result:{hostContext:{theme:'light'}}})
    if(method==='tools/call'&&params.name==='set_ui_language'){
      language=params.arguments.language
      send({id,result:{content:[{type:'text',text:JSON.stringify({ui_language:language})}]}})
    }
    if(method==='tools/call'&&params.name==='current_rounds')
      send({id,result:{content:[{type:'text',text:JSON.stringify({...current,ui_language:language})}]}})
  })
  window.addEventListener('DOMContentLoaded',async()=>{
    const id=value=>document.getElementById(value)
    const wait=ms=>new Promise(r=>setTimeout(r,ms))
    const snap=name=>window.__TAURI__.core.invoke('capture',{name})
    const check=(ok,msg)=>{if(!ok)throw new Error(msg)}
    const shot=async name=>{
      await wait(400)
      await snap('panel-'+name)
      check(document.documentElement.scrollWidth<=innerWidth+1,name+' 横向溢出')
    }
    try{
      await snap('narrow')
      await wait(300)
      check(!id('browse-history').hidden,'等待入口')
      await shot('waiting')
      id('refresh').click()
      await wait(150)
      check(!id('browse-history').hidden,'重复等待保留浏览入口')
      send({method:'ui/notifications/host-context-changed',params:{theme:'dark'}})
      await shot('waiting-dark')
      id('language').click()
      await shot('waiting-dark-en')
      check(id('waiting').textContent.includes('Start a chat')&&id('browse-history').textContent.includes('Browse'),'英文等待态')
      send({method:'ui/notifications/host-context-changed',params:{theme:'light'}})
      await shot('waiting-en')
      id('language').click()
      await wait(200)
      current={...panelFixtures[0],historical_session:true}
      send({method:'ui/notifications/host-context-changed',params:{toolInfo:{id:'old'},theme:'dark'}})
      // A covered WebView defers context changes until it becomes visible.
      if(document.hidden){
        await snap('log:covered panel, requesting an explicit refresh')
        id('refresh').click()
      }
      for(let i=0;i<40&&!id('state').textContent.includes('只读');i++)await wait(50)
      check(id('state').textContent.includes('只读')&&!document.querySelector('.rename')&&id('pause').hidden,'已知会话只读')
      await shot('history-dark')
      send({method:'ui/notifications/host-context-changed',params:{theme:'light'}})
      await shot('history-light')
      current=panelFixtures[0]
      check(current.awaiting_session&&current.enabled,'工程继承')
      id('refresh').click()
      await wait(190)
      check(id('project').textContent==='测试时光机'&&id('pause').hidden,'只浏览')
      await shot('session')
      current=panelFixtures[1]
      id('refresh').click()
      await wait(200)
      check(document.querySelector('.rename')&&!id('pause').hidden,'改名入口')
      check(document.querySelector('.file small')?.textContent.includes('未保存原文'),'超限前序')
      await shot('light')
      const original=document.querySelector('.title strong').textContent
      id('language').click()
      await shot('light-en')
      check(getComputedStyle(document.querySelector('.changes'),'::before').display==='none','窄栏统计换行无悬空竖线')
      check(document.querySelector('.title strong').textContent===original,'任务标题保持原文')
      check(document.querySelector('.file small')?.textContent.includes('Metadata only'),'英文限额提醒')
      id('language').click()
      await wait(200)
      document.querySelector('.rename').click()
      await shot('edit')
      id('name-cancel').click()
      send({method:'ui/notifications/host-context-changed',params:{theme:'dark'}})
      await shot('dark')
      id('language').click()
      await shot('dark-en')
      id('language').click()
      await wait(200)
      id('map-view').click()
      await shot('map-narrow')
      id('language').click()
      await shot('map-en-narrow')
      check(!id('map').hidden&&id('map').textContent.includes('Modified'),'英文矩阵')
      await snap('wide')
      await shot('map-en-wide')
      id('language').click()
      await wait(180)
      await snap('wide')
      await shot('map-wide')
      document.querySelector('[data-path="数据/冬季卫星影像.tif"][data-number="9"]').click()
      check(document.querySelector('.map-limit')?.textContent.includes('未保存原文'),'地图提示')
      await shot('map-limit')
      await snap('log:PASS')
    }catch(e){
      await snap('log:FAIL '+e+' '+e.stack)
      await snap('problem')
    }finally{await snap('end')}
  })
})()
