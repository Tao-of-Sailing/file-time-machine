// Temporary WebKit host. The responses come from two native MCP reads of a disposable project.
;(()=>{
  let current={waiting_for_project:true}
  const send=msg=>window.postMessage({jsonrpc:'2.0',...msg},'*')
  window.addEventListener('message',({data:{id,method,params}})=>{
    if(method==='ui/initialize')send({id,result:{hostContext:{theme:'light'}}})
    if(method==='tools/call'&&params.name==='current_rounds')
      send({id,result:{content:[{type:'text',text:JSON.stringify(current)}]}})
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
      current={...panelFixtures[0],historical_session:true}
      send({method:'ui/notifications/host-context-changed',params:{toolInfo:{id:'old'},theme:'dark'}})
      await wait(190)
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
      document.querySelector('.rename').click()
      await shot('edit')
      id('name-cancel').click()
      send({method:'ui/notifications/host-context-changed',params:{theme:'dark'}})
      await shot('dark')
      id('map-view').click()
      await shot('map-narrow')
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
