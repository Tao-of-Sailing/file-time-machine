'use strict'
// The library owns this page. It never selects a project for either host.
const storeView = (() => {
  const panel=$('storage'), controls=$('storeControls'), page=$('storePage')
  let snapshot, section='overview', selected='', generation=0
  const labels=['B','KB','MB','GB','TB']
  function bytes(n) {
    if(n==null)return tr('未知')
    let i=0
    while(n>=1000 && i<labels.length-1){n/=1000;i++}
    return Number(n.toFixed(n<10?2:1))+' '+labels[i]
  }
  function fail(e){
    page.innerHTML=`<p role="alert">${esc(messageUI(e))}</p>`
    warn(e)
  }
  function ask(title,html,label,action){
    modal(`<h2>${esc(title)}</h2>${html}<div class="storeActions"><button id="cancelStore">${tr('取消')}</button>
      <button id="confirmStore" class="primary">${esc(label)}</button></div><p id="storeError" role="alert"></p>`)
    $('cancelStore').onclick=()=>$('dialog').close()
    $('cancelStore').focus()
    const accept=$('confirmStore')
    accept.onclick=async()=>{
      accept.disabled=true
      try{
        await action()
        if(accept===$('confirmStore'))$('dialog').close()
      }catch(e){
        if(accept===$('confirmStore')){accept.disabled=false;$('storeError').textContent=messageUI(e)}
        warn(e)
      }
    }
  }
  function overview(){
    const {projects,free}=snapshot, usable=projects.filter(p=>!p.error)
    const sum=k=>usable.reduce((n,p)=>n+p[k],0)
    const logical=sum('logical'), unique=sum('referenced'), payload=sum('payload')
    const allocated=sum('allocated'), meta=sum('metadata')
    const exclusive=usable.every(p=>p.exclusive!=null)?sum('exclusive'):null
    const shared=exclusive!=null && allocated>exclusive
    const scale=Math.max(1,logical,allocated+meta)
    const bar=(label,n,color,extra=0)=>`<div class="usage"><span>${label}</span><div><span style="width:${100*n/scale}%;background:${color}"></span><span style="width:${100*extra/scale}%"></span></div><b>${bytes(n+extra)}</b></div>`
    page.innerHTML=`<div class="spaceTitle"><div><small>${shared?tr('历史磁盘分配 · 含共享块'):tr('历史磁盘分配')}</small><strong>${bytes(allocated+meta)}</strong></div>
      <span>${projectsUI(usable.length)}　·　${countUI(sum('points'),' 个检查点','checkpoint')}${free==null?'':tr('　·　磁盘可用 ')+bytes(free)}</span></div>
      ${bar(tr('逻辑总量'),logical,'#b9a58a') }${bar(tr('磁盘分配'),allocated,'var(--copper)',meta)}
      ${shared?bar(tr('正文独占'),exclusive,'#56877c'):''}
      <div class="spaceFacts">
        <span>${tr('去重节省')} <b>${bytes(Math.max(0,logical-unique))}</b></span>
        <span>${tr('多版共用')} <b>${bytes(sum('shared'))}</b></span>
        <span>${tr('正文对象')} <b>${bytes(allocated)}</b></span><span>${tr('清单等')} <b>${bytes(meta)}</b></span>
      </div>
      <details class="metrics"><summary>${tr('如何计算')}</summary>
        <p>${en()?`Logical size counts every file in each local checkpoint. Deduplication counts identical content once. Shared versions are already included. Compression and related savings are at least ${bytes(sum("compression"))}. Allocated space includes file blocks, manifests and exports, excluding directories, app settings and RAM.`:`逻辑总量累加每个本机检查点的完整文件大小。去重节省按相同内容只算一次。多版共用已包含在正文中。压缩等减少的分配量至少为 ${bytes(sum('compression'))}。磁盘分配统计文件占用的磁盘块，含清单和导出，不含目录、应用设置和内存缓存。`}</p>
        <p>${en()?`Saved content totals ${bytes(payload)}. Git references (${bytes(sum("git"))}) and unreadable projects are excluded. Clones and snapshots may share blocks, so totals can count blocks twice. Exclusive space excludes shared blocks. A new analysis runs before cleanup.`:`正文文件长度合计 ${bytes(payload)}。仅引用 Git 的 ${bytes(sum('git'))} 未计入本机正文。统计不含无法读取的工程。系统克隆和快照可能共用磁盘块，分配量按文件相加时会重复计算。正文独占只统计没有其他引用的块。清理前会重新分析。`}</p></details>
      <div class="spaceHead"><h3>${tr('工程用量')}</h3><small>${tr('按磁盘分配排序')}</small></div>
      ${usable.sort((a,b)=>b.allocated+b.metadata-a.allocated-a.metadata).map(p=>`<details class="usageItem"><summary>
        ${icon('folder')}<div><b>${esc(p.name)}</b><small>${esc(p.source)}</small></div>
        <small>${roundsUI(p.rounds)}</small><b>${bytes(p.allocated+p.metadata)}</b><span>⌄</span></summary>
        <div class="usageDetails">
          <p>${en()?`Unique ${bytes(p.referenced)} · Shared ${bytes(p.shared)} · Metadata only ${p.limited}`:`原文去重后 ${bytes(p.referenced)}　·　共用 ${bytes(p.shared)}　·　${p.limited} 项次仅记录信息`}</p>
          <div><section><b>${tr('近期新增原文')}</b>${p.growth.map(e=>`<p>${when(e.time)} <b>+${bytes(e.size)}</b></p>`).join('')||`<p>${tr('暂无增长')}</p>`}</section>
          <section><b>${tr('较大文件 · 历史峰值')}</b>${p.large.map(([n,s])=>`<p><span title="${esc(n)}">${esc(n)}</span> <b>${bytes(s)}</b></p>`).join('')||`<p>${tr('暂无完整原文')}</p>`}</section></div>
          <button data-config="${p.id}">${tr('设置工程限额 →')}</button>
        </div></details>`).join('')||`<p>${tr('本机还没有可统计的历史。可以先设置全局策略。')}</p>`}
      ${projects.filter(p=>p.error).map(p=>`<p role="alert">${esc(p.id.slice(0,8))} · ${esc(messageUI(p.error))}</p>`).join('')}`
    for(const button of page.querySelectorAll('[data-config]'))
      button.onclick=()=>{selected=button.dataset.config;tab('policy')}
  }
  function policy(){
    const {settings}=snapshot, custom=settings.projects[selected], rule=custom||settings.defaults
    const field=(key,label,value,max=100000000,min=0)=>`<label>${label}<span><input type="number" step="1"
      name="${key}" value="${value}" min="${min}" max="${max}" required><small>MB</small></span></label>`
    page.innerHTML=`<form id="limitForm">
      <div class="spaceHead"><h3>${selected?custom?tr('工程单独设置'):tr('当前沿用全局策略'):tr('全局默认策略')}</h3>
      <div class="presets"><button type="button" data-level="0">${tr('轻量')}</button><button type="button" data-level="1">${tr('均衡')}</button>
      <button type="button" data-level="2">${tr('完整')}</button></div></div>
      <div class="policyGrid">
      ${field('file',tr('单文件上限'),rule.file,500,1)}${field('task',tr('单任务新增上限'),rule.task)}
      ${field('project',tr('单工程容量上限'),rule.project)}${field('notify',tr('工程容量提醒'),rule.notify)}
      ${selected?'':field('total',tr('全部工程合计上限'),settings.total)+field('reserve',tr('磁盘最少保留'),settings.reserve)}</div>
      <label class="limitMode">${tr('超限处理')}<select name="stop"><option value="no">${tr('仅记录信息，不保存原文')}</option>
      <option value="yes" ${rule.stop?'selected':''}>${tr('停止本次采集并提示')}</option></select></label>
      <p>${tr('单文件 1–500 MB。其余填 0 关闭该项。档位只调整单文件和提醒。限额从下次自动采集生效，按新增正文文件长度计，清单另计。已有历史会保留。')}</p>
      ${selected?`<p>${en()?'Global limit ':'全局合计上限 '}${settings.total?bytes(settings.total*1e6):tr('未设置')}${en()?' · Reserved ':'，磁盘保留 '}${bytes(settings.reserve*1e6)}${en()?'.':'。'}</p>`:''}
      <div class="storeActions"><span id="policyStatus" role="status"></span>${custom?`<button type="button" id="inherit">${tr('恢复全局策略')}</button>`:''}
      <button type="submit" class="primary">${tr('保存策略')}</button></div></form>`
    const form=$('limitForm')
    for(const b of form.querySelectorAll('[data-level]'))b.onclick=()=>{
      const [file,notify]=[[10,1000],[50,5000],[500,20000]][b.dataset.level]
      form.elements.file.value=file;form.elements.notify.value=notify
      $('policyStatus').textContent=en()?b.textContent+' selected. Save to apply.':'已选'+b.textContent+'，保存后生效'
    }
    const save=async inherit=>{
      const next=JSON.parse(JSON.stringify(settings)), fields=new FormData(form)
      const data={stop:fields.get('stop')==='yes'}
      for(const k of ['file','task','project','notify'])data[k]=Number(fields.get(k))
      if(inherit)delete next.projects[selected]
      else if(selected)next.projects[selected]=data
      else Object.assign(next,{defaults:data,total:Number(fields.get('total')),reserve:Number(fields.get('reserve'))})
      const token=generation
      form.inert=true
      try{
        snapshot.settings=await call('storage_policy',{settings:next,previous:settings})
        if(token!==generation)return
        policy()
        $('policyStatus').textContent=tr('已保存')
        note(tr('存储策略已更新，已有历史保持不变'))
      }catch(e){if(token===generation)$('policyStatus').textContent=messageUI(e)}
      finally{form.inert=false}
    }
    form.onsubmit=e=>{e.preventDefault();save(false)}
    if($('inherit'))$('inherit').onclick=()=>save(true)
  }
  async function deleted(token){
    page.innerHTML=`<p role="status">${tr('正在核对删除前的原文…')}</p>`
    const rows=await call('storage_deleted',{id:selected})
    if(token!==generation)return
    const labels={exact:tr('可另存 · 删除前'),earlier:tr('仅有较早版本'),info:tr('仅记录信息'),unavailable:tr('原文不可用')}
    page.innerHTML=`<div class="spaceHead"><h3>${tr('已删除文件')} <small>${countUI(rows.length,' 项','item')}</small></h3><select aria-label="${tr('按恢复状态筛选')}" id="deletedFilter">
      <option value="">${tr('全部状态')}</option>${Object.entries(labels).map(([k,v])=>`<option value="${k}">${v}</option>`).join('')}</select></div>
      <p>${tr('只列出能从前后检查点确认的删除。仅保留较早版本时，副本可能与删除前不同。未采集、被忽略、仅引用 Git 或两次取样间短暂存在的文件无法在这里恢复。')}</p>
      <div id="deletedList"></div>`
    function list(){
      const filter=$('deletedFilter').value
      $('deletedList').innerHTML=rows.map((r,i)=>filter && r.kind!==filter?'':`<div class="deletion">
        <div><b>${esc(r.path)}</b><small>${roundUI(num(r.number-1))} · ${hostLabel(r.tool)||tr('来源未知')} · ${date(r.at)} · ${bytes(r.size)}</small>
        <small class="${r.kind==='exact'?'safe':'caution'}">${labels[r.kind]}${r.kind==='info'?tr(' · 未保存原文'):''}${r.candidate?tr(' · 可能已移动，待核对'):''}</small>
        ${r.version?`<small>${tr('留存于 ')}${date(r.version.time)} · ${bytes(r.version.size)}</small>`:''}</div>
        ${r.version?`<button data-preview="${i}">${tr('预览')}</button><button data-save="${i}">${tr('另存副本')}</button>`:''}</div>`).join('')||`<p>${tr('当前范围内没有对应的删除记录。')}</p>`
    }
    $('deletedFilter').onchange=list
    $('deletedList').onclick=async e=>{
      const btn=e.target.closest('button')
      if(!btn)return
      const i=btn.dataset.preview??btn.dataset.save, row=rows[i], req={...row,id:selected}
      const caption=`<p>${esc(row.path)}<br>${labels[row.kind]} · ${date(row.version.time)} · ${bytes(row.version.size)}</p>`
      if(btn.hasAttribute('data-save')){
        ask(row.kind==='earlier'?tr('另存较早的版本？'):tr('另存删除前的副本？'),
          caption+`<p>${row.kind==='earlier'?tr('缺少删除前的确切原文，此副本只代表上方的历史时点。'):''}${tr('请选择工程外的新文件名。不会覆盖同名文件。')}</p>`,
          tr('选择位置…'),async()=>{
            const result=await call('storage_save',req)
            note(result?tr('已另存 ')+result.name+'　·　'+bytes(result.size):tr('已取消另存'))
          })
        return
      }
      btn.disabled=true
      try{
        const view=await call('storage_preview',req)
        if(generation!==token)return
        modal(`<h2>${tr('历史原文')}</h2>${caption}${view.image?`<img class="restoreImage" src="${esc(view.image)}" alt="${tr('历史图片')}">`:`<pre class="restoreText">${esc(view.text)}</pre>`}`)
      }catch(e){warn(e)}
      finally{btn.disabled=false}
    }
    list()
  }

  function clean(token){
    page.innerHTML=`<div class="spaceHead"><h3>${tr('无引用的原文')}</h3><button id="analyze" class="primary">${tr('分析影响')}</button></div>
      <p>${tr('仅检查所选工程。保留所有检查点、共用原文和删除前版本。预计释放量按独占块保守估算。')}</p>
      <div id="impact" role="status"></div>
      <div class="spaceHead"><h3>${tr('当前窗口预览缓存')}</h3><button id="dropCache" ${snapshot.cache?'':'disabled'}>${tr('释放内存')}</button></div>
      <p>${en()?`Using ${bytes(snapshot.cache)} of ${bytes(snapshot.cacheLimit)}. Verified previews stay in memory for this window only. Closing it frees the cache without affecting history.`:`当前 ${bytes(snapshot.cache)}，上限 ${bytes(snapshot.cacheLimit)}。仅在本窗口复用已校验的预览，关闭窗口后释放，不占历史库空间。`}</p>`
    $('dropCache').onclick=()=>ask(tr('清空当前窗口缓存？'),`<p>${tr('不删除原文和历史。下次预览将重新生成。')}</p>`,tr('清空缓存'),async()=>{
      await call('storage_cache',{confirm:true});await refresh()
    })
    $('analyze').onclick=async()=>{
      const id=selected, button=$('analyze')
      button.disabled=true
      $('impact').textContent=tr('正在检查全部引用…')
      try{
        const plan=await call('storage_analyze',{id})
        if(generation!==token)return
        const impact=`<p>${en()?`Checked ${countUI(plan.points,'','checkpoint')} and ${roundsUI(plan.rounds)}. Protected ${bytes(plan.protected)}. Unknown or invalid items kept: ${plan.unknown}.`:`已检查 ${plan.points} 个检查点、${plan.rounds} 轮记录。保护 ${bytes(plan.protected)}，另有 ${plan.unknown} 个未知或异常条目保持原样。`}</p>
        <b>${plan.count?(en()?countUI(plan.count,'','unreferenced file')+' · Estimated savings ':'可清理 '+plan.count+' 个无引用对象 · 预计释放 ')+bytes(plan.freed):tr('没有可安全清理的对象')}</b>`
        $('impact').innerHTML=impact+(plan.count?`<button id="removeUnused">${tr('查看并清理…')}</button>`:'')
        if(plan.count)$('removeUnused').onclick=()=>ask(tr('确认清理无引用对象？'),impact+
          `<p>${tr('只删除刚才列入分析的无引用对象。此操作不可撤销。确认时会再次检查引用。')}</p>`,tr('确认清理'),async()=>{
            const done=await call('storage_clean',{id,confirm:true,token:plan.token})
            await refresh()
            note(en()?countUI(done.count,'','file')+' removed. History preserved.':'已清理 '+done.count+' 个无引用对象。保留所有历史。')
          })
      }catch(e){if(generation===token)$('impact').textContent=messageUI(e)}
      finally{button.disabled=false}
    }
  }
  async function tab(next){
    section=next
    const token=++generation
    for(const btn of $('storageTabs').children)btn.setAttribute('aria-pressed',String(section===btn.dataset.page))
    panel.scrollTop=0
    controls.replaceChildren()
    if(!snapshot)return
    if(section==='overview'){overview();return}
    const projects=snapshot.projects.filter(p=>!p.error)
    if(!projects.some(p=>p.id===selected))selected=section==='policy'?'':projects[0]?.id||''
    controls.innerHTML=`<label>${tr('适用范围')}<select id="storageScope" aria-label="${tr('工程范围')}">
      ${section==='policy'?`<option value="">${tr('全局默认')}</option>`:''}
      ${projects.map(p=>`<option value="${p.id}" title="${esc(p.source)}">${esc(p.name.slice(0,28))}　·　${esc(p.id.slice(0,8))}</option>`).join('')}</select></label>`
    $('storageScope').value=selected
    if(selected){
      const location=document.createElement('small')
      location.textContent=projects.find(p=>p.id===selected).source
      controls.appendChild(location)
    }
    $('storageScope').onchange=e=>{selected=e.target.value;tab(section)}
    if(section==='policy')policy()
    else if(!selected){
      controls.replaceChildren()
      page.innerHTML=`<p>${tr('本机还没有可管理的工程记录。')}</p>`
    }
    else if(section==='clean'){
      try{
        const state=await call('storage_cache')
        if(token!==generation)return
        snapshot.cache=state
        clean(token)
      }catch(e){if(token===generation)fail(e)}
    }
    else try{await deleted(token)}catch(e){if(token===generation)fail(e)}
  }
  async function refresh(){
    if(browsing || $('library').hidden)return
    const token=++generation
    $('storagePage').setAttribute('aria-pressed','true')
    $('homePage').setAttribute('aria-pressed','false')
    $('project').textContent=tr('本机　›　存储管理')
    panel.hidden=false
    $('homePanel').hidden=true
    controls.replaceChildren()
    page.innerHTML=`<p role="status">${tr('正在统计本机历史…')}</p>`
    snapshot=null
    $('storageTabs').inert=true
    try{
      const result=await call('storage')
      if(token!==generation)return
      snapshot=result
      note(tr('本机历史默认长期保留　·　不会自动清理'))
      await tab(section)
    }catch(e){if(token===generation)fail(e)}
    finally{$('storageTabs').inert=false}
  }
  $('homePage').onclick=()=>{generation++;returnHome()}
  $('storagePage').onclick=$('refreshStorage').onclick=refresh
  for(const btn of $('storageTabs').children)btn.onclick=()=>{if(btn.dataset.page==='policy')selected='';tab(btn.dataset.page)}
  async function relabel(){
    $('project').textContent=tr('本机　›　存储管理')
    if(!snapshot)return
    const top=panel.scrollTop, filter=$('deletedFilter')?.value
    const fields=Array.from(page.querySelectorAll('#limitForm [name]'),el=>[el.name,el.value])
    const open=[...page.querySelectorAll('details')].map(row=>row.open)
    await tab(section)
    if($('limitForm'))for(const [key,value] of fields)$('limitForm').elements[key].value=value
    if(filter&&$('deletedFilter')){
      $('deletedFilter').value=filter
      $('deletedFilter').onchange()
    }
    page.querySelectorAll('details').forEach((row,i)=>{row.open=!!open[i]})
    panel.scrollTop=top
    note(tr('本机历史默认长期保留　·　不会自动清理'))
  }
  return {refresh,tab,bytes,relabel}
})()
