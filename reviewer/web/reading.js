'use strict'
// Keep the same document, scroll anchors and image split while the window resizes.
let focusSession
function focused(){
  return document.body.classList.contains('immersive')
}
function focusLayout(on){
  document.body.classList.toggle('immersive',on)
  $('focusReading').ariaPressed=String(on)
  $('focusReading').querySelector('span').textContent=on?tr('切换中…'):tr('专注全屏')
}
function resetFocus(session,error){
  if(session!==focusSession)return
  clearTimeout(session.timer)
  focusSession=null
  focusLayout(false)
  if(error)warn(error)
}
async function leaveFocus(){
  const session=focusSession
  if(!session)return
  resetFocus(session)
  if(session.startedHere){
    try{await call('fullscreen',{enabled:false})}catch(e){warn(e)}
  }
}
// A successful request can still be declined by the window manager during a transition.
async function checkFocus(session){
  if(session!==focusSession)return
  try{
    if(!await call('fullscreen'))resetFocus(session)
  }catch(e){warn(e)}
}
window.addEventListener('resize',()=>{
  const session=focusSession
  if(session?.ready){
    clearTimeout(session.timer)
    session.timer=setTimeout(()=>checkFocus(session),180)
  }
})
$('focusReading').onclick=async()=>{
  if(focused())return leaveFocus()
  const session=focusSession={}
  focusLayout(true)
  const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms))
  try{
    for(let attempt=0;attempt<2;attempt++){
      const already=await call('fullscreen',{enabled:true})
      if(!already)session.startedHere=true
      if(session!==focusSession){
        if(!focusSession&&!already)await call('fullscreen',{enabled:false})
        return
      }
      if(!already)await wait(260)
      if(session!==focusSession)return
      const active=await call('fullscreen')
      if(session!==focusSession)return
      if(active){
        session.ready=true
        $('focusReading').querySelector('span').textContent=tr('退出全屏')
        session.timer=setTimeout(()=>checkFocus(session),1000)
        return
      }
      if(already)break
      if(attempt===0){
        await wait(850)
        if(session!==focusSession)return
      }
    }
    resetFocus(session,tr('系统未进入全屏，请稍后重试。'))
  }catch(e){resetFocus(session,e)}
}
document.addEventListener('keydown',e=>{
  if($('compare').hidden||$('dialog').open)return
  if(e.key==='Escape'&&focused()){e.preventDefault();leaveFocus()}
  if(e.key==='F7'&&!$('differenceNav').hidden){
    e.preventDefault()
    $(e.shiftKey?'prevHunk':'nextHunk').click()
  }
})
function readingTools(text){
  $('reading').hidden=false
  $('differenceNav').hidden=$('textTools').hidden=!text
  $('reading').classList.toggle('pictureTools',!text)
  $('pictureHint').hidden=text
  if(!text){
    const hint=$('pictureHint').querySelector('b')
    hint.textContent=base(sidePaths[1])
    hint.title=sidePaths[1]
  }
}
function changesIn(rows){
  const changes=[]
  for(let n=0;n<rows.length;){
    if(!rows[n].old_mark&&!rows[n].new_mark){n++;continue}
    const h={start:n,old:0,new:0}
    do{
      if(rows[n].old_mark)h.old++
      if(rows[n].new_mark)h.new++
      n++
    }while(n<rows.length&&(rows[n].old_mark||rows[n].new_mark))
    h.end=n
    changes.push(h)
  }
  return changes
}
// Visible logical rows only. Never copy gutters, wrapped line breaks or folded text.
function copyLines(event,rows,side){
  const selection=window.getSelection()
  if(!selection.rangeCount||selection.isCollapsed||!event.clipboardData)return
  const range=selection.getRangeAt(0),pane=event.currentTarget
  if(!pane.contains(range.commonAncestorContainer))return
  const offset=(span,node,n)=>{
    const prefix=document.createRange()
    prefix.selectNodeContents(span)
    prefix.setEnd(node,n)
    return prefix.toString().length
  }
  const parts=[]
  for(const el of pane.children){
    const n=el.dataset.row
    if(n===undefined||!rows[n][side+'_number']||!range.intersectsNode(el))continue
    const span=el.lastChild, raw=rows[n][side+'_text']
    if(!range.intersectsNode(span)&&span.textContent)continue
    const start=span.contains(range.startContainer)?offset(span,range.startContainer,range.startOffset):0
    const end=span.contains(range.endContainer)?offset(span,range.endContainer,range.endOffset):raw.length
    parts.push(raw.slice(start,end))
  }
  event.preventDefault()
  event.clipboardData.setData('text/plain',parts.join(''))
}

function showText({rows}){
  readingTools(true)
  const desk=$('sheets'), hunks=changesIn(rows), extra=new Set()
  let compactView=false, current=-1, entries=[], anchor={row:0,fraction:0}
  let from=0,to=0,measured='',syncedTop=0
  function indexAt(items,within){
    let lo=0,hi=items.length
    while(lo<hi){
      const mid=(lo+hi)>>1
      if(within(items[mid]))lo=mid+1
      else hi=mid
    }
    return lo-1
  }
  const y=new Float64Array(rows.length+1)
  const lineSummary=(i,side)=>tr(i?'新增':'删除')+' '+countUI(rows.filter(r=>r[side+'_mark']).length,' 行','line')
  desk.className='textSheets'
  desk.innerHTML=['old','new'].map((side,i)=>`<section class="paper doc">${version(i?b:a,i?'B':'A')}
    <div class="lines" tabindex="0" aria-label="${i?'B':'A'}${en()?" original":" 原文"}"></div>
    <div class="folio">${lineSummary(i,side)}<em>${book.columns.flatMap((c,n)=>c.after&&c.after===(i?b:a)?[num(n)]:[]).join(' / ')}</em></div></section>`).join('')+'<svg id="curves" aria-hidden="true"></svg>'
  const panes=[...desk.querySelectorAll('.lines')]
  const svg=$('curves')
  function draw(){
    const top=panes[0].scrollTop, height=panes[0].clientHeight, w=svg.clientWidth
    svg.style.top=panes[0].offsetTop+'px'
    svg.style.height=height+'px'
    const paths=[]
    for(let i=indexAt(hunks,h=>y[h.end]<top)+1;i<hunks.length;i++){
      const h=hunks[i],start=y[h.start]-top
      if(start>height)break
      if(y[h.end]<top)continue
      const mid=count=>(start+y[h.start+count]-top)/2
      const l=mid(h.old),r=mid(h.new)
      paths.push(`<path class="${current===i?'active':''}" d="M0 ${l} C${w/2} ${l} ${w/2} ${r} ${w} ${r}"/>`)
    }
    svg.innerHTML=paths.join('')
  }
  function locate(n){
    const old=hunks[current],next=hunks[n]
    if(n!==current){
      for(const p of panes){
        if(old)p.querySelector(`[data-row="${old.start}"]`)?.classList.remove('here')
        if(next)p.querySelector(`[data-row="${next.start}"]`)?.classList.add('here')
      }
      current=n
    }
    const value=hunks.length?`${n+1} / ${hunks.length}`:tr('无差异')
    if($('where').textContent!==value)$('where').textContent=value
    $('prevHunk').disabled=n<=0
    $('nextHunk').disabled=n>=hunks.length-1
  }
  function position(top){
    const row=entries[indexAt(entries,entry=>y[entry.start]<=top)]
    if(!row)return {row:0,fraction:0}
    return {row:row.start,fraction:(top-y[row.start])/(y[row.end]-y[row.start])}
  }
  function scroll(top){
    panes[0].scrollTop=panes[1].scrollTop=top
    syncedTop=panes[0].scrollTop
    anchor=position(syncedTop)
    draw()
  }
  function visit(n){
    if(!hunks[n])return
    const at=indexAt(entries,e=>e.start<=hunks[n].start)
    if(nearEdge(at))measure(at,false)
    locate(n)
    scroll(Math.max(0,y[hunks[n].start]-panes[0].clientHeight*.22))
  }
  $('prevHunk').onclick=()=>visit(current-1)
  $('nextHunk').onclick=()=>visit(current+1)

  // Long articles keep a window of paired rows in the DOM. Only the offscreen
  // scrollbar extent uses estimates. Navigation and connectors use measured rows.
  function nearEdge(at){
    return (from>0&&at<from+12)||(to<entries.length&&at>=to-48)
  }
  function measure(at,reset){
    const pad=parseFloat(getComputedStyle(panes[0]).paddingTop)
    const step=Math.round(size*1.72)
    const cols=Math.max(1,Math.floor((panes[0].clientWidth-88)/(.61*size)))
    const long=entries.length>300
    from=long?Math.max(0,at-56):0
    to=long?Math.min(at+112,entries.length):entries.length
    const visible=entries.slice(from,to)
    if(reset){
      for(const e of entries){
        e.height=e.fold?36:step*(wrap?Math.max(1,Math.ceil(e.length/cols)):1)
      }
    }
    const space='<div aria-hidden="true" class="marginRows"></div>'
    const pages=panes.map((pane,i)=>{
      const side=i?'new':'old'
      const body=visible.map(({start,end,fold})=>{
        if(fold)return `<button class="expandLines" data-from="${start}">${en()?'Show '+countUI(end-start,'','line'):'展开 '+(end-start)+' 行原文'}</button>`
        const r=rows[start],number=r[side+'_number'],mark=r[side+'_mark']
        return `<div data-row="${start}" class="lineOfCode ${mark?(i?'add':'remove'):number?'':'gap'}${hunks[current]?.start===start?' here':''}"><i>${number??''}</i><b>${mark}</b><span>${sourceLine(r,side)}</span></div>`
      }).join('')
      pane.innerHTML=!body?`<p class="empty">${tr('空文件')}</p>`:long?space+body+space:body
      return Array.from(pane.children)
    })
    // Batch geometry reads before stretching the shorter row on each page.
    const stretch=[]
    visible.forEach((entry,i)=>{
      const [l,r]=pages.map(page=>page[i+(long?1:0)])
      const left=l.offsetHeight,right=r.offsetHeight
      entry.height=Math.max(left,right)
      if(left!==right)stretch.push([left<right?l:r,entry.height])
    })
    for(const [el,height] of stretch)el.style.height=height+'px'
    let top=pad
    for(const e of entries){
      y[e.start]=top
      if(e.fold)y.fill(top,e.start,e.end)
      top+=e.height
    }
    y[rows.length]=top
    if(long)for(const pane of panes){
      pane.firstChild.style.height=y[entries[from].start]-pad+'px'
      pane.lastChild.style.height=top-y[entries[to-1].end]+'px'
    }
  }
  function layout(){
    if(!desk.clientWidth||!svg.isConnected)return
    const width=desk.clientWidth
    const key=`${width}-${size}-${wrap}`
    if(measured===key){draw();return}
    measured=key
    desk.style.setProperty('--reading-size',size+'px')
    desk.style.setProperty('--row-height',Math.round(size*1.72)+'px')
    desk.style.setProperty('--gutter-digits',String(rows.length).length)
    desk.classList.toggle('unwrapped',!wrap)
    $('wrap').ariaPressed=String(wrap)
    const {row,fraction}=anchor
    measure(indexAt(entries,e=>e.start<=row),true)
    scroll(y[row]+fraction*(y[row+1]-y[row])||0)
  }
  function render(){
    entries=[]
    let cursor=0
    function until(end,fold=false){
      if(fold&&!extra.has(cursor)&&cursor<end){
        entries.push({start:cursor,end,fold:true})
        cursor=end
      }else while(cursor<end){
        const r=rows[cursor],length=Math.max(r.old_text.length,r.new_text.length)
        entries.push({start:cursor,end:cursor+1,length})
        cursor++
      }
    }
    if(compactView){
      for(const h of hunks){
        until(h.start-3,true)
        until(Math.min(rows.length,h.end+3))
      }
    }
    until(rows.length,compactView)
    $('onlyChanges').ariaPressed=String(compactView)
    $('onlyChanges').disabled=!hunks.length
    measured=''
    layout()
  }
  panes.forEach((el,i)=>{
    el.oncopy=e=>copyLines(e,rows,i?'new':'old')
    el.onclick=e=>{
      const fold=e.target.closest('.expandLines')
      if(!fold)return
      extra.add(+fold.dataset.from)
      render()
      el.focus({preventScroll:true})
    }
    el.onscroll=()=>{
      // A delayed echo of our last alignment must not undo newer input on the other page.
      if(el.scrollTop===syncedTop)return
      syncedTop=el.scrollTop
      panes[1-i].scrollTop=syncedTop
      anchor=position(syncedTop)
      const at=indexAt(entries,e=>e.start<=anchor.row)
      if(nearEdge(at)){
        const bottom=el.scrollTop+el.clientHeight>=el.scrollHeight-1
        const {row,fraction}=anchor
        measure(at,false)
        scroll(bottom?el.scrollHeight:y[row]+fraction*(y[row+1]-y[row]))
      }
      const target=el.scrollTop+el.clientHeight*.25
      let n=indexAt(hunks,h=>y[h.start]<=target)
      if(n===-1&&hunks.length&&y[hunks[0].start]<el.scrollTop+el.clientHeight)n=0
      locate(n)
      draw()
    }
  })
  $('onlyChanges').onclick=()=>{
    compactView=!compactView
    extra.clear()
    render()
    if(compactView&&current<=0)scroll(0)
    else visit(Math.max(0,current))
  }
  $('wrap').onclick=()=>{
    wrap=!wrap
    rememberReading()
    layout()
  }
  render()
  locate(hunks.length&&y[hunks[0].start]<panes[0].clientHeight?0:-1)
  draw()
  resizeDesk=layout
  relabelSheets=()=>{
    panes.forEach((pane,i)=>{
      pane.setAttribute('aria-label',(i?'B':'A')+(en()?' original':' 原文'))
      pane.previousElementSibling.outerHTML=version(i?b:a,i?'B':'A')
      pane.nextElementSibling.firstChild.data=lineSummary(i,i?'new':'old')
    })
    render()
    locate(current)
  }
}
