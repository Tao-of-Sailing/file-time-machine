'use strict'
let rows=[],visible=[],previewToken=0
const selected = r=>r.p && (paths?r.p===path:r.k===identity)
function cell(row,i){
  const p=paths?row.p:pathAt(row.k,i)
  if(!p) return {}
  const state=stateOf(book.columns[i],p), pair=link(i,p)
  if(!pair) return {state,p}
  if(pair.kind==='candidate') return {state:'待核对',p}
  return {state:'移动',p,label:paths?(pair.old===p?'移出':'移入'):'移动'}
}
function reveal(){
  const names=paths?book.paths.filter(p=>p===path||book.ids.some(map=>identity!=null&&map.get(p)===identity)):[book.tracks[identity]?.label]
  for(const p of names){
    if(!p) continue
    const active=paths?book.current.includes(p):book.tracks[identity].current
    const id=(paths?'paths':'files')+':'+(active?'current':'history')
    folds.delete(id)
    let full=''
    for(const part of p.split('/').slice(0,-1)){
      full+=part+'/'
      folds.delete(id+':'+full)
    }
  }
}
function jump(i,p,k){
  if(!book.columns[i])return
  selectionChanged=true
  index=i
  path=p
  identity=k??key(i,p)??book.byPath.get(p)
  reveal()
  redraw(true)
}
function chooseRound(i){
  jump(i,paths?path:(pathAt(identity,i)??book.tracks[identity]?.label),paths?undefined:identity)
}
function setMode(next){
  if(next===paths)return
  paths=next
  if(paths) folds.delete('paths:history')
  reveal(); redraw(true)
}
$('modes').firstChild.onclick=()=>setMode(true)
$('modes').lastChild.onclick=()=>setMode(false)
$('fold').onclick=()=>{compact=!compact;redraw(true)}
for(const name of ['全部',...Object.keys(paint)]){
  const button=document.createElement('button')
  button.dataset.filter=name
  button.innerHTML=dot(name)+tr(name)
  button.onclick=()=>{
    if(name==='全部')filters.clear()
    else if(filters.has(name))filters.delete(name)
    else filters.add(name)
    redraw(true)
  }
  $('filters').append(button)
}
function counts(c,brief=false) {
  if(!c.after)return tr('未关联检查点')
  if(c.missing.length)return tr('历史来源不可用')
  if(!c.before)return tr('初始记录')+' '+countUI(c.counts['初始记录'],' 个文件','file')
  return ['新增','修改','删除'].filter(s=>!brief||c.counts[s]).map(s=>
    `<span style="color:${brief?paint[s]:'inherit'}">${dot(s)}${tr(s)} <b>${c.counts[s]}</b></span>`).join('')||tr('未变化')
}
function roundList(cols){
  const today=new Date(),yesterday=new Date()
  yesterday.setDate(today.getDate()-1)
  let previous=''
  $('roundList').innerHTML=cols.map((_,n)=>{
    const i=cols.length-n-1,c=cols[i],stamp=point(c.after)?.time
    const d=stamp?new Date(stamp):null,day=d?.toDateString()||tr('未关联')
    const relative=day===today.toDateString()?tr('今天'):day===yesterday.toDateString()?tr('昨天'):''
    const label=relative?`${relative} <em>${monthDay(stamp)}</em>`:d?d.toLocaleDateString(locale):day
    const group=day!==previous?`<div class="day">${label}</div>`:''
    previous=day
    const flag=({interrupted:tr('已中断'),external:tr('来源未知'),overlap:tr('归属待确认'),incomplete:tr('未完成')})[c.status]||''
    return group+`<button data-i="${i}" aria-pressed="${index===i}" title="${esc(c.name)} · ${date(stamp)}"><b>${num(i)}</b><div><strong>${esc(c.name)}</strong><small>${clock(stamp)}　${flag}</small><small>${counts(c,true)}</small></div></button>`
  }).join('')
}
function currentRound(){ return $('roundList').querySelector('[aria-pressed=true]') }
$('roundList').onclick=e=>{
  const button=e.target.closest('button')
  if(!button)return
  chooseRound(+button.dataset.i)
  currentRound()?.focus({preventScroll:true})
}
function shortTitle(name){
  const chars=[...name]
  return chars.length>6 ? chars.slice(0,2).join('')+'…'+chars.slice(-3).join('') : name
}
function redraw(scroll=false){
  const cols=book.columns
  $('trace').classList.toggle('compact',compact)
  $('side').hidden=!tab
  $('fold').textContent=compact?'›':'‹'
  $('fold').setAttribute('aria-expanded',String(!compact))
  $('fold').setAttribute('aria-label',compact?tr('展开工作轮次'):tr('收起工作轮次'))
  $('fold').title=compact?tr('展开工作轮次'):tr('收起工作轮次')
  Array.from($('modes').children).forEach((b,i)=>b.ariaPressed=String(paths===(i===0)))
  for(const button of $('filters').children){
    const name=button.dataset.filter
    button.innerHTML=dot(name)+tr(name)
    button.ariaPressed=String(name==='全部'?!filters.size:filters.has(name))
  }
  roundList(cols)
  const files=paths?book.paths.map(p=>({p,current:book.current.includes(p)})):book.tracks.map((t,k)=>({p:t.label,k,current:t.current}))
  visible=files.filter(r=>!filters.size||cols.some((_,i)=>filters.has(cell(r,i).state)))
  rows=[]
  for(const current of [true,false]){
    const items=visible.filter(item=>item.current===current)
    if(!items.length) continue
    const token=(paths?'paths':'files')+':'+(current?'current':'history')
    rows.push({section:current?tr('现存文件'):paths?tr('历史路径'):tr('历史文件'),token,count:items.length,closed:folds.has(token)})
    const labels=new Map()
    for(const item of items)labels.set(item.p,(labels.get(item.p)||0)+1)
    if(!folds.has(token)) tree(items,token,folds,(r,lines,last)=>{
      let label=treeLabel(r,lines,last)
      if(labels.get(r.p)>1){
        const span=Object.keys(book.tracks[r.k].cells)
        label+=`<small class="period">${num(+span[0])}–${num(+span.at(-1))}</small>`
      }
      rows.push({...r,label})
    })
  }
  const grid=$('grid')
  grid.style.setProperty('--cols',Math.max(1,cols.length))
  const head=cols.map((c,i)=>`<button data-col="${i}" class="${index===i?'col':''}" title="${esc(c.name)} · ${date(point(c.after)?.time)}"><strong>${num(i)}</strong><small aria-label="${esc(c.name)}">${esc(shortTitle(c.name))}</small></button>`).join('')
  grid.innerHTML=`<div class="gridline top"><b class="sticky">${tr('相对路径')}</b>${head}</div>`+rows.map((r,n)=>{
    const cells=r.p?cols.map((_,i)=>{
      const {state:s,label,p}=cell(r,i)
      const plain=!s||s==='未变化'
      const text=!s?'·':s==='未变化'?'—':s==='初始记录'?tr('初始'):tr(label||s)
      const active=selected(r)&&i===index
      return `<button tabindex="-1" data-col="${i}" title="${esc(p||r.p)} · ${tr(s||tr('未记录'))}" class="${index===i?'col':''} ${active?'active':''} ${plain?'plain':''}"><span style="color:${paint[s]||'inherit'}">${dot(s)}${text}</span></button>`
    }).join(''):''
    return `<div data-row="${n}" class="gridline ${r.section?'group':r.dir?'folder':'file'} ${selected(r)?'chosen':''} ${r.current===false?'past':''}">
      <button tabindex="-1" class="sticky tree" title="${esc(r.p||r.full||r.section)}">${r.section?(r.closed?'› ':'⌄ ')+r.section+' <small>'+r.count+'</small>':r.label}</button>${cells}</div>`
  }).join('')+(rows.length?'':`<p class="empty">${tr('没有符合条件的文件')}</p>`)
  renderLocations()
  renderSide()
  fitColumns()
  if(scroll) {
    currentRound()?.scrollIntoView({block:'nearest'})
    revealColumn()
    const row=grid.querySelector('.chosen'),box=$('scroll')
    if(row)box.scrollTop=Math.max(row.offsetTop+row.offsetHeight-box.clientHeight,Math.min(box.scrollTop,row.offsetTop-grid.firstChild.offsetHeight))
  }
  drawLinks()
}
function range(){
  const box=$('scroll'), titles=[...$('grid').querySelectorAll('.top button')]
  const vis=titles.filter(el=>el.offsetLeft+el.offsetWidth>box.scrollLeft+$('grid').querySelector('.sticky').offsetWidth+1&&el.offsetLeft<box.scrollLeft+box.clientWidth-1)
  $('range').textContent=vis.length&&en()?`Rounds ${num(+vis[0].dataset.col)}–${num(+vis.at(-1).dataset.col)} of ${titles.length}`:vis.length?`第 ${num(+vis[0].dataset.col)} – ${num(+vis.at(-1).dataset.col)} 轮　/　共 ${titles.length} 轮`:tr('暂无轮次')
}
$('scroll').onscroll=range
function drawLinks(){
  const grid=$('grid')
  if(!book||!grid.offsetWidth||!grid.firstChild)return
  grid.querySelector('.links')?.remove()
  range()
  const track=book.tracks[identity]
  if(!track)return
  const moved=new Set(Object.values(track.cells)).size>1
  if(!paths&&!moved)return
  const lines=[]
  const at=(p,i)=>{
    const n=rows.findIndex(r=>paths?r.p===p:r.k===identity)
    const row=grid.children[n+1],el=row?.children[i+1]
    return n<0||!el?null:[el.offsetLeft,row.offsetTop+row.offsetHeight/2,el.offsetWidth]
  }
  for(const [num,p] of Object.entries(track.cells)){
    const i=+num, pair=link(i,p), dest=at(p,i)
    if(!dest)continue
    const [x,y,w]=dest, prev=track.cells[i-1]
    if(prev && (!paths||prev===p)){
      const start=at(prev,i-1)
      if(start)lines.push(`<path class="stay" d="M${x-w/2+25} ${y} H${x+w/2-25}"/>`)
    }
    if(!paths||!pair||pair.kind==='candidate'||pair.new!==p)continue
    const old=at(pair.old,i)
    if(!old)continue
    const ox=x+w-21, side=x+w-6, oy=old[1]
    lines.push(`<g data-i="${i}" data-y="${(oy+y)/2}" data-up="${oy>y}"><path d="M${ox} ${oy} H${side} V${y} H${ox} m5 -4 -5 4 5 4"/><circle cx="${ox}" cy="${oy}" r="3"/><path class="hit" d="M${ox} ${oy} H${side} V${y} H${ox}"/></g>`)
  }
  grid.insertAdjacentHTML('beforeend',`<svg class="links" width="${grid.offsetWidth}" height="${grid.offsetHeight}">${lines.join('')}</svg>`)
}
function revealColumn(){
  const box=$('scroll'),grid=$('grid'),el=grid.querySelector('.top .col')
  if(!el||!box.clientWidth)return
  const left=el.offsetLeft-grid.querySelector('.sticky').offsetWidth
  box.scrollLeft=Math.max(el.offsetLeft+el.offsetWidth-box.clientWidth,Math.min(left,box.scrollLeft))
}
function fitColumns(){
  const box=$('scroll'),grid=$('grid')
  if(!book||!box.clientWidth||!grid.firstChild)return
  const available=box.clientWidth-grid.querySelector('.sticky').offsetWidth
  const capacity=Math.min(Math.max(1,book.columns.length),Math.max(1,Math.floor(available/(paths?96:87))))
  grid.style.width=(box.clientWidth+Math.max(0,book.columns.length-capacity)*available/capacity)+'px'
}
new ResizeObserver(()=>{fitColumns();revealColumn();drawLinks()}).observe($('scroll'))
new ResizeObserver(drawLinks).observe($('grid'))
$('grid').onclick=e=>{
  const g=e.target.closest('g')
  if(g){
    const i=+g.dataset.i, pair=link(i,pathAt(identity,i))
    const old=(e.clientY-$('grid').getBoundingClientRect().top>+g.dataset.y)===(g.dataset.up==='true')
    return jump(i,old?pair.old:pair.new)
  }
  const b=e.target.closest('button')
  if(!b)return
  const r=rows[b.parentNode.dataset.row], i=+(b.dataset.col??index)
  if(!r)return chooseRound(i)
  if(r.token){folds.has(r.token)?folds.delete(r.token):folds.add(r.token);return redraw()}
  if(!tab)tab='details'
  jump(i,paths?r.p:pathAt(r.k,i)??r.p,r.k)
  $('grid').focus({preventScroll:true})
}
$('grid').onkeydown=e=>{
  const files=rows.filter(r=>r.p), n=files.findIndex(selected)
  if(e.target!==$('grid'))return
  if(e.key==='Enter')return $('diff').click()
  if(!e.key.startsWith('Arrow'))return
  e.preventDefault()
  if(['ArrowLeft','ArrowRight'].includes(e.key))return chooseRound(index+(e.key==='ArrowRight'?1:-1))
  const r=files[n+(e.key==='ArrowDown'?1:-1)]
  if(r)jump(index,paths?r.p:pathAt(r.k,index)??r.p,r.k)
}
$('roundList').onkeydown=e=>{
  if(!['ArrowUp','ArrowDown'].includes(e.key))return
  const i=+e.target.dataset.i+(e.key==='ArrowDown'?-1:1)
  e.preventDefault();$('roundList').querySelector('[data-i="'+i+'"]')?.click()
}
function renderLocations(){
  const cells=book.tracks[identity]?.cells||{}
  const segments=Object.keys(cells).filter(i=>cells[i-1]!==cells[i])
  $('locations').hidden=paths||segments.length<2
  $('locations').innerHTML=`<b>${tr('文件位置')}</b>`+segments.map(i=>`<button data-i="${i}" title="${esc(cells[i])}">${num(+i)}　${esc(cells[i].split('/').slice(0,-1).join('/')||tr('根目录'))}</button>`).join('<span>→</span>')
  $('locations').querySelectorAll('button').forEach(b=>b.onclick=()=>jump(+b.dataset.i,cells[b.dataset.i]))
}

let titleRevision=0
async function syncTitles(){
  if(!book?.columns.some(c=>c.round_id)||$('dialog').open)return
  const active=book, n=++titleRevision
  try{
    const names=await call('titles')
    if(n!==titleRevision||active!==book||$('dialog').open)return
    let changed=false
    for(const c of book.columns){
      const custom=Object.hasOwn(names,c.round_id)?names[c.round_id]:''
      if(c.round_id&&custom!==c.manual_title){
        c.manual_title=custom
        c.name=custom||c.suggested_title
        changed=true
      }
    }
    if(!changed)return
    if(!$('trace').hidden)redraw()
    else{
      $('sheets').querySelectorAll('.version strong').forEach((el,i)=>{
        el.title=el.textContent=title(i?b:a)
      })
      renderRail()
    }
  }catch(e){if(active===book)warn(e)}
}
window.addEventListener('focus',syncTitles)
function editTitle(c){
  const active=book, previous=c.manual_title
  modal(`<h2>${en()?`Rename round ${num(index)}`:`编辑第 ${num(index)} 轮标题`}</h2>
    <form id="titleForm">
      <input id="titleInput" required aria-label="${tr('轮次标题')}" autocomplete="off">
      <small>${tr('最多 40 个字，两个客户端和书页共用。')}</small>
      <p role="alert" id="titleError"></p>
      <div class="line"><button id="titleAuto" type="button" ${previous?'':'hidden'}>${tr('恢复自动标题')}</button>
      <button class="primary" type="submit">${tr('保存标题')}</button></div>
    </form>`)
  const field=$('titleInput'),form=$('titleForm'),error=$('titleError')
  field.value=c.name
  field.focus()
  field.select()
  async function save(name){
    if(active!==book||form.inert)return
    form.inert=true
    ++titleRevision
    try{
      const result=await call('rename',{round_id:c.round_id,previous,name})
      if(active!==book)return
      c.manual_title=result.manual_title
      c.name=c.manual_title||c.suggested_title
      if(form.isConnected)$('dialog').close()
      redraw()
      note(name?tr('轮次标题已更新'):tr('已恢复自动标题'))
    }catch(e){error.textContent=messageUI(e)}
    finally{form.inert=false}
  }
  form.onsubmit=e=>{
    e.preventDefault()
    const name=field.value.trim()
    if(!name||[...name].length>40){error.textContent=tr('请输入 1–40 个字。');return}
    save(name)
  }
  $('titleAuto').onclick=()=>save('')
  $('dialog').addEventListener('close',syncTitles,{once:true})
}
function renderSide(){
  const c=book.columns[index], info=$('info'), token=++previewToken
  const recorded=paths||key(index,path)===identity
  const pair=recorded&&link(index,path), state=recorded?stateOf(c,path):''
  const track=book.tracks[identity]?.cells||{}
  for(const id of ['details','preview']) $(id).ariaPressed=String(tab===id)
  $('diff').disabled=!state||!!c?.missing.length
  $('diff').innerHTML=icon('book')+(pair?.kind==='candidate'?tr('对比两份内容'):pair?tr('查看移动前后'):tr('查看内容差异'))+icon('arrow')
  if(!tab)return
  info.scrollTop=0
  if(!c){info.textContent=tr('尚无工作轮次');return}
  if(tab==='preview'){
    const deleted=state==='删除', id=deleted?c.before:c.after
    info.innerHTML=`<h2>${esc(base(path)||tr('文件预览'))}</h2><p>${deleted?tr('本轮已删除 · 上一检查点内容'):roundUI(num(index))+(en()?' · Saved content':' · 本轮内容')}</p>
      <small>${esc(nameOf(id))}　${date(point(id)?.time)}</small><div id="content"></div>`
    const content=$('content')
    if(c.missing.includes(id)){content.textContent=tr('历史来源不可用');return}
    if(!state){content.textContent=tr('该检查点未记录此文件');return}
    content.textContent=tr('正在读取…')
    call('preview',{b:id,path}).then(v=>{
      if(token!==previewToken)return
      content.textContent=v.text??''
      if(v.image){
        const img=new Image()
        img.alt=tr('图片预览');img.src=v.image
        img.onerror=()=>content.textContent=tr('图像解码失败')
        content.append(img)
      }else if(!v.text)content.textContent=tr('空文件')
    }).catch(e=>content.textContent=messageUI(e))
    return
  }
  const pt=point(c.after), draft=drafts.get(index)??c.note
  const count=c.pairs.filter(p=>p.kind!=='candidate').length, pending=c.pairs.length-count
  let label=tr(state)||tr('该检查点未记录此文件')
  if(pair)label=pair.kind==='candidate'?tr('待核对 · 同名文稿内容相似'):(pair.old===path?tr('移出'):tr('移入'))+(pair.kind==='exact'?tr(' · 内容一致，唯一匹配'):tr(' · 已人工确认'))
  if(path&&!visible.some(selected))label+=tr(' · 筛选范围外')
  if(c.missing.length)label+=tr(' · 历史来源不可用')
  const events=Object.entries(track).filter(([i,p])=>stateOf(book.columns[i],p)!=='未变化').reverse()
  const kind=pair?(pair.kind==='candidate'?'待核对':'移动'):state
  const roundNumber=`<em>${num(index)}</em>`
  const heading=en()?`${tr('本轮信息')} ${roundNumber}`:`${roundNumber} ${tr('本轮信息')}`
  info.innerHTML=`<div class="meta">${heading}${c.tool?' · '+hostLabel(c.tool):''}${c.round_id&&!browsing?`<button id="editTitle">${tr('改名')}</button>`:''}</div><h2>${esc(c.name)}</h2>
    <small title="${date(pt?.time)}">${pt?tr(pt.source)+'　·　'+when(pt.time):tr('未关联检查点')}</small>
    <div class="counts">${counts(c)}</div>
    ${c.pairs.length?`<div class="counts">${dot('移动')}${tr('移动')} ${count}　${dot('待核对')}${tr('待核对')} ${pending}</div>`:''}
    ${c.background&&c.background!==c.name&&c.background!==c.note?`<details class="background"><summary>${tr('任务背景')}</summary><p>${esc(c.background)}</p></details>`:''}
    <div class="line"><label for="draft">${tr('轮次说明')}</label><small id="counter"></small></div>
    <textarea id="draft" rows="2" placeholder="${tr('填写本窗口草稿')}"></textarea>
    <hr><h3>${tr('当前文件')}</h3><div class="line">${tr('相对路径')}<button id="copy" ${path?'':'disabled'}>${copyLabel()}</button></div>
    <code>${esc(path||tr('未选文件'))}</code><p>${chip(kind)}${!en()&&!pair&&paint[kind]?'本轮':''}${label}</p>
    ${pair?['old','new'].map((side,i)=>`<button class="location" data-side="${side}"><small>${pair.kind==='candidate'?[tr('删除项'),tr('新增项')][i]:[tr('原路径'),tr('新路径')][i]}</small><code>${esc(pair[side])}</code></button>`).join(''):''}
    ${events.length?`<hr><h3>${tr('文件履历')}</h3>`+events.map(([i,p])=>{
      const move=link(+i,p),col=book.columns[i],s=move?(move.kind==='candidate'?'待核对':'移动'):stateOf(col,p)
      return `<button class="event" data-i="${i}" aria-current="${+i===index}" title="${esc(p)} · ${esc(col.name)}"><i style="background:${paint[s]||'var(--muted)'}"></i><em>${num(+i)}</em><strong>${tr(s)}</strong><small>${when(point(col.after)?.time)}</small>›</button>`
    }).join(''):''}`
  info.querySelectorAll('.location').forEach(b=>b.onclick=()=>jump(index,pair[b.dataset.side]))
  info.querySelectorAll('.event').forEach(b=>b.onclick=()=>jump(+b.dataset.i,track[b.dataset.i]))
  $('copy').onclick=()=>copy(path,$('copy'))
  if($('editTitle'))$('editTitle').onclick=info.querySelector('h2').ondblclick=()=>editTitle(c)
  const field=$('draft')
  field.value=draft
  field.oninput=e=>{
    if(e?.isComposing)return
    field.value=[...field.value].slice(0,200).join('')
    if(field.value===c.note)drafts.delete(index);else drafts.set(index,field.value)
    $('counter').textContent=(drafts.has(index)?tr('本窗草稿　'):'')+[...field.value].length+'/200'
    fitDraft()
  }
  field.oncompositionend=()=>field.oninput()
  field.oninput()
}
function fitDraft(){
  const field=$('draft')
  if(field){field.style.height='auto'; field.style.height=field.scrollHeight+4+'px'}
}
new ResizeObserver(fitDraft).observe($('side'))
for(const name of ['preview','details']) $(name).onclick=()=>{ tab=tab===name?null:name;redraw(true) }
function resizeText(delta){
  size=Math.max(12,Math.min(32,size+delta))
  $('size').textContent=$('fontSize').textContent=size
  $('minus').disabled=$('smaller').disabled=size===12
  $('plus').disabled=$('larger').disabled=size===32
  $('side').style.fontSize=size+'px'
  fitDraft()
  if(delta){
    rememberReading()
    if(!$('compare').hidden)resizeDesk()
  }
}
resizeText(0)
$('minus').onclick=$('smaller').onclick=()=>resizeText(-1)
$('plus').onclick=$('larger').onclick=()=>resizeText(1)
$('size').onclick=$('fontSize').onclick=()=>resizeText(16-size)
$('diff').onclick=openDiff
function openDiff(){
  const c=book.columns[index]
  if(!c?.after||(!paths&&key(index,path)!==identity))return
  a=c.before;b=c.after
  changePath=stateOf(c,path)?path:null
  paired=link(index,path)
  return showCompare()
}
