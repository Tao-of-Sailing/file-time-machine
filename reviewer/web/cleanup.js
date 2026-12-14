'use strict'
// A local plan cannot be reused after cancelling, exporting or changing scope.
async function openCleanup(review){
  if(browsing||$('library').hidden||$('dialog').open)return
  const dialog=$('dialog'), close=dialog.querySelector('form button')
  const hosts={codex:'Codex',antigravity:'Antigravity Desktop'}
  const names=['codex','antigravity']
  let plan, done=false, removed=false, busy=false
  const title=t=>`<h2 id="cleanupTitle" tabindex="-1">${t}</h2>`
  const cancel=`<button id="cancelCleanup">${tr('取消')}</button>`
  const actions=body=>`<div class="cleanupActions">${body}</div>`
  const counts=()=>en()?roundsUI(plan.history.rounds)+" across "+projectsUI(plan.history.projects):`${plan.history.projects} 个工程的 ${plan.history.rounds} 轮历史`
  const leave=()=>{if(!busy)dialog.close()}
  dialog.classList.add('cleanup')
  dialog.setAttribute('aria-labelledby','cleanupTitle')
  dialog.oncancel=e=>{if(busy)e.preventDefault()}
  close.onclick=e=>{e.preventDefault();leave()}
  dialog.addEventListener('close',()=>{
    dialog.classList.remove('cleanup')
    dialog.removeAttribute('aria-labelledby')
    close.onclick=dialog.oncancel=null
    if(removed||review){call('cleanup_exit').catch(warn);return}
    if(!done)call('cleanup_cancel').catch(warn)
    $('manageCleanup')?.focus()
  },{once:true})

  function page(html,focus){
    busy=close.disabled=false
    modal(html)
    dialog.scrollTop=0
    if($('cancelCleanup'))$('cancelCleanup').onclick=leave
    $(focus)?.focus({preventScroll:true})
  }
  function fail(error){
    page(title(tr('未完成卸载与清理'))+`<p role="alert">${esc(messageUI(error))}</p>`+
      actions(cancel+`<button id="retryCleanup" class="primary">${tr('重新检查')}</button>`),'cancelCleanup')
    $('retryCleanup').onclick=inspect
  }
  async function inspect(){
    page(title(tr('卸载与清理'))+`<p role="status">${tr('正在核对接入和本机历史…')}</p>`+actions(cancel),'cancelCleanup')
    try{
      plan=await call('cleanup_plan')
      if(!dialog.open||!dialog.classList.contains('cleanup'))return
      if(review)await confirmChoice({mode:review})
      else options()
    }catch(e){if(dialog.open)fail(e)}
  }
  function options(){
    const {issues,history}=plan
    const available=names.filter(id=>plan[id]&&!issues[id])
    const checks=available.map(id=>`<label><input type="checkbox" id="clean-${id}" checked>${hosts[id]}</label>`).join('')
    const limits=names.filter(id=>issues[id]).map(id=>`${hosts[id]} · ${messageUI(issues[id])}`)
    const row=(id,heading,description,extra='')=>`<div class="cleanupOption">
      <label><input type="radio" name="cleanupMode" value="${id}" id="clean-${id}" ${id==='plugins'?'checked':''}>
        <span><b>${heading}</b><span>${description}</span></span></label>${extra}</div>`
    page(title(tr('卸载与清理'))+`<p>${tr('选择要移除的内容，原始工程文件不受影响。')}</p>
      <div class="cleanupModes" role="group" aria-label="${tr('选择卸载范围')}">
      ${row('plugins',tr('仅卸载插件'),tr('保留文件时光机应用和全部历史。'),
        checks?`<div class="cleanupHosts">${checks}</div>`:limits.length?'':`<p>${tr('当前没有已接入的插件。')}</p>`)}
      ${row('app',tr('卸载应用，保留历史'),tr('移除应用和全部插件，重装后可继续查看历史。'))}
      ${row('purge',tr('彻底卸载'),history?(en()?`Also deletes ${counts()} on this device. This cannot be undone.`:`同时删除本机 ${counts()}，无法撤销。`):tr('尚未核实本机历史，暂不能删除。'))}
      </div><div id="cleanupHint" role="status" tabindex="-1"></div>`+
      actions(`<button id="resetConnections"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 3v6h6M2.4 8.5A10 10 0 1 1 2 15"/></svg>${tr('重置接入')}</button>
        ${cancel}<button id="continueCleanup" class="primary">${tr('继续')} ${icon('arrow')}</button>`),'cleanupTitle')
    const modes=dialog.querySelector('.cleanupModes')
    function update(){
      const mode=modes.querySelector('input[type=radio]:checked').value
      const plugins=mode==='plugins'
      const errors=plugins?[...limits]:[...limits,messageUI(issues.reset),messageUI(issues.app),mode==='purge'&&messageUI(issues.purge)].filter(Boolean)
      const selected=available.filter(id=>$('clean-'+id).checked)
      for(const id of available)$('clean-'+id).disabled=!plugins
      if(plugins&&checks&&!selected.length)errors.push(tr('请选择要卸载的插件。'))
      $('cleanupHint').textContent=errors.join('　')
      $('continueCleanup').disabled=plugins?!selected.length:!!errors.length
      $('continueCleanup').onclick=()=>confirmChoice({mode,codex:selected.includes('codex'),antigravity:selected.includes('antigravity')})
    }
    modes.onchange=update
    update()
    $('resetConnections').onclick=()=>confirmChoice({mode:'reset'})
  }
  async function confirmChoice(choice){
    if(busy)return
    busy=close.disabled=true
    const {mode}=choice
    const purge=mode==='purge'
    const chosen=names.filter(id=>mode==='plugins'?choice[id]:plan[id]).map(id=>hosts[id]).join(en()?' and ':'、')
    const action={reset:tr('重置接入'),plugins:tr('卸载插件'),app:tr('卸载应用'),purge:tr('彻底卸载')}[mode]
    try{
      if((await call('cleanup_review',choice))?.handoff)return
    }catch(e){fail(e);return}
    const {history,application,other,reclaim}=plan
    const scope=chosen?(en()?`Removes the plugin, MCP and hooks from ${chosen}.`:`将从 ${chosen} 移除本插件及其 MCP 和钩子。`):tr('当前没有已接入的插件。')
    const contents=mode==='plugins'?`<p>${tr('保留应用、安装源、其他接入和全部历史。')}<br>${tr('工程开关和单聊暂停状态不变。')}</p>`
      :mode==='reset'?`<p>${tr('清除两端的专用安装源和连接缓存，回到首次接入状态。')}<br>${tr('保留应用、偏好、全部历史、工程开关和单聊暂停状态。')}</p>`
      :`<div class="cleanupPath"><b>${tr('将移除应用及接入资源')}</b><span>${esc(application)}</span>
        ${other?`<b>${tr('保留另一份应用')}</b><span>${esc(other)}</span>`:''}</div>
        ${purge?`<p class="cleanupDanger">${en()?`Permanently deletes ${counts()} on this device, plus preferences and project settings. This cannot be undone.`:`将删除本机 ${counts()}、偏好和工程设置，无法撤销。`}</p>
          <p>${en()?`Estimated space freed: ${reclaim.lower_bound?'at least ':''}${storeView.bytes(reclaim.bytes)}, excluding a new backup.`:`应用与历史预计${reclaim.lower_bound?'至少':''}可释放 ${storeView.bytes(reclaim.bytes)}，不计新备份。`}<br>${tr('保留原始工程、外部历史和手工备份。')}</p>
          <label><input type="checkbox" id="backupCleanup" checked>${en()?`Export and verify a backup first (${storeView.bytes(history.bytes)} of history)`:`卸载前导出并校验备份（历史内容 ${storeView.bytes(history.bytes)}）`}</label>
          <label class="cleanupDanger"><input type="checkbox" id="irreversible">${tr('我确认删除本机历史，了解此操作无法撤销')}</label>`
        :`<p>${tr('保留本机历史、偏好、工程开关和单聊暂停状态。重装后可继续使用。')}</p>`}`
    page(title(action+(en()?'?':'？'))+`<div class="cleanupReview"><p>${scope}</p>${contents}</div>`+
      actions(cancel+`<button id="confirmCleanup" class="primary ${purge?'destructive':''}">${en()?action:'确认'+action}</button>`),'cancelCleanup')
    const confirm=$('confirmCleanup')
    if(purge){
      const update=()=>{
        confirm.disabled=!$('irreversible').checked
        confirm.textContent=$('backupCleanup').checked?tr('选择备份位置并卸载'):tr('确认彻底卸载')
      }
      $('irreversible').onchange=$('backupCleanup').onchange=update
      update()
    }
    confirm.onclick=async()=>{
      if(busy||confirm.disabled)return
      const request={...choice,confirm:true,irreversible:purge&&$('irreversible').checked,backup:purge&&$('backupCleanup').checked}
      busy=close.disabled=true
      modal(title(action)+`<p role="status">${request.backup?tr('正在核对范围并导出备份。取消选择将停止卸载。'):tr('正在复查范围并处理，请稍候…')}</p>`)
      try{
        const result=await call('cleanup_apply',request)
        if(result.cancelled){
          page(title(tr('已取消卸载'))+`<p>${tr('未选择备份位置，未删除任何内容。')}</p>`+actions(`<button id="cancelCleanup">${tr('关闭')}</button>`),'cancelCleanup')
          return
        }
        done=true
        removed=result.removed
        let message=mode==='reset'?tr('已重置接入，可在首页重新接入。'):mode==='plugins'?(en()?`Removed the plugin from ${chosen}.`:`已卸载 ${chosen} 的文件时光机插件。`):tr('已卸载应用和插件。')
        if(result.purged){
          message+=tr('已清理本机历史和工程设置。')
          try{localStorage.removeItem('ftm.reading')}catch{message+=tr('阅读偏好未能清除。')}
        }else message+=tr('已保留本机历史和工程设置。')
        if(!removed){
          try{renderConnections(await call('setup_status'))}catch{message+=tr('请返回首页检查连接。')}
        }
        page(title(tr('操作完成'))+`<p role="status">${message}</p>`+
          (result.backup?`<div class="cleanupPath"><b>${tr('已校验备份')}</b><span>${esc(result.backup)}</span></div>`:'')+
          actions(`<button id="cancelCleanup" class="primary">${removed?tr('完成并退出'):tr('完成')}</button>`),'cancelCleanup')
      }catch(e){fail(e)}
    }
  }
  await inspect()
}
