'use strict'
let finderMode=false, browsing=false
function hookGuide(open){
  return `<details class="hookGuide" ${open?'open':''}>
    <summary><b>授权钩子</b>　Codex 设置 → Hooks</summary>
    <p>找到「文件时光机」，逐项查看命令，确认来源后再点「信任」。</p>
    <dl>
      <dt>UserPromptSubmit</dt><dd>任务开始时记录文件状态</dd>
      <dt>Stop</dt><dd>任务完成时，有变化才保存新一轮</dd>
      <dt>Interrupt</dt><dd>任务中断时记录已发生的变化</dd>
    </dl>
  </details>`
}
const hostLabel=tool=>tool==='codex'?'Codex':tool==='antigravity'?'Antigravity':''
function antigravityGuide(){
  return `<details class="hookGuide">
    <summary><b>核对钩子</b>　Antigravity 自定义 → 已安装</summary>
    <p>找到「文件时光机」，核对插件和钩子。只使用挂载一个本机目录的项目。</p>
    <dl>
      <dt>SessionStart</dt><dd>确认当前对话的工程目录</dd>
      <dt>PreInvocation</dt><dd>识别任务起点，合并连续调用</dd>
      <dt>PostInvocation</dt><dd>核对任务进度和中断状态</dd>
      <dt>Stop</dt><dd>等待任务空闲，有变化才保存</dd>
    </dl>
  </details>`
}
const setupActions={install:'接入',upgrade:'升级',repair:'修复接入',connect:'打开 Codex 确认安装'}
const registered={ready:'已注册',install:'未接入',upgrade:'可升级',repair:'需要修复',notice:'请核对',disabled:'已停用',connect:'待 Codex 确认'}
const winLocation='应用将保存在当前用户的 %LOCALAPPDATA%\\FileTimeMachinePlugin，并创建桌面和开始菜单快捷方式。'
function appLocation({application,other_application:other}){
  if(!application)return ''
  return `<div class="appLocation"><p><b>当前应用</b>　${esc(application)}</p>${other?`<p><b>另一份应用</b>　${esc(other)}</p>`:''}</div>`
}
function connectionRow({id,name,state,evidence:e,detected},setup) {
  const {windows}=setup
  const kind=state.action, ag=id==='antigravity', ready=kind==='ready', live=ready&&e.live
  const issue=e.error_at&&(!e.saved_at||e.error_at>=e.saved_at)
  const hint=ready?(issue?'上次采集异常':e.saved_at?'最近保存 '+when(e.saved_at):e.hook_at?'钩子已触发':state.check_hooks?'待本人审核钩子':'等待钩子触发'):''
  const detectedText=detected?'已检测到应用':'常用位置未检测到应用'
  const badge=live?'已连接':ready?'已注册，等待连接':kind==='install'?detectedText+' · 未接入':registered[kind]
  const action=setupActions[kind]
  const version=(state.from?state.from+' → ':'')+(state.version||'')
  const description=state.message||(ag&&kind==='install'?'将插件安装到当前用户的 Antigravity 插件目录。只记录已开启且只挂载一个目录的项目。':'')
  const guide=kind==='notice'?'':ag?antigravityGuide():hookGuide(ready&&(state.check_hooks||!e.hook_at))
  return `<details class="host" id="host-${id}">
    <summary><i class="signal ${issue&&ready||['repair','notice','connect'].includes(kind)?'problem':live?'live':''}"></i>
      <div><b>${esc(name)}</b><small>${esc([badge,hint].filter(Boolean).join(' · '))}</small></div>
      <span>${kind==='install'?'接入':kind==='connect'?'去确认':'管理'}</span></summary>
    <div class="hostBody">
      <dl class="facts">
        <div><dt>桌面应用</dt><dd>${detectedText}</dd></div>
        <div><dt>本机插件</dt><dd>${registered[kind]}${kind==='install'?'':' '+esc(version)}</dd></div>
        <div><dt>MCP 连接</dt><dd>${live?'已连接':e.live?'旧连接尚未关闭':'未检测到连接'}</dd></div>
        <div><dt>钩子</dt><dd>${kind==='disabled'?'已停用':e.hook_at?'上次触发 '+when(e.hook_at):state.check_hooks?'待本人审核':'尚未验证'}</dd></div>
        <div><dt>自动记录</dt><dd>${e.saved_at?'上次保存 '+when(e.saved_at):'尚无保存回执'}</dd></div>
      </dl>
      ${issue&&ready?'<p role="alert">上次取样失败，请在项目右栏检查具体提示。</p>':''}
      ${!ag?appLocation(setup):''}
      ${windows&&kind==='install'?'<p>'+winLocation+'</p>':''}
      ${description?'<p>'+esc(description)+'</p>':''}
      ${ag&&ready?'<p>从项目对话的「概览 → 扩展插件」打开文件时光机。若尚未识别目录，可先浏览本机历史。若未出现，请重启 Antigravity。</p>':''}
      ${guide}
      ${action&&kind!=='connect'?'<p>只接入所选工具。同一目录共享历史和记录开关，已开启的项目会继续记录。</p>':''}
      <div class="hostActions">
        ${state.can_connect?`<button data-operation="connect" class="primary">${setupActions.connect}</button>`:''}
        ${action?`<button class="${state.can_connect?'':'primary'}" data-operation="${kind}">${esc(action)}${kind==='install'?' '+esc(name):''}</button>`:''}
        ${kind==='install'?'<small>版本 '+esc(version)+'</small>':''}
        ${['ready','disabled','upgrade','repair'].includes(kind)?'<button class="remove" data-operation="disconnect">解除接入</button>':''}
        <button data-close>收起</button>
      </div>
    </div></details>`
}

function confirmSetup(hosts,setup,remove){
  const repair=!remove&&hosts.length===1, {windows}=setup
  return new Promise(resolve=>{
    const dialog=$('dialog')
    let accepted=false
    const title=repair?'修复 Codex 接入？':remove?'解除 '+hosts[0].name+' 的接入？':'确认同时接入两个工具？'
    const content=repair?`<p>${esc(hosts[0].state.message)}</p>${appLocation(setup)}
      <p>保留工程历史、已有应用和 Antigravity 接入。请在 Codex 中亲自确认安装，并在「设置 → Hooks」核对三项钩子。</p>`:remove?'<p>只移除此工具的文件时光机插件。保留已有历史、项目开关、暂停状态及另一项接入。</p>':
      `<div class="setupList">${hosts.map(({name,state})=>`<div><b>${esc(name)}</b><span>${setupActions[state.action]}　${esc(state.from?state.from+' → ':'')}${esc(state.version)}</span></div>`).join('')}</div>
       <p>${windows?winLocation:'请将「文件时光机.app」保留在「应用程序」文件夹。'}</p>
       <p>同一目录共享本机历史和记录开关。已开启的项目会继续记录。Antigravity 仅支持挂载一个目录的项目。</p>
       <p>请在 Codex「设置 → Hooks」中审核 3 项钩子。<br>在 Antigravity「自定义 → 已安装」中核对 4 项钩子。</p>`
    modal(`<h2>${esc(title)}</h2>${content}
      <div class="disconnectActions"><button id="keepHost">取消</button><button id="confirmSetup" class="primary">${repair?'备份并修复':remove?'确认解除':'确认接入'}</button></div>`)
    dialog.addEventListener('close',()=>resolve(accepted),{once:true})
    $('keepHost').onclick=()=>dialog.close()
    $('confirmSetup').onclick=()=>{accepted=true;dialog.close()}
    $('keepHost').focus()
  })
}

async function applySetup(setup,hosts,operation){
  const panel=$('setup'), remove=operation==='disconnect'
  const repair=hosts[0].id==='codex'&&operation==='repair'
  if(panel.inert || ((repair||remove||hosts.length>1)&&!await confirmSetup(hosts,setup,remove)))return
  panel.inert=$('refreshHome').disabled=true
  let result=setup
  const errors=[]
  try{
    for(const host of hosts){
      note('正在核对 '+host.name+'…')
      try{
        result=await call('setup',{confirmed:{host:host.id,state:host.state,operation:operation||host.state.action}})
      }catch(e){
        errors.push({id:host.id,message:host.name+' · '+(e.message||String(e))})
      }
    }
    if(errors.length)result=await call('setup_status')
    const pending=result.hosts.find(h=>hosts.some(t=>t.id===h.id)&&(h.state.action==='connect'||h.state.can_connect))
    renderConnections(result,errors[0]?.id||pending?.id)
    if(errors.length){
      $('connectIssue').textContent=errors.map(e=>e.message).join('　')
      warn('部分操作未完成。请核对上方提示。')
    }else if(remove)note('已解除接入。重启对应客户端后，先前的连接会关闭。')
    else if(pending)note('请在 Codex 中确认安装，返回此窗口会自动检查。')
    else if(hosts.every(t=>result.hosts.some(h=>t.id===h.id&&h.state.action==='ready')))
      note('插件已注册。请在相应工具内核对钩子，再通过文件改动验证保存。')
    else note('请展开相应工具，核对接入状态。')
  }catch(e){warn(e)}
  finally{panel.inert=$('refreshHome').disabled=false}
}

function renderConnections(setup,openId) {
  const {hosts,error}=setup
  const panel=$('setup')
  const expanded=openId?'host-'+openId:panel.querySelector('.host[open]')?.id
  const showGuide=panel.querySelector('.host[open] .hookGuide[open]')?.closest('.host').id
  const both=hosts.length===2&&hosts.every(h=>['install','upgrade'].includes(h.state.action))
  panel.innerHTML=`<div class="line"><h2>开发工具</h2><div class="hostActions">
    <button id="manageCleanup" aria-haspopup="dialog">卸载与清理…</button>
    <button id="checkConnection">检查连接</button>
    ${both?'<button class="primary" id="connectBoth">同时接入两项</button>':''}</div></div>
    <p id="connectIssue" role="alert">${esc(error)}</p>${hosts.map(h=>connectionRow(h,setup)).join('')}`
  if(expanded&&$(expanded))$(expanded).open=true
  if(showGuide&&$(showGuide)?.querySelector('.hookGuide'))$(showGuide).querySelector('.hookGuide').open=true
  $('manageCleanup').onclick=()=>openCleanup()
  $('checkConnection').onclick=checkConnection
  if(both)$('connectBoth').onclick=()=>applySetup(setup,hosts)
  for(const host of hosts){
    const row=$('host-'+host.id)
    row.ontoggle=()=>{ if(row.open)for(const item of panel.querySelectorAll('.host'))if(item!==row)item.open=false }
    row.querySelector('[data-close]').onclick=()=>{row.open=false;row.querySelector('summary').focus()}
    for(const btn of row.querySelectorAll('[data-operation]'))btn.onclick=()=>applySetup(setup,[host],btn.dataset.operation)
  }
}
async function checkConnection(){
  const panel=$('setup'), check=$('checkConnection'), root=$('projects'), view=root.firstChild
  const expanded=root.querySelector('details[open]')
  if(!$('storage').hidden||(!check&&!expanded)||check?.disabled||$('dialog').open||panel.inert||$('library').hidden||$('library').inert)return
  if(check)check.disabled=true
  try{
    const fresh=expanded?await call('home'):null
    const result=fresh?fresh.setup:await call('setup_status')
    if($('library').hidden||check!==$('checkConnection')||view!==root.firstChild||panel.inert||$('dialog').open)return
    if(fresh){
      const titles=new Map((fresh.projects||[]).flatMap(p=>(p.rounds||[]).map(r=>[p.id+':'+r.id,r.name])))
      root.querySelectorAll('.historyRound').forEach(row=>{
        const name=titles.get(row.dataset.key)
        if(name)row.querySelector('span').textContent=name
      })
    }
    if(!result)return
    const pending=result.hosts.some(h=>h.state.action==='connect'||h.state.can_connect)
    const confirmed=panel.querySelector('#host-codex [data-operation=connect]')&&result.hosts.some(h=>h.id==='codex'&&h.state.action==='ready')
    renderConnections(result)
    note(confirmed?'Codex 已注册。请在「设置 → Hooks」中核对三项钩子。':pending?'还在等待 Codex 确认安装，请展开 Codex。':'已核对两项接入，时间来自本机最近一次回执。')
  }catch(e){warn(e)}
  finally{if(check)check.disabled=false}
}
window.addEventListener('focus',checkConnection)
function renderHome({projects,error,setup,browse=false}){
  browsing=browse
  finderMode=true
  ++revision
  book=null
  drafts.clear()
  document.querySelector('main').hidden=true
  $('trace').hidden=$('compare').hidden=true
  $('library').hidden=false
  $('homeNav').hidden=browse
  $('storage').hidden=true
  $('homePanel').hidden=false
  $('homePage').setAttribute('aria-pressed','true')
  $('storagePage').setAttribute('aria-pressed','false')
  $('heading').textContent='文件时光机'
  $('project').textContent=browse?'本机　›　只读浏览':'本机　›　连接与历史'
  $('project').title=''
  if(browse)$('setup').textContent='只读浏览　·　选择工程只会打开历史，不会绑定聊天或开启记录。'
  else renderConnections(setup)
  const available=(projects||[]).filter(p=>!p.error)
  $('totals').textContent=available.length+' 个工程　·　'+available.reduce((n,p)=>n+p.rounds.length,0)+' 轮'
  $('projects').innerHTML=(projects||[]).map((p,i)=>p.error
    ? `<p>记录 ${esc(p.id.slice(0,8))}　·　${esc(p.error)}</p>`
    : `<details><summary><span>${icon('folder')}</span><div><b>${esc(p.name||base(p.source))}</b>
        <small class="projectTools">${[...new Set(p.rounds.map(r=>hostLabel(r.tool)).filter(Boolean))].join(' · ')}</small>
        <small>${esc(p.source)}</small></div><small>${esc(date(p.time))}</small><strong>${p.rounds.length} 轮</strong></summary>
        <button class="allRounds" data-store="${i}">查看项目线索　→</button>
        ${p.rounds.map((r,j)=>`<button class="historyRound" data-key="${esc(p.id+':'+r.id)}" data-store="${i}" data-row="${j}">
          <em>${num(j)}</em><span>${esc(r.name)}</span><small>${hostLabel(r.tool)}　${r.time?esc(when(r.time)):''}</small>${icon('arrow')}</button>`).reverse().join('')}
      </details>`).join('') || `<p>${esc(error||'还没有本机记录。在项目右栏开启自动记录，或打开已有的外置记录。')}</p>`
  $('projects').onclick=async e=>{
    const button=e.target.closest('[data-store]')
    if(!button)return
    const project=projects[button.dataset.store]
    $('library').inert=true
    note('正在校验历史记录…')
    try{await load(await call('project',{id:project.id,round:project.rounds[button.dataset.row]?.id}))}
    catch(error){warn(error)}
    finally{$('library').inert=false}
  }
  note('展开工程选择轮次　·　记录保存在本机')
  if(!browse && setup.review)openCleanup(setup.review)
}
async function returnHome(){
  if(drafts.size&&!confirm('返回「连接与历史」将清除此窗口的说明草稿。继续吗？'))return
  try{renderHome(await call('home'))}catch(e){warn(e)}
}
$('chooseStore').onclick=openHistory
$('refreshHome').onclick=returnHome
