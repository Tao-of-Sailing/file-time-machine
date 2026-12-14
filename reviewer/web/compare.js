'use strict'
const fileFolds=new Set()
let contentLimits={}
let end='B',cursor=0,drag=null,split=50,sidePaths=[],frame=0
const title=id=>id?nameOf(id):tr('初始记录前')
function version(id,letter){
  const rounds=book.columns.flatMap((c,i)=>id&&c.after===id?[num(i)]:[])
  const source=[...new Set(book.columns.filter(c=>id&&c.after===id).map(c=>hostLabel(c.tool)).filter(Boolean))].join(' / ')
  const label=rounds.length?roundUI(rounds.join(en()?', ':'、')):id?tr('未关联检查点'):tr('无前序')
  return `<div class="version"><b>${letter}</b><div><small title="${id?date(point(id).time):''}">${label}${source?' · '+source:''}${id?'　·　'+when(point(id).time):''}</small><strong title="${esc(title(id))}">${esc(title(id))}</strong></div></div>`
}
function clearSheets(){
  resizeDesk=relabelSheets=()=>{}
  $('reading').hidden=true
  $('sheets').classList.remove('images')
  $('sheets').replaceChildren()
  for(const id of ['wrap','prevHunk','nextHunk','onlyChanges'])$(id).onclick=null
}
function blank(text){
  clearSheets()
  $('sheets').innerHTML=`<div class="paper empty">${esc(text)}</div>`
}
async function showCompare(){
  selectionChanged=false
  const token=++revision
  page(false)
  $('files').replaceChildren()
  $('filePath').hidden=true
  $('heading').textContent=tr('内容比较')
  clearSheets()
  if(!b){$('track').replaceChildren();blank(tr('没有可比较的检查点'));return}
  cursor=book.points.findIndex(p=>p.id===(end==='A'?a:b))
  renderRail(true)
  try{
    let prepared
    if(!paired){
      const include_unchanged=a===book.columns[index]?.before&&b===book.columns[index]?.after
      prepared=await call('comparison',{a,b,path:changePath,include_unchanged})
      if(token!==revision)return
      changes=prepared.changes
      contentLimits=prepared.content_limits||{}
      changePath=prepared.path
    }
    return await renderDiff(prepared)
  }catch(e){if(token===revision){blank(messageUI(e));note(tr('请核对所选检查点和历史来源'))}}
}
function fileList(){
  const files=$('files'),pos=files.scrollTop
  if(paired){
    files.innerHTML=`<h3>${paired.kind==='candidate'?tr('核对候选'):tr('移动前后')}</h3>${sidePaths.map((p,i)=>`<div class="line">${i?'B':'A'} · ${tr('相对路径')}<button>${tr('复制')}</button></div><code>${esc(p)}</code>`).join('')}
      <button id="swap">${tr('交换 A / B')}</button><button id="allFiles">${tr('查看全部变更')}</button>
      ${paired.kind==='candidate'&&!browsing?`<button class="primary" id="confirm" disabled>${tr('确认是同一文件')}</button>`:''}`
    files.querySelectorAll('.line button').forEach((el,i)=>el.onclick=()=>copy(sidePaths[i],el))
    $('swap').onclick=()=>{[a,b]=[b,a];showCompare()}
    $('allFiles').onclick=()=>{paired=null;showCompare()}
    if($('confirm'))$('confirm').onclick=async()=>{
      const token=revision
      $('confirm').disabled=true
      try{
        const updated=await call('confirm',{index,old:paired.old,new:paired.new})
        if(token!==revision)return
        paired=null
        load(updated,true);note(tr('已确认关联，原始增删记录保留'))
      }catch(e){warn(e);if($('confirm'))$('confirm').disabled=false}
    }
    return
  }
  const items=Object.keys(changes).map(p=>({p}))
  const list=[]
  if(!fileFolds.has('root'))tree(items,'compare',fileFolds,(r,lines,last)=>list.push({...r,label:treeLabel(r,lines,last)}))
  const count=Object.values(changes).filter(s=>s!=='未变化').length
  files.innerHTML=`<h3>${a?tr('本轮变更'):tr('初始记录')} <em>${a?count:items.length}</em></h3>
    <button id="rootFolder" aria-expanded="${!fileFolds.has('root')}">${fileFolds.has('root')?'›':'⌄'} ${icon('folder')}${tr('根目录')}</button>`+list.map(r=>
    `<button class="tree" title="${esc(r.p||r.full)}" aria-pressed="${!!r.p&&r.p===changePath}">${r.label}${r.p?chip(changes[r.p]):''}</button>`).join('')
  $('filePath').hidden=!changePath
  $('filePath').innerHTML=`<div class="line">${tr('相对路径')}<button aria-label="${tr('复制相对路径')}" title="${tr('复制相对路径')}">${icon('copy')}</button></div><code>${esc(changePath)}</code>`
  $('filePath').querySelector('button').onclick=e=>copy(changePath,e.currentTarget)
  const toggle=id=>{fileFolds.has(id)?fileFolds.delete(id):fileFolds.add(id);fileList()}
  $('rootFolder').onclick=()=>toggle('root')
  files.querySelectorAll('.tree').forEach((el,i)=>{
    const r=list[i]
    el.onclick=()=>{
      if(r.token)return toggle(r.token)
      changePath=r.p;renderDiff()
      files.querySelector('[aria-pressed=true]')?.focus({preventScroll:true})
    }
    if(r.p)el.oncontextmenu=e=>{
      e.preventDefault()
      modal(`<h2>${tr('相对路径')}</h2><code>${esc(r.p)}</code><button id="copyPath">${tr('复制相对路径')}</button>`)
      $('copyPath').onclick=()=>copy(r.p,$('copyPath'))
    }
  })
  files.scrollTop=pos
}
function diffHeading(right){
  const state=paired?({candidate:'待核对',confirmed:'移动并修改',exact:'移动'})[paired.kind]:changes[changePath]
  const kind=paired?.kind==='confirmed'?'移动':state
  $('heading').innerHTML=`<span title="${esc(right)}">${esc(base(right))}</span><small style="color:${paint[kind]||'inherit'}">${dot(kind)}${esc(tr(state))}</small>`
  note(!a?tr('初始记录只表示首次留存，不代表创建时间'):paired?tr('对照不同路径的原始内容'):right)
  return state
}
function relabelComparison(){
  if($('reading').hidden){showCompare();return}
  fileList()
  if($('confirm'))$('confirm').disabled=false
  diffHeading(sidePaths[1])
  renderRail()
  relabelSheets()
  if(focused())$('focusReading').querySelector('span').textContent=tr('退出全屏')
}
async function renderDiff(prepared){
  const token=++revision
  const reverse=paired&&a===book.columns[index].after
  sidePaths=paired?[paired.old,paired.new]:[changePath,changePath]
  if(reverse)sidePaths.reverse()
  fileList()
  if(!paired&&!changePath){blank(tr('所选检查点之间没有差异'));note(tr('没有变更'));return true}
  const [left,right]=sidePaths
  const state=diffHeading(right)
  clearSheets()
  try {
    if(!paired&&Object.hasOwn(contentLimits,right)){
      $('sheets').innerHTML=`<div class="paper empty"><div class="missingText">
        <h3>${tr('缺少原文，无法比较')}</h3><p>${esc(messageUI(contentLimits[right]))}</p>
        ${state==='删除'?`<small>${tr('如需查找更早的副本，请在应用首页打开「存储管理 → 已删除文件」。')}</small>`:''}
      </div></div>`
      return true
    }
    if(prepared?.diff_error)throw new Error(prepared.diff_error)
    const result=prepared?prepared.diff:await call('diff',{a,b,left,right})
    if(token!==revision)return
    if(result.images)showImages(result)
    else showText(result)
    if($('confirm'))$('confirm').disabled=false
    return true
  } catch(e){if(token===revision)blank(messageUI(e))}
}
// Leave the source untouched. Only mark an isolated differing token on aligned replacements.
function sourceLine(r,side){
  const line=s=>r[s+'_text'].replace(/\r?\n$|\r$/,'')
  const text=line(side)
  if(!r.old_mark||!r.new_mark||text.length>2048)return esc(text)
  const other=line(side==='old'?'new':'old')
  const tokens=s=>s.split(/([\w:.%-]+)/)
  const a=tokens(text), b=tokens(other)
  if(a.length!==b.length||a.length<3)return esc(text)
  const n=a.findIndex((s,i)=>s!==b[i])
  if(n<1||n%2!==1||a.slice(n+1).join('')!==b.slice(n+1).join(''))return esc(text)
  return a.map((s,i)=>i===n?'<mark>'+esc(s)+'</mark>':esc(s)).join('')
}
let resizeDesk=()=>{}, relabelSheets=()=>{}
new ResizeObserver(()=>resizeDesk()).observe($('sheets'))
function showImages({images,absent}){
  readingTools(false)
  const desk=$('sheets')
  desk.className='images'
  const image=(src,i)=>src?`<img alt="${en()?'Version '+(i?'B':'A'):(i?'B':'A')+' 版本'}" src="${src}">`:(absent[i]?tr('该版本无此文件'):tr('无法解码为 PNG'))
  desk.innerHTML=`<div class="originals">${images.map((s,i)=>`<section class="paper doc">${version(i?b:a,i?'B':'A')}<div class="picture">${image(s,i)}</div></section>`).join('')}</div>
  <section class="paper doc"><h3>${tr('分界对照')}</h3><div id="stage">${images.every(Boolean)?
    `<div id="blend">${image(images[1],1)}${image(images[0],0)}<div id="cut"><b>‹　›</b></div>
    <input id="slider" type="range" min="0" max="100" aria-label="${tr('A 与 B 的分界百分比')}"><output></output></div>`:tr('需要两侧均有可读 PNG 图像')}</div></section>`
  const blend=$('blend'), stage=$('stage'), slider=$('slider')
  desk.querySelectorAll('img').forEach(img=>{
    img.onerror=()=>{img.replaceWith(tr('PNG 解码失败'));stage.textContent=tr('无法对照，PNG 解码失败')}
  })
  $('pictureHint').querySelector('span').hidden=!blend
  relabelSheets=()=>showImages({images,absent})
  if(!blend)return
  function set(x){
    split=Math.max(0,Math.min(100,Math.round(x)))
    blend.style.setProperty('--cut',split+'%')
    blend.style.setProperty('--cutX',blend.getBoundingClientRect().width*split/100+'px')
    slider.value=split
    blend.querySelector('output').textContent=split+'%'
  }
  function fit(){
    const imgs=[...blend.querySelectorAll('img')]
    const w=Math.max(...imgs.map(img=>img.naturalWidth)),h=Math.max(...imgs.map(img=>img.naturalHeight))
    if(!w||!h)return
    const scale=Math.min(stage.clientWidth/w,stage.clientHeight/h)
    blend.style.width=w*scale+'px';blend.style.height=h*scale+'px'
    imgs.forEach(img=>{img.style.width=img.naturalWidth*scale+'px';img.style.height=img.naturalHeight*scale+'px'})
    set(split)
  }
  desk.querySelectorAll('img').forEach(img=>{
    img.onload=fit
  })
  resizeDesk=fit
  fit()
  slider.oninput=()=>set(+slider.value)
  const dragCut=e=>set((e.clientX-blend.getBoundingClientRect().left)*100/blend.clientWidth)
  blend.onpointerdown=e=>{e.preventDefault();blend.setPointerCapture(e.pointerId);slider.focus();dragCut(e)}
  blend.onpointermove=e=>{if(blend.hasPointerCapture(e.pointerId))dragCut(e)}
}
function selectEnd(value){
  end=value
  cursor=Math.max(0,book.points.findIndex(p=>p.id===(end==='A'?a:b)))
  renderRail(true)
}
$('ends').firstChild.onclick=()=>selectEnd('A')
$('ends').lastChild.onclick=()=>selectEnd('B')
$('versions').onclick=()=>modal(`<h2>${tr('版本详情')}</h2>`+[a,b].map((id,i)=>`<p>${i?'B':'A'}　${esc(title(id))}</p><small>${id?date(point(id).time)+' · '+tr(point(id).source):tr('无前序')}</small>`).join(''))
function renderRail(reveal=false){
  const track=$('track'),points=book.points
  const ai=points.findIndex(p=>p.id===a),bi=points.findIndex(p=>p.id===b)
  const left=Math.min(ai,bi),right=Math.max(ai,bi)
  $('ends').firstChild.ariaPressed=String(end==='A')
  $('ends').lastChild.ariaPressed=String(end==='B')
  fitRail()
  track.innerHTML=points.map((p,i)=>{
    const labels=(i===ai?'A':'')+(i===bi?'B':'')
    return `<button tabindex="-1" data-i="${i}" class="node ${i===cursor?'cursor':''} ${i>=left&&i<right?'range':''} ${labels?'chosen':''}" title="${esc(nameOf(p.id))} · ${date(p.time)}">
      <div>${[...labels].map(l=>`<b data-end="${l}" class="${l===end?'on':''}">${l}</b>`).join('')}</div>
      <span><em>${num(i)}</em> ${esc(nameOf(p.id))}</span></button>`
  }).join('')
  if(reveal)revealEndpoint()
}
function commitCursor(){
  const id=book.points[cursor]?.id
  if(!id)return
  if(end==='A')a=id;else b=id
  paired=null;showCompare()
}
const track=$('track'),rail=$('rail')
function revealEndpoint(){
  const target=track.children[cursor]
  if(!target||!rail.clientWidth||drag!==null)return
  const other=track.querySelector('.chosen:not(.cursor)')
  let left=target.offsetLeft,right=left+target.offsetWidth
  if(other && Math.abs(other.offsetLeft-left)+target.offsetWidth<=rail.clientWidth){
    left=Math.min(left,other.offsetLeft)
    right=Math.max(right,other.offsetLeft+other.offsetWidth)
  }
  rail.scrollLeft=Math.max(right-rail.clientWidth,Math.min(left,rail.scrollLeft))
}
function fitRail(){
  if(!book||!rail.clientWidth)return
  const count=Math.max(1,Math.floor(rail.clientWidth/140))
  track.style.minWidth=book.points.length*rail.clientWidth/count+'px'
}
new ResizeObserver(()=>{fitRail();revealEndpoint()}).observe(rail)
function dragTo(x){
  const r=track.getBoundingClientRect()
  cursor=Math.max(0,Math.min(book.points.length-1,Math.floor((x-r.left)*book.points.length/r.width)))
  track.querySelector('.cursor')?.classList.remove('cursor')
  const node=track.children[cursor]
  node?.classList.add('cursor')
  const handle=track.querySelector('[data-end="'+end+'"]')
  if(handle&&node)node.firstElementChild.append(handle)
}
track.onpointerdown=e=>{
  if(e.button!==0||!book.points.length)return
  const handle=e.target.closest('[data-end]')
  if(handle)end=handle.dataset.end
  track.setPointerCapture(e.pointerId);track.focus({preventScroll:true})
  renderRail()
  drag=e.clientX;dragTo(drag)
  function tick(){
    if(drag===null)return
    const r=rail.getBoundingClientRect()
    if(drag<r.left+16||drag>r.right-16){
      rail.scrollLeft+=drag<r.left+16?-7:7
      dragTo(drag)
    }
    frame=requestAnimationFrame(tick)
  }
  tick()
}
track.onpointermove=e=>{if(drag!==null){drag=e.clientX;dragTo(drag)}}
function cancelDrag(){cancelAnimationFrame(frame);drag=null}
track.onpointerup=e=>{if(drag!==null){cancelDrag();dragTo(e.clientX);commitCursor()}}
track.onpointercancel=()=>{cancelDrag();selectEnd(end)}
track.onkeydown=e=>{
  if(e.key==='Escape'){cancelDrag();selectEnd(end);return}
  if(['Enter',' '].includes(e.key)){e.preventDefault();commitCursor();return}
  if(!['ArrowLeft','ArrowRight'].includes(e.key))return
  e.preventDefault()
  cursor=Math.max(0,Math.min(book.points.length-1,cursor+(e.key==='ArrowLeft'?-1:1)))
  renderRail(true)
}
document.addEventListener('keydown',e=>{
  if((e.metaKey||e.ctrlKey)&&e.key==='c'&&!$('compare').hidden&&!window.getSelection().toString()&&changePath&&!paired){
    e.preventDefault();copy(changePath)
  }
})
