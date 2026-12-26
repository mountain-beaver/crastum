<script lang="ts">
 import {onDestroy,tick} from 'svelte'
 import type {Snippet} from 'svelte'
 import type {StageModel} from '../visuals/wheel.svelte'
 import Icon from '../../../lib/icons/Icon.svelte'
 import {num} from '../talk/tutor'
 import Harbour from './Harbour.svelte'
 import {paintHarbour} from './harbour'
 import {t} from '../../../lib/i18n'
 import {router} from '../../../lib/router/router.svelte'
 import {measureWidth} from '../../../lib/ui/measure-width'
 let {talk,expanded=$bindable(false),onask,asklabel,onattach,status,onenter}:{talk:StageModel;expanded?:boolean;onask:(m:string)=>void;asklabel?:string;onattach?:()=>void;status?:Snippet;onenter?:()=>void}=$props()
 const uid=$props.id()
 let expandBtn=$state<HTMLButtonElement>()
 let root=$state<HTMLDivElement>()
 let mode=$state<'ride'|'circle'>('ride')
 let stage=$state<SVGSVGElement>(),width=$state(700),center=$state(false)
 const label=(v:number)=>Math.abs(+num(v).replace('−','-').replace(',','.')-v)<1e-8?'=':'≈'
 const a=$derived(talk.live?.at??0)
 const spec=$derived(talk.live?.spec)
 const x=$derived(talk.board?.point?.[0]??0),y=$derived(talk.board?.point?.[1]??0)
 const ride=$derived(mode==='ride' && !center)
 const cosine=$derived(!ride)
 const W=$derived(Math.max(488,Math.min(1040,width*300/(expanded?415:268))))
 const X=$derived(W<590?287:W<710?292:328)
 const R=$derived(W-25)
 const gx=(n:number)=>X+n*(R-X)/360
 const gy=(h:number)=>138-103*h
 const px=$derived(149+103*x),py=$derived(gy(y))
 const points=$derived.by(()=>{const arr:number[][]=[];for(let i=0;i<=360;i+=3)arr.push([i,talk.facts(i).y]);return arr})
 const trace=$derived(points.map(([n,h],i)=>(i?'L':'M')+gx(n)+' '+gy(h)).join(' '))
 const ref=$derived(talk.marks.find(m=>m.role==='start'))
 const pair=$derived(spec?.target!=null&&spec.target!==spec.start&&spec.lens!=='wave')
 const tiny=$derived(width<530)
 const fs=$derived(Math.max(12,Math.min(23,13*W/Math.max(260,width))))
 const stops=[0,90,180,270,360]
 // The still picture under the scene; while the window changes its size the old one is stretched.
 let backdrop=$state<HTMLCanvasElement>()
 $effect(()=>{
  if(!backdrop||!width)return
  const canvas=backdrop,o={width:W,graph:X,ride,shown:expanded?canvas.clientWidth||width:width}
  let drop=()=>{}
  const wait=setTimeout(()=>drop=paintHarbour(canvas,o),canvas.dataset.painted===(ride?'ride':'circle')?120:0)
  return ()=>{clearTimeout(wait);drop()}
 })
 let drag=$state(false)
 let chart=false

 function coords(e:PointerEvent){
   const b=stage!.getBoundingClientRect()
   return {x:(e.clientX-b.left)*W/b.width,y:(e.clientY-b.top)*300/b.height}
 }
 function down(e:PointerEvent){
   const u=coords(e)
   chart=u.x>X-5
   if(!chart&&Math.abs(Math.hypot(u.y-138,u.x-149)-103)>37)return
   stage?.setPointerCapture(e.pointerId); drag=true; move(e)
 }
 function move(e:PointerEvent){
   if(!drag)return
   const u=coords(e)
   let n=chart?Math.max(0,Math.min(360,(u.x-X)/(R-X)*360)):(Math.atan2(138-u.y,u.x-149)*180/Math.PI+360)%360
   n=Math.round(n)
   for(const v of [...stops,...talk.marks.map(m=>m.angle)]) if(Math.abs(n-v)<2)n=v
   talk.move(n,false)
 }
 function up(){if(drag){drag=false;talk.move(a)}}
 function play(){if(talk.playing)talk.stop();else if(pair)talk.replay();else talk.turn()}
 function select(m:'ride'|'circle'){mode=m;center=false}
 function enter(e:KeyboardEvent){if(e.key!=='Enter'||!onenter)return;e.preventDefault();onenter()}
 /** An empty field keeps the angle; the field always shows the angle the wheel stands at. */
 function commit(field:HTMLInputElement){if(field.value!=='')talk.move(Number(field.value));field.value=String(talk.live?.at)}
 // Enter in the number field only sets the angle: checking is Check, or Enter on the slider.
 function typed(e:KeyboardEvent){if(e.key!=='Enter')return;e.preventDefault();commit(e.currentTarget as HTMLInputElement)}
 function collapse(){
  if(!expanded)return
  expanded=false
  void tick().then(()=>{if(expandBtn?.isConnected)expandBtn.focus({preventScroll:true})})
 }
 $effect(()=>{if(spec?.lens==='projection'||spec?.lens==='compare')center=true})
 /** The expanded lab hides the page: Tab goes round inside it. */
 function keepInside(e:KeyboardEvent){
  const all=[...(root?.querySelectorAll<HTMLElement>('button:not(:disabled),input:not(:disabled),[tabindex="0"]')??[])].filter(n=>n.getClientRects().length>0)
  const at=all.indexOf(document.activeElement as HTMLElement)
  if(!all.length||(at>=0&&(e.shiftKey?at>0:at<all.length-1)))return
  e.preventDefault()
  all[e.shiftKey?all.length-1:0].focus()
 }
 // Settings open over the page, and the expanded lab would cover them.
 $effect(()=>{if(router.settings!==null)expanded=false})
 // Capture on the window: Escape closes the lab before the page behind reacts to it.
 $effect(()=>{
  if(!expanded)return
  const onkey=(e:KeyboardEvent)=>{
   if(e.key==='Tab')return keepInside(e)
   if(e.key!=='Escape')return
   e.preventDefault()
   e.stopPropagation()
   collapse()
  }
  window.addEventListener('keydown',onkey,true)
  return ()=>window.removeEventListener('keydown',onkey,true)
 })
 onDestroy(()=>{expanded=false})
</script>
<div class="stage" class:expanded class:narrow={width<560} bind:this={root} role={expanded?'dialog':undefined} aria-modal={expanded?'true':undefined} aria-label={expanded?t('lesson.studio.stage.lab'):undefined}>
 <div class="topline">
  <div class="switcher">
   <button aria-pressed={ride} onclick={()=>select('ride')}><Icon name="orbit"/>{t('lesson.studio.stage.wheel')}</button>
   <button aria-pressed={!ride} onclick={()=>select('circle')}><Icon name="compass"/>{t('lesson.studio.stage.circle')}</button>
  </div>
  <div class="reading" data-testid="scene-readout">{t('lesson.studio.stage.reading',{angle:a})} <span>{label(y)}</span> <b>{num(y)}</b></div>
  {#if onattach}<button class="attach" aria-label={t('lesson.scene.attach')} data-testid="scene-attach" onclick={onattach}><Icon name="paperclip"/></button>{/if}
  <button class="expand" bind:this={expandBtn} aria-label={t(expanded?'lesson.studio.stage.collapse':'lesson.studio.stage.expand')} onclick={()=>expanded=!expanded}><Icon name={expanded?'minimize-2':'maximize-2'}/></button>
 </div>
 <div class="art" use:measureWidth={w=>width=w}>
 <canvas class="backdrop" bind:this={backdrop} aria-hidden="true"></canvas>
 <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
 <svg class="canvas" bind:this={stage} data-testid="scene-canvas" role="img" aria-label={t('lesson.studio.stage.label',{angle:a,value:num(y)})} viewBox="0 0 {W} 300" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
  <defs>
   <linearGradient id="{uid}-fade"><stop stop-color="var(--night)" stop-opacity="0"/><stop offset="1" stop-color="var(--night)"/></linearGradient>
   <linearGradient id="{uid}-fill" x2="0" y2="1"><stop stop-color="var(--sea)" stop-opacity=".24"/><stop offset=".50" stop-color="var(--sea)" stop-opacity=".05"/><stop offset="1" stop-color="var(--sea)" stop-opacity=".18"/></linearGradient>
   <clipPath id="{uid}-clip"><rect x={X} width={gx(a)-X+.1} height="300"/></clipPath>
  </defs>
  {#if ride}
   <Harbour angle={a}/>
   <rect x={X-80} width="85" height="300" fill="url(#{uid}-fade)"/>
  {:else}
   <circle cx="149" cy="138" r="103" fill="var(--dusk)" fill-opacity=".52" stroke="var(--airstream)" stroke-width="1.8"/>
   <path d="M149 22V255" stroke="var(--steel)"/>
   {#each Array(36) as _,i}
    <path d="M252 138h{(i%9===0)?7:3}" transform="rotate({-10*i} 149 138)" stroke="var(--graph)"/>
   {/each}
   {#if a>0 && a<360}
    <path d="M149 138h29 A29 29 0 {a>180?1:0} 0 {149+29*x} {138-29*y} Z" fill="var(--sun)" fill-opacity=".28" stroke="var(--sun)" stroke-width="1.4"/>
   {/if}
   <path d="M149 138L{px} {py}" stroke="var(--glass)" stroke-width="2.3"/>
   {#if cosine}<path d="M149 138H{px}" stroke="var(--rose)" stroke-width="5"/>{/if}
   <path d="M{px} 138V{py}" stroke="var(--sea)" stroke-width="4"/>
   {#if ref && pair}
    <path d="M{149+103*ref.x} {gy(ref.y)}H{X-10}" stroke="var(--graph)" stroke-dasharray="3 4"/>
    <circle cx={149+103*ref.x} cy={gy(ref.y)} r="5.5" stroke="var(--glass)" fill="var(--night)" stroke-width="2"/>
   {/if}
   <text x="149" y="280" text-anchor="middle" fill={cosine?'var(--edge)':'var(--glass)'} font-size={fs}>{cosine?t('lesson.studio.stage.cos',{angle:a,rel:label(x),value:num(x)}):t('lesson.studio.stage.radius')}</text>
  {/if}
  <path d="M{ride?6:23} 138H{X-23}" stroke="var(--glass)" stroke-dasharray="4 5" stroke-width="1.2" opacity=".8"/>
  <circle cx="149" cy="138" r="3.5" fill="var(--cream)"/>
  {#each [-1,0,1] as h}
   <line x1={X} x2={R} y1={gy(h)} y2={gy(h)} stroke={h===0?'var(--graph)':'var(--steel)'} opacity=".7"/>
   <text x={X-9} y={gy(h)+fs*.34} font-size={fs} text-anchor="end" fill="var(--glass)">{h===-1?'−1':h}</text>
  {/each}
  {#each stops as n}
   <line x1={gx(n)} x2={gx(n)} y1="35" y2="241" stroke="var(--graph)" opacity={n===0?.73:.28} stroke-dasharray={n===0?'none':'3 5'}/>
   {#if !tiny||n%180===0}<text x={gx(n)} y="269" font-size={fs} fill="var(--graph)" text-anchor={n===360?'end':'middle'}>{n}°</text>{/if}
  {/each}
  <path d={trace+' L'+R+' 138 H'+X+'Z'} fill="url(#{uid}-fill)" clip-path="url(#{uid}-clip)"/>
  <path d={trace} stroke="var(--wave)" stroke-width="2.35" fill="none" opacity=".48"/>
  <path d={trace} stroke="var(--sea)" stroke-width="3.5" stroke-linecap="round" fill="none" clip-path="url(#{uid}-clip)"/>
  <path d="M{px} {py}H{gx(a)}V138" fill="none" stroke="var(--sea)" stroke-width="1.65" stroke-dasharray="5 4"/>
  <g transform="translate({px} {py})">
   <circle r="19" fill="var(--sun)" opacity=".18"/><circle r="12" fill="var(--sun)" opacity=".26"/>
   <circle r="6.8" fill="var(--sun)" stroke="var(--cream)" stroke-width="2.2"/>
   {#if ride}
    <path d="M0 5V8M-10 11L0 6 10 11V19Q10 24 6 24H-6Q-10 24 -10 19Z" fill="var(--rose)" stroke="var(--cream)" stroke-width="1.8"/>
    <rect x="-7" y="12" width="14" height="7" rx="1" fill="var(--cream)"/><path d="M0 11V20" stroke="var(--rose)" stroke-width="2"/>
   {/if}
  </g>
  <circle cx={gx(a)} cy={py} r="12" fill="var(--sea)" opacity=".22"/>
  <circle cx={gx(a)} cy={py} r="5.5" fill="var(--sea)" stroke="var(--night)" stroke-width="2"/>
   <circle class="touch" cx="149" cy="138" r="103" stroke="transparent" stroke-width="53" fill="none" pointer-events="stroke"/>
  <rect class="touch" x={X} width={R-X} height="270" fill="transparent"/>
 </svg>
 </div>
 <div class="playbar">
  <button class="play" data-testid="scene-play" aria-label={t(talk.playing?'lesson.studio.stage.pause':pair?'lesson.studio.stage.playPair':'lesson.studio.stage.playTurn')} onclick={play}><Icon name={talk.playing?'pause':'play'} size={17} strokeWidth={2.2}/></button>
  <button aria-label={t('lesson.studio.stage.rewind')} class="rewind" onclick={()=>talk.move(pair?spec?.start??0:0)}><Icon name="rotate-ccw"/></button>
  <input type="range" data-testid="scene-slider" min="0" max="360" step="1" aria-label={t('lesson.studio.stage.slider')} aria-valuetext={`${t('lesson.studio.stage.reading',{angle:a})} ${label(y)} ${num(y)}`} value={a} style:--pct={a/3.6+'%'} oninput={e=>talk.move(+e.currentTarget.value,false)} onchange={()=>talk.move(a)} onkeydown={enter} />
  <label><input aria-label={t('lesson.studio.stage.number')} type="number" min="0" max="360" value={a} onchange={e=>commit(e.currentTarget)} onkeydown={typed}/>°</label>
  {#if pair}<button class="jump" onclick={()=>talk.travel(a===spec?.target?spec?.start??0:spec?.target??0)}>{a===spec?.target?spec?.start:spec?.target}° <Icon name="arrow-right"/></button>{/if}
 </div>
 {#if status}<div class="status">{@render status()}</div>{/if}
 {#if expanded}
  <div class="shortcuts">{#each [0,30,90,150,180,210,270,360] as n}<button onclick={()=>talk.travel(n)}>{n}°</button>{/each}</div>
  <button class="ask" onclick={()=>{expanded=false;onask(t('lesson.studio.pick.here'))}}>{asklabel??t('lesson.studio.stage.explain',{angle:a})} <Icon name="arrow-up"/></button>
 {/if}
</div>
<style>
.stage{background:var(--night);color:var(--glass);border-radius:16px;border:1px solid var(--stroke);overflow:hidden;margin:16px 0;}
.topline,.switcher,.playbar,.shortcuts{display:flex;align-items:center;gap:12px}
.topline{padding:12px 14px 0}
.stage button{border:0;background:transparent;cursor:pointer;display:flex;align-items:center;gap:6px;color:var(--glass);padding:7px 9px;border-radius:7px;font-size:12px;transition:background-color var(--dur-fast) var(--ease-out),color var(--dur-fast) var(--ease-out),transform var(--dur-fast) var(--ease-out)}
.stage button:active{transform:scale(0.98)}
.stage button[aria-pressed=true]{background:var(--dusk)}
@media(hover:hover){.stage button:hover{background:var(--dusk)}}
.switcher{background:var(--port);border-radius:8px;gap:2px;padding:3px}
.reading{margin-left:auto;white-space:nowrap;font:13px var(--font-mono)}
.reading span{color:var(--graph)}.reading b{color:var(--wave);font-weight:500;display:inline-block;min-width:49px}
.art{position:relative;width:100%;margin:auto}
.backdrop{position:absolute;inset:0;width:100%;height:100%}
.canvas{position:relative;display:block;width:100%;height:auto;cursor:grab;touch-action:pan-y;user-select:none}
.canvas:active{cursor:grabbing}
.playbar{background:var(--port);padding:10px 16px}
/* The scene is a night in both themes, so what stands on it takes the colours of the night. */
.status{--text:var(--glass);--text-muted:var(--cable);--success:var(--sea);--danger:var(--rose);--control-border:var(--steel);--control-border-strong:var(--spoke);--hover:var(--hill);padding:4px 8px 4px 16px;color:var(--cable);font-size:11.5px;border-top:1px solid var(--dusk)}
.touch{touch-action:none}
.stage button.play{border-radius:50%;background:var(--edge);color:var(--night);padding:9px}
.playbar input[type=range]{appearance:none;flex:1;min-width:25px;height:26px;margin:0;cursor:ew-resize;background:linear-gradient(to right,var(--edge) var(--pct),var(--steel) var(--pct)) center/100% 4px no-repeat}
input::-webkit-slider-thumb{appearance:none;width:14px;height:14px;border-radius:50%;background:var(--cream)}
input::-moz-range-thumb{width:14px;height:14px;border:none;border-radius:50%;background:var(--cream)}
label{border-radius:7px;background:var(--night);display:flex;gap:4px;padding:5px 10px;font:13px var(--font-mono)}
input[type=number]{background:transparent;appearance:textfield;border:0;width:31px;text-align:right;padding:0}
input::-webkit-inner-spin-button{appearance:none}
.stage button.jump,.shortcuts button{border:1px solid var(--steel)}
.expanded{position:fixed;inset:0;z-index:90;overflow:auto;display:flex;flex-direction:column;justify-content:safe center;align-items:center;margin:0;border-radius:0}
.expanded .art,.expanded .topline,.expanded .playbar{width:min(100%,1080px);margin:0 auto}
.shortcuts{justify-content:center;flex-wrap:wrap;margin:15px 0;gap:5px}
.stage button.ask{padding:9px 16px;background:var(--dusk)}
/* By the width of the scene, not of the window: on a landscape phone it stands in a half. */
.narrow .topline{padding:10px 8px 0;gap:4px}.narrow .switcher :global(svg){display:none}
.narrow.stage button{padding:6px;font-size:11px;white-space:nowrap}.narrow .reading{font-size:11px}.narrow .reading b{min-width:27px}
.narrow .playbar{padding:8px;gap:6px}.narrow.stage button.play{padding:7px}.narrow.stage button.jump :global(svg){display:none}
.narrow label{padding:4px}
@media(max-width:355px){.topline{flex-wrap:wrap}.narrow .reading{font-size:10px}.narrow.stage button{padding:5px}.switcher{gap:0;padding:2px}}
@media(pointer:coarse){
.stage button{min-width:var(--hit);min-height:var(--hit);justify-content:center}
label,.narrow label{padding:0 8px;align-items:center}
.playbar input[type=number]{width:var(--hit);height:var(--hit)}
.playbar input[type=range]{height:var(--hit)}
}
</style>
