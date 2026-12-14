'use strict'
const $ = id => document.getElementById(id)
const esc = text => String(text??'').replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const num = n => String(n+1).padStart(2,'0')
const base = path => path?.split('/').pop() || ''
const date = stamp => stamp ? new Date(stamp).toLocaleString(locale,{hour12:false}) : tr('未关联')
const clock=stamp=>stamp ? new Date(stamp).toLocaleTimeString(locale,{hour:'2-digit',minute:'2-digit',hourCycle:'h23'}) : tr('未关联')
const monthDay=stamp=>stamp ? new Date(stamp).toLocaleDateString(locale,{month:'numeric',day:'numeric'}) : ''
const when=stamp=>stamp ? monthDay(stamp)+'　'+clock(stamp) : tr('未关联')
const paint = {新增:'#21764f',修改:'#ad5419',删除:'#bc4837',移动:'#47759c',待核对:'#895698'}
const icons={
  folder:'M2 6h8l2 2h10v12H2z M2 10h20',
  text:'M5 2h9l5 5v15H5z M14 2v6h5M9 12h6m-6 4h5',
  sheet:'M5 2h9l5 5v15H5z M14 2v6h5M8 12h8m-8 5h8m-4-7v9',
  picture:'M3 4h18v16H3z M3 17l6-7 7 8m-2-2 3-3 4 4M16 8h1',
  copy:'M14 5V3H3v12h2M9 9h12v12H9z',
  book:'M2 4q5-1 10 2 5-3 10-2v15q-5-1-10 1-5-2-10-1z M12 6v14',
  arrow:'M4 12h16m-6-6 6 6-6 6'
}
const icon=name=>`<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${icons[name]}"/></svg>`
const chip=s=>paint[s]?`<span class="chip" style="color:${paint[s]}" title="${tr(s)}">${s==='待核对'?'?':en()&&s==='移动'?'→':tr(s)[0]}</span>`:''
const copyLabel=()=>icon('copy')+tr('复制')
const dot = name => paint[name] ? `<i style="background:${paint[name]}"></i>`:''
const note = msg => $('status').textContent = tr('本机只读')+'　·　'+msg
const warn = err => note(messageUI(err))
const stateOf = (c,p) => c && Object.hasOwn(c.states,p) ? c.states[p] : ''
const point = id => book.points.find(p=>p.id===id)
const nameOf = id => book.columns.filter(c=>c.after===id).map(c=>c.name).join(' / ') || tr('未关联检查点')
const key = (i,p) => book.ids[i]?.get(p)
const link = (i,p) => book.links[i]?.get(p)
const pathAt = (k,i) => book.tracks[k]?.cells[i]
let book, index, path, identity, paths=false, compact=false, tab='details'
let size=16,wrap=true
try{
  const saved=JSON.parse(localStorage.getItem('ftm.reading'))
  if(Number.isInteger(saved?.size)&&saved.size>=12&&saved.size<=32)size=saved.size
  wrap=saved?.wrap!==false
}catch{}
function rememberReading(){
  try{localStorage.setItem('ftm.reading',JSON.stringify({size,wrap}))}catch{}
}
let a,b,changePath,paired,changes={},revision=0,selectionChanged=false
const folds=new Set(), filters=new Set(), drafts=new Map()

async function call(op, args={}) {
  const result=await window.__TAURI__.core.invoke('read_book',{request:{op,...args}})
  if(result.error) throw new Error(result.error)
  return result.data
}
function modal(html) {
  $('dialogBody').innerHTML=html
  if(!$('dialog').open)$('dialog').showModal()
}
async function copy(text,button) {
  try {
    await navigator.clipboard.writeText(text)
    if(button) {
      if(!button.dataset.done)button.dataset.label=button.innerHTML
      button.dataset.done='true'
      button.textContent=tr('已复制')
      clearTimeout(button.timer)
      button.timer=setTimeout(()=>{button.innerHTML=button.dataset.label;delete button.dataset.done},1400)
    }
    note(tr('已复制相对路径'))
  } catch { modal(`<h2>${tr('相对路径')}</h2><textarea readonly>${esc(text)}</textarea>`); $('dialogBody').lastChild.select() }
}
function page(trace) {
  if(trace)leaveFocus()
  $('trace').hidden=!trace
  $('compare').hidden=trace
  $('traceTab').ariaPressed=String(trace)
  $('compareTab').ariaPressed=String(!trace)
  $('heading').textContent=trace?tr('项目线索'):tr('内容比较')
}
function tracePage() {
  if(!book) return
  if(!$('compare').hidden && !paired && changePath && a===book.columns[index]?.before && b===book.columns[index]?.after && key(index,changePath)!=null){
    path=changePath
    identity=key(index,path)
    reveal()
  }
  ++revision
  page(true)
  redraw(true)
  note(tr('按轮次查找文件　·　说明草稿仅留在本窗口'))
}
function load(data,keep=false) {
  if(!data) return
  leaveFocus()
  $('library').hidden=true
  document.querySelector('main').hidden=false
  book=data
  book.ids=data.identities.map(m=>new Map(m.map(x=>[x.path,x.key])))
  book.links=data.columns.map(c=>new Map(c.pairs.flatMap(p=>[[p.old,p],[p.new,p]])))
  book.byPath=new Map(book.ids.flatMap(m=>[...m]))
  if(!keep){
    drafts.clear(); filters.clear(); folds.clear(); fileFolds.clear()
    selectionChanged=true
    paths=false; compact=false; tab='details'
    index=data.index??Math.max(0,data.columns.length-1)
    const col=book.columns[index]
    path=data.path||col?.pairs[0]?.new||Object.keys(col?.states||{}).find(p=>stateOf(col,p)!=='未变化')||Object.keys(col?.states||{})[0]
    b=data.points.at(-1)?.id; a=data.first===b?null:data.first
    changes={}; paired=null; changePath=data.path||null
  }
  identity=key(index,path)??book.byPath.get(path)
  projectHeader()
  if(!keep && data.index!=null && book.columns[index]?.after) return openDiff()
  if(!data.columns.length && b) return showCompare()
  tracePage()
}
function projectHeader(){
  $('project').innerHTML=tr('文件时光机')+'　›　<b>'+esc(book.project)+'</b>'
  if(finderMode) {
    const home=document.createElement('button')
    home.textContent=browsing?tr('‹ 本机历史'):tr('‹ 连接与历史')
    home.onclick=returnHome
    $('project').firstChild.replaceWith(home,'　')
  }
  $('project').title=book.project
}
async function openHistory(){
  if($('dialog').open)return
  if(drafts.size && !confirm(tr('打开其他记录将清除本窗口的说明草稿。继续吗？'))) return
  try { await load(await call('choose')) } catch(e) { warn(e) }
}
const brandLinks=()=>`<div class="brand-links">
  <button role="link" data-brand="author" title="${tr('打开作者主页')}">${tr('航道 Tao.S')} <span aria-hidden="true">↗︎</span></button>
  <span aria-hidden="true">·</span>
  <button role="link" data-brand="github" title="${tr('打开项目仓库')}">GitHub <span aria-hidden="true">↗︎</span></button>
</div>`
function renderBrand(){
  const shore=document.querySelector('#filePane .shore')
  shore.querySelector('.brand-links')?.remove()
  shore.insertAdjacentHTML('beforeend',brandLinks())
}
function relabelBook(){
  renderBrand()
  projectHeader()
  if(!$('compare').hidden){relabelComparison();return}
  const edit=$('draft'), caret=edit&&document.activeElement===edit?[edit.selectionStart,edit.selectionEnd]:null
  const top=$('info').scrollTop
  $('heading').textContent=tr('项目线索')
  redraw()
  if(caret&&$('draft')){
    $('draft').focus({preventScroll:true})
    $('draft').setSelectionRange(...caret)
  }
  $('info').scrollTop=top
  note(tr('按轮次查找文件　·　说明草稿仅留在本窗口'))
}
document.addEventListener('click',e=>{
  const button=e.target.closest('button[data-brand]')
  if(button)window.__TAURI__.core.invoke('open_brand',{target:button.dataset.brand}).catch(warn)
})
async function openLegal() {
  try {
    const docs = await call('legal')
    const tabs = [
      ['notice', tr('归属声明')],
      ['license', tr('Apache-2.0 许可')],
      ['brand', tr('品牌政策')],
      ['mpl', tr('MPL-2.0 源码')]
    ]
    const show = key => {
      modal(`<h2>${tr('项目许可与声明')}</h2>
        <div class="legal-tabs" role="tablist">${tabs.map(([k, label]) =>
          `<button role="tab" data-legal="${k}" aria-selected="${k===key}">${esc(label)}</button>`).join('')}</div>
        <pre class="legal-text">${esc(docs[key] || '')}</pre>
        <p class="legal-note">${tr('完整第三方许可原文随安装包内置于 第三方说明.zip，并在仓库 THIRD_PARTY_NOTICES.md 中逐项索引。')}</p>
        <div class="about-actions"><button id="backAbout">${tr('返回关于')}</button></div>`)
      for (const btn of $('dialogBody').querySelectorAll('button[data-legal]')) {
        btn.onclick = () => show(btn.dataset.legal)
      }
      $('backAbout').onclick = () => openAbout()
    }
    show('notice')
  } catch (e) { warn(e) }
}
function openAbout() {
  modal(`<h2>${tr('本机记录与关于')}</h2><p>${tr('源工程只读。说明草稿仅留在当前窗口。')}</p><p>${tr('文件时光机')} 2.3.0-preview.1 · Apache-2.0 · ${tr('品牌标识与签章保留版权')}</p><div class="about-actions"><button class="primary" id="openHistory">${tr('打开已有记录…')}</button><button id="openLegal">${tr('许可与说明')}</button></div>`+brandLinks())
  $('openHistory').onclick=()=>{$('dialog').close();openHistory()}
  $('openLegal').onclick=()=>openLegal()
}
$('more').onclick=openAbout
$('traceTab').onclick=tracePage
$('compareTab').onclick=()=>book&&(selectionChanged&&!$('diff').disabled ? openDiff() : showCompare())
window.addEventListener('DOMContentLoaded',async()=>{
  let loaded=false
  try {
    await syncLanguage()
    startLanguage()
    renderBrand()
    const initial=await call('catalog')
    if(initial.home){
      renderHome(initial)
      if(initial.browse){
        await new Promise(next=>requestAnimationFrame(()=>requestAnimationFrame(next)))
        await call('first_frame',{loaded:!initial.error})
      }
      return
    }
    const rendered=await load(initial)
    if(initial.index==null)return
    const column=initial.columns[initial.index]
    const images=[...$('sheets').querySelectorAll('img')]
    const decoded=await Promise.all(images.map(img=>img.decode().then(()=>true,()=>false)))
    await new Promise(next=>requestAnimationFrame(()=>requestAnimationFrame(next)))
    loaded=initial===book && index===initial.index && (column.after
      ? rendered===true && decoded.every(Boolean) && !$('compare').hidden && a===column.before && b===column.after &&
        (!initial.path || sidePaths.includes(initial.path))
      : !$('trace').hidden)
  }catch(e){ $('trace').hidden=true; $('heading').textContent=tr('无法打开记录'); warn(e) }
  await call('first_frame',{loaded})
})

// All paths remain data. DOM events reference indices, never a path parsed as markup.
function tree(items,group,closed,emit){
  const root={dirs:new Map(),files:[]}
  for(const item of items){
    const parts=item.p.split('/'); parts.pop()
    let node=root
    for(const part of parts){
      if(!node.dirs.has(part)) node.dirs.set(part,{dirs:new Map(),files:[]})
      node=node.dirs.get(part)
    }
    node.files.push(item)
  }
  function walk(node,prefix,lines){
    const children=[...[...node.dirs.keys()].sort().map(d=>({dir:d})),...node.files.sort((x,y)=>x.p.localeCompare(y.p))]
    children.forEach((item,n)=>{
      const last=n===children.length-1
      if(item.dir){
        const full=prefix+item.dir+'/'
        const token=group+':'+full
        emit({...item,token,full,closed:closed.has(token)},lines,last)
        if(!closed.has(token)) walk(node.dirs.get(item.dir),full,[...lines,!last])
      }else emit(item,lines,last)
    })
  }
  walk(root,'',[])
}
function treeLabel(row,lines,last){
  const branches=lines.map(m=>`<u class="${m?'continue':''}"></u>`).join('')
  const glyph=row.dir?'folder':/\.(csv|tsv|xlsx?)$/i.test(row.p)?'sheet':/\.(png|jpe?g|gif|webp|svg|heic|bmp|tiff?)$/i.test(row.p)?'picture':'text'
  return `${branches}<u class="elbow ${last?'last':''}"></u>${row.dir?'<em>'+(row.closed?'›':'⌄')+'</em>':''}${icon(glyph)}<span>${esc(row.dir||base(row.p))}</span>`
}
