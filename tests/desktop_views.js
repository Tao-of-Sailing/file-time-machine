;window.addEventListener('DOMContentLoaded',async()=>{
  const scenario=await window.__TAURI__.core.invoke('qa_case')
  if(scenario==='panel'){location.replace('panel.html');return}
  const wait=ms=>new Promise(r=>setTimeout(r,ms))
  const invoke=name=>window.__TAURI__.core.invoke('capture',{name})
  const assert=(condition,error)=>{if(!condition)throw new Error(error)}
  const until=async (fn,msg)=>{
    const end=performance.now()+6000
    while(!fn()){
      if(performance.now()>=end)throw new Error(msg+' '+$('status').textContent)
      await wait(50)
    }
  }
  const shot=async name=>{await wait(220);await invoke(name)}
  const fit=node=>assert(node.scrollWidth<=node.clientWidth+2,node.id+' 溢出 '+node.scrollWidth+'/'+node.clientWidth+' '+[...node.querySelectorAll('*')].filter(e=>e.scrollWidth>e.clientWidth+2).map(e=>e.id||e.className||e.tagName).slice(0,8).join(','))
  let exitByButton=false
  try{
    await until(()=>finderMode||book,'未加载记录')
    await document.fonts.ready
    if(scenario==='fullscreen'){
      await until(()=>document.querySelector('.lineOfCode'),'比较页')
      // Model a window manager that accepts the command but declines the transition.
      const original=call, button=$('focusReading')
      let enabled=false, requests=0, exits=0, accept=Infinity
      call=async(op,args={})=>{
        if(op!=='fullscreen')return original(op,args)
        const previous=enabled
        if(args.enabled===true)enabled=(++requests>=accept)||enabled
        if(args.enabled===false){exits++;enabled=false}
        return previous
      }
      const returned=()=>!focused()&&$('filePane').offsetWidth&&$('band').offsetWidth
      await button.onclick()
      assert(returned(),'系统未进入全屏，应自动还原书页')
      assert(requests===2&&$('status').textContent.includes('全屏'),'有限重试并说明失败')
      accept=requests+2
      await button.onclick()
      assert(enabled&&button.textContent.includes('退出全屏'),'首次失败后进入全屏')
      enabled=false
      window.dispatchEvent(new Event('resize'))
      await until(returned,'系统退出后还原书页')
      enabled=true
      await button.onclick()
      assert(button.textContent.includes('退出全屏'),'原先已全屏')
      document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))
      await until(returned,'退出专注')
      assert(enabled&&!exits,'保留用户原先的全屏窗口')
      enabled=false
      accept=Infinity
      const pending=button.onclick()
      const count=requests
      document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))
      await pending
      assert(requests===count&&!enabled&&returned(),'取消后不自动重入')
      call=original
      await invoke('log:拒绝、一次重试、系统退出、原有全屏、切换时取消通过')
      note('核对系统窗口状态')
      await button.onclick()
      await wait(1300)
      if(await call('fullscreen')){
        assert(focused()&&button.textContent.includes('退出全屏'),'原生状态')
        await leaveFocus()
        await wait(1100)
        assert(returned()&&!await call('fullscreen'),'原生退出')
        await invoke('log:本机窗口进入并退出全屏通过')
      }else{
        assert(returned()&&button.ariaPressed==='false'&&$('status').textContent.includes('系统未进入全屏'),'原生拒绝时恢复')
        await shot('fullscreen-denied')
        await invoke('log:本机未进入全屏，回到原书页并说明原因通过')
      }
    }else if(scenario==='preferences'){
      await until(()=>document.querySelector('.lineOfCode'),'重开')
      assert(size===19&&!wrap,'重开保留字号与换行 '+[size,wrap])
      $('fontSize').click()
      $('wrap').click()
    }else if(browsing){
      assert($('homeNav').hidden && !$('host-codex'),'浏览隔离')
      assert(!$('manageCleanup'),'只读入口不提供卸载')
      for(const op of ['setup_status','storage','confirm','rename','cleanup_plan','cleanup_review','cleanup_apply']){
        let blocked=false
        try{await call(op)}catch{blocked=true}
        assert(blocked,'只读限制 '+op)
      }
      $('projects').querySelector('details').open=true
      const first=$('projects').querySelector('.historyRound span'),expected=first.textContent
      first.textContent='旧窗口'
      window.dispatchEvent(new Event('focus'))
      await until(()=>first.textContent===expected,'首页切回同步标题')
      await shot('browse')
    }else if(scenario==='purge'){
      rememberReading()
      const d=$('dialog')
      const select=async id=>{
        $(id).click()
        await until(()=>$('clean-purge'),'重新检查范围')
        assert($('clean-codex')?.checked&&$('clean-antigravity')?.checked,'两端接入必须保留')
        $('clean-purge').click()
        $('continueCleanup').click()
        await until(()=>$('irreversible'),'不可撤销提醒')
        assert($('confirmCleanup').disabled&&!$('irreversible').checked&&$('backupCleanup').checked,'不延用上次确认')
        $('irreversible').click()
      }
      const run=async expected=>{
        $('confirmCleanup').click()
        await until(()=>$('cancelCleanup'),'处理后回执')
        assert(d.textContent.includes(expected),d.textContent)
      }
      await select('manageCleanup')
      await run('已取消卸载')
      $('cancelCleanup').click()
      await until(()=>!d.classList.contains('cleanup'),'关闭')
      await select('manageCleanup')
      await run('未完成卸载')
      await shot('cleanup-unsafe')
      await select('retryCleanup')
      $('backupCleanup').click()
      const settings=(await call('storage')).settings
      await call('storage_policy',{settings,previous:settings})
      await run('范围已经变化')
      assert(localStorage.getItem('ftm.reading'),'未完成前保留偏好')
      await shot('cleanup-changed')
      await select('retryCleanup')
      await run('已校验备份')
      assert(!localStorage.getItem('ftm.reading'),'彻底卸载移除阅读偏好')
      await shot('cleanup-exported')
      await invoke('log:取消导出、禁止写入源工程、执行前状态变化、复查和备份后卸载通过')
      exitByButton=true
    }else if(scenario==='cleanup'){
      const d=$('dialog')
      const show=async()=>{
        $('manageCleanup').click()
        await until(()=>$('continueCleanup')||$('retryCleanup'),'核对接入')
        assert(!$('retryCleanup'),d.textContent)
      }
      const cancel=async button=>{
        button.click()
        await until(()=>!d.open&&!d.classList.contains('cleanup'),'关闭')
        assert(document.activeElement===$('manageCleanup'),'还原焦点')
      }
      const next=async id=>{
        $(id).click()
        await until(()=>$('confirmCleanup')||$('retryCleanup'),'进入确认页')
        assert(document.activeElement===$('cancelCleanup')&&!$('retryCleanup'),d.textContent)
      }
      const complete=async()=>{
        $('confirmCleanup').click()
        await until(()=>$('cancelCleanup'),'等待卸载完成')
        assert($('cleanupTitle').textContent==='操作完成',d.textContent)
      }
      await shot('cleanup-home')
      await show()
      assert($('clean-plugins').checked&&$('clean-codex')?.checked&&$('clean-antigravity')?.checked,d.textContent)
      assert(d.textContent.includes('1 个工程的 9 轮历史'),'动态计数')
      fit(d)
      await shot('cleanup')
      await shot('small')
      await shot('cleanup-min')
      fit(d)
      assert(d.scrollHeight<=d.clientHeight+1,'最小窗应显示全部选项')
      await invoke('key:tab')
      await wait(150)
      assert(document.activeElement===$('clean-plugins'),'Tab 首焦点')
      await invoke('key:down')
      await until(()=>$('clean-app').checked,'方向键切换')
      await invoke('key:escape')
      await until(()=>!d.open&&!d.classList.contains('cleanup'),'Esc 取消')
      await show()
      $('clean-codex').focus()
      await invoke('key:space')
      await until(()=>!$('clean-codex').checked,'空格切换插件')
      $('clean-antigravity').click()
      assert($('continueCleanup').disabled,'未选不能继续')
      await shot('cleanup-none')
      $('clean-purge').click()
      await next('continueCleanup')
      assert($('confirmCleanup').disabled&&$('backupCleanup').checked,'未二次确认或备份默认值错误')
      $('irreversible').click()
      assert(!$('confirmCleanup').disabled&&d.textContent.includes('可释放'),'确认前说明清理量')
      await shot('cleanup-confirm')
      await cancel($('cancelCleanup'))
      await show()
      await next('resetConnections')
      assert(d.textContent.includes('首次接入'),'独立重置说明')
      await shot('cleanup-reset')
      await cancel(d.querySelector('form button'))
      await show()
      $('clean-antigravity').click()
      await next('continueCleanup')
      assert(d.textContent.includes('Codex')&&!d.textContent.includes('Antigravity'),'仅卸选定插件')
      await complete()
      await cancel($('cancelCleanup'))
      await show()
      assert(!$('clean-codex')&&$('clean-antigravity').checked,'单端卸载不影响另一端')
      await next('resetConnections')
      await complete()
      await cancel($('cancelCleanup'))
      await show()
      assert(!$('clean-codex')&&!$('clean-antigravity')&&$('continueCleanup').disabled,'重置后不再列出插件')
      await shot('cleanup-empty')
      $('clean-app').click()
      await next('continueCleanup')
      await shot('cleanup-app')
      await complete()
      await shot('cleanup-done')
      exitByButton=true
      await invoke('log:双端勾选、动态计数、不可撤销确认、取消、焦点、单端卸载、重置和保留历史卸载通过')
    }else if(finderMode){
      await storeView.refresh()
      fit($('storage'))
      $('storePage').querySelector('details.usageItem').open=true
      await shot('storage')
      await storeView.tab('policy')
      await shot('policy')
      $('limitForm').querySelector('[data-level="0"]').click()
      $('limitForm').requestSubmit()
      await until(()=>$('policyStatus')?.textContent==='已保存','策略保存')
      assert((await call('storage')).settings.defaults.file===10,'策略持久化')
      await shot('small')
      await shot('policy-min')
      fit($('storage'))
      const scope=$('storageScope')
      scope.selectedIndex=1
      const key=scope.value
      scope.dispatchEvent(new Event('change'))
      assert($('limitForm').elements.file.value==='10','工程继承')
      $('limitForm').querySelector('[data-level="2"]').click()
      $('limitForm').requestSubmit()
      await until(()=>$('inherit')&&$('policyStatus').textContent==='已保存','工程覆盖')
      const policy=(await call('storage')).settings
      assert(policy.defaults.file===10&&policy.projects[key].file===500,'覆盖仅影响目标')
      await shot('policy-project')
      $('inherit').click()
      await until(()=>!$('inherit')&&$('policyStatus').textContent==='已保存','恢复全局')
      assert($('limitForm').elements.file.value==='10','恢复后沿用全局值')
      await storeView.tab('deleted')
      await shot('deleted-min')
      fit($('storage'))
      assert(document.querySelectorAll('.deletion').length===2,'删除数量')
      assert(document.querySelectorAll('[data-save]').length===1,'仅确切删除可另存')
      document.querySelector('[data-preview]').click()
      await until(()=>$('dialog').open,'删除预览')
      assert($('dialog').textContent.includes('旧稿'),'删除原文')
      await shot('deleted-preview')
      $('dialog').close()
      await storeView.tab('clean')
      $('analyze').click()
      await until(()=>$('impact').querySelector('b'),'影响分析')
      await shot('clean-min')
      fit($('storage'))
      assert(!$('dropCache').disabled&&$('removeUnused'),'预览与无引用对象分开处理')
      $('removeUnused').click()
      await shot('clean-confirm')
      assert(document.activeElement===$('cancelStore'),'清理默认取消')
      $('cancelStore').click()
      const check=()=>call('storage_analyze',{id:key})
      assert((await check()).count===1,'取消未删')
      $('removeUnused').click()
      $('confirmStore').click()
      await until(()=>!$('dialog').open&&$('analyze'),'确认后刷新')
      assert((await check()).count===0,'仅删除孤立对象')
      $('dropCache').click()
      $('confirmStore').click()
      await until(()=>!$('dialog').open&&$('dropCache')?.disabled,'释放预览缓存')
      await storeView.tab('deleted')
      assert(document.querySelectorAll('[data-save]').length===1,'清理后仍可恢复')
      await invoke('log:工程策略覆盖与恢复、分析、取消、清理无引用对象、清空缓存、保留历史通过')
    }else if(changePath?.endsWith('.html')){
      await until(()=>document.querySelector('.lineOfCode'),'长文')
      const pane=document.querySelector('.lines')
      await invoke('log:10000 行渲染到首屏 '+performance.now().toFixed(0)+' ms')
      assert(pane.children.length<300&&pane.scrollHeight>10000*25,'原文 1 万行分段排版')
      assert($('where').textContent==='0 / 1','下方变化')
      const begin=performance.now()
      $('nextHunk').click()
      assert(pane.scrollTop>0&&pane.querySelector('.here').textContent.includes('row-6000'),'长文导航')
      await invoke('log:定位第 6001 行 '+(performance.now()-begin).toFixed(1)+' ms')
      assert(pane.querySelector('.here').getBoundingClientRect().top<innerHeight,'跳转行可见')
      let t=performance.now()
      $('larger').click()
      assert(pane.querySelector('.here').getBoundingClientRect().top<innerHeight,'变字号留在原处')
      await invoke('log:重新排版 '+(performance.now()-t).toFixed(1)+' ms')
      $('fontSize').click()
      await shot('ten-thousand')
      pane.scrollTop=pane.scrollHeight
      await until(()=>pane.querySelector('[data-row="9999"]'),'最后一行')
      assert(pane.querySelector('[data-row="9999"] span').textContent.includes('row-9999'),'末行正文')
      await wait(120)
      assert(Math.abs(pane.scrollTop+pane.clientHeight-pane.scrollHeight)<2,'可见末行')
      pane.scrollTop=0
      await until(()=>pane.querySelector('[data-row="0"]'),'回到文首')
      t=performance.now()
      $('onlyChanges').click()
      assert(pane.children.length===9,'只看变化时保留六行')
      await invoke('log:折叠 '+(performance.now()-t).toFixed(1)+' ms')
      pane.scrollTop=0
      await shot('long-fold')
    }else{
      await until(()=>document.querySelector('.lineOfCode'),'原文')
      await invoke('normal')
      await shot('compare')
      const treeFile=path=>document.querySelector('#files .tree[title="'+path+'"]')
      treeFile('数据/冬季卫星影像.tif').click()
      await until(()=>$('sheets').textContent.includes('A 页仅记录信息'),'超限文件信息')
      assert($('sheets').textContent.includes('10000000000 字节'),'保留原大小')
      await shot('limit')
      treeFile('观测/十二月.md').click()
      await until(()=>document.querySelector('.lineOfCode'),'恢复原文')
      const col=book.columns[index], original=col.name, custom='十二月 · 港湾与潮汐'
      assert(index===8&&original&&original!=='请先阅读文档再调整','成果标题')
      $('traceTab').click()
      $('draft').value='草稿保留'
      $('draft').oninput()
      $('editTitle').click()
      $('titleInput').value=custom
      await shot('rename')
      $('titleForm').requestSubmit()
      await until(()=>!$('dialog').open,'保存改名 '+$('titleError')?.textContent)
      assert($('draft').value==='草稿保留'&&$('info').querySelector('h2').textContent===custom,'名称及说明')
      assert((await call('titles'))[col.round_id]===custom,'已持久化')
      await shot('trace-title')
      $('compareTab').click()
      await until(()=>document.querySelectorAll('.version strong')[1]?.textContent===custom,'新书签')
      assert($('track').textContent.includes(custom),'底部标题')
      await call('rename',{round_id:col.round_id,previous:custom,name:'候船时间'})
      await syncTitles()
      assert($('track').textContent.includes('候船时间')&&document.querySelectorAll('.version strong')[1].textContent==='候船时间','另一窗口改名同步')
      $('traceTab').click()
      $('info').querySelector('h2').ondblclick()
      $('titleAuto').click()
      await until(()=>!$('dialog').open,'恢复自动命名')
      assert(col.name===original,'恢复原始标题')
      $('compareTab').click()
      await until(()=>document.querySelector('.lineOfCode'),'原文重开')
      const panes=[...document.querySelectorAll('.lines')]
      const [left,right]=panes, label=()=>$('where').textContent
      const line=(pane,n)=>pane.querySelector('[data-row="'+n+'"]')
      function aligned(){
        assert(left.children.length===right.children.length,'行数')
        for(let i=0;i<left.children.length;i++){
          const l=left.children[i].getBoundingClientRect(),r=right.children[i].getBoundingClientRect()
          assert(Math.abs(l.y-r.y)<1&&Math.abs(l.height-r.height)<1,'第 '+i+' 行对齐 '+[l.y,r.y,l.height,r.height])
        }
        assert(left.scrollTop===right.scrollTop,'联动')
        if(wrap)panes.forEach(fit)
        fit($('reading'))
      }
      function topRow(){
        const y=left.getBoundingClientRect().top+1
        return [...left.children].find(el=>el.getBoundingClientRect().bottom>y)?.dataset.row
      }
      const {rows}=await call('diff',{a,b,left:changePath,right:changePath})
      assert(size===16&&wrap,'默认字号与换行 '+[size,wrap])
      assert(label()==='1 / 5','分组计入增删 '+label())
      aligned()
      assert(line(left,4).offsetHeight>line(left,3).offsetHeight,'多行等高')
      const range=document.createRange(),selection=window.getSelection()
      range.setStart(line(left,4).lastChild.firstChild,2)
      range.setEnd(line(left,15).lastChild.firstChild,9)
      selection.removeAllRanges()
      selection.addRange(range)
      let copied
      left.oncopy({currentTarget:left,preventDefault(){},clipboardData:{setData:(type,v)=>{copied=v}}})
      assert(copied===rows.slice(4,16).map(r=>r.old_text).join('').slice(2,-rows[15].old_text.length+9),'复制原始缩进和 CRLF')
      selection.removeAllRanges()
      $('nextHunk').click()
      await wait(110)
      assert(label()==='2 / 5','下一处')
      aligned()
      await shot('long-url')
      $('wrap').click()
      await wait(120)
      assert(!wrap&&left.scrollWidth>left.clientWidth,'关闭换行')
      left.scrollLeft=340
      assert(left.scrollLeft>=300,'横向阅读')
      $('wrap').click()
      await wait(110)
      assert(wrap&&left.scrollLeft===0,'恢复换行')
      $('prevHunk').click()
      await invoke('small')
      await wait(500)
      assert(innerWidth<=1082,'最小窗口')
      aligned()
      await shot('reading-min')
      $('onlyChanges').click()
      const fold=document.querySelector('.expandLines')
      assert(fold&&line(left,1)&&!line(left,0)&&line(left,7)&&!line(left,8),'±3 原文')
      await shot('fold-min')
      fold.click()
      assert(line(left,0)&&line(right,0),'双栏展开')
      aligned()
      $('onlyChanges').click()
      $('nextHunk').click()
      $('nextHunk').click()
      await wait(90)
      const top=topRow()
      for(let i=0;i<16;i++)$('larger').click()
      await wait(180)
      assert(size===32&&$('larger').disabled&&JSON.parse(localStorage.getItem('ftm.reading')).size===32,'字号记忆')
      aligned()
      assert(Math.abs(+topRow()-top)<=1,'字号变化位置 '+[top,topRow()])
      line(left,21).scrollIntoView({block:'center'})
      await wait(100)
      await shot('size32-min')
      $('fontSize').click()
      assert(size===16,'重置')
      await wait(100)
      const record={path:changePath,a,b,row:topRow()}
      let frame
      async function toggleFull(on){
        if(on){
          frame=[innerWidth,innerHeight]
          $('focusReading').click()
        }else document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))
        await until(()=>on?focused()&&$('focusReading').textContent.includes('退出全屏')&&innerHeight>frame[1]:
          !focused()&&innerWidth===frame[0]&&innerHeight===frame[1],'全屏窗口尺寸')
        await wait(450)
        const native=await call('fullscreen')
        await invoke('log:fullscreen '+JSON.stringify({on,native,width:innerWidth,height:innerHeight}))
        assert(native===on&&focused()===on,'本机全屏')
        assert(!!$('filePane').offsetWidth!==on&&!!$('band').offsetWidth!==on,'收放目录与时间轴')
      }
      await toggleFull(true)
      aligned()
      assert(Math.abs(+topRow()-record.row)<=1,'进入位置 '+[record.row,topRow()])
      await shot('reading-full')
      await toggleFull(false)
      assert(a===record.a&&b===record.b&&changePath===record.path&&Math.abs(+topRow()-record.row)<=1,'退出还原')
      document.dispatchEvent(new KeyboardEvent('keydown',{key:'F7'}))
      await wait(90)
      assert(label()==='4 / 5','键盘下一处')
      aligned()
      $('nextHunk').click()
      assert($('nextHunk').disabled&&label()==='5 / 5','末处差异')
      for(let i=0;i<6;i++)$('smaller').click()
      assert(size===12&&$('smaller').disabled,'字号下限')
      $('fontSize').click()
      await invoke('normal')
      await wait(400)
      ;[a,b]=[b,a]
      await showCompare()
      assert($('sheets').querySelector('.remove span').textContent.includes('09:40'),'反向比较')
      await shot('reverse')
      ;[a,b]=[b,a]
      await showCompare()
      $('files').querySelector('[title="图件/潮位.png"]').click()
      await until(()=>$('slider')&&$('blend').clientWidth,'图片加载')
      $('slider').value='37'
      $('slider').dispatchEvent(new Event('input'))
      await shot('picture')
      await toggleFull(true)
      assert($('slider').value==='37'&&$('textTools').hidden,'分界保持')
      $('slider').value='65'
      $('slider').dispatchEvent(new Event('input'))
      assert($('blend').querySelector('output').textContent==='65%','全屏分界移动')
      await shot('picture-full')
      await toggleFull(false)
      assert($('slider').value==='65'&&changePath==='图件/潮位.png','图片返回')
      $('files').querySelector('[title="观测/十二月.md"]').click()
      await until(()=>document.querySelector('.lineOfCode'),'偏好验证')
      for(let i=0;i<3;i++)$('larger').click()
      $('wrap').click()
      await wait(750)
      await invoke('log:阅读对照、复制、5 处变化、12–32 字号与图片通过')
    }
    await invoke('log:PASS')
  }catch(e){await invoke('log:FAIL '+e+' '+e.stack);await shot('problem')}
  finally{if(exitByButton)$('cancelCleanup').click();else await invoke('end')}
})
