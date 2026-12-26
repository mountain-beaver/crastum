// Injected at document start into the real window (shim.c). One run: start, screen transition,
// opening a lesson, slider, press to paint, scroll. Counts commands (ipc fetches) and title writes.
(()=>{
if(window.top!==window||location.protocol==='webkit:')return;
const say=o=>{try{window.webkit.messageHandlers.perf.postMessage(JSON.stringify(o))}catch(e){}};
let commands=0,titles=0;const of=window.fetch;
window.fetch=function(u){const s=typeof u==='string'?u:(u&&u.url)||String(u);if(/^(ipc:\/\/localhost|http:\/\/ipc\.localhost)\//.test(s))commands++;return of.apply(this,arguments)};
const td=Object.getOwnPropertyDescriptor(Document.prototype,'title');
Object.defineProperty(Document.prototype,'title',{configurable:true,get:td.get,set(v){titles++;td.set.call(this,v)}});
const sl=ms=>new Promise(r=>setTimeout(r,ms));const q=s=>document.querySelector(s);
const nodes=()=>document.getElementsByTagName('*').length;
const until=async(f,ms=15000)=>{const t=performance.now();for(;;){const v=f();if(v)return v;if(performance.now()-t>ms)throw Error('timeout '+f);await new Promise(r=>requestAnimationFrame(r))}};
const painted=()=>new Promise(r=>requestAnimationFrame(()=>{const c=new MessageChannel();c.port1.onmessage=()=>r(performance.now());c.port2.postMessage(0)}));
const pct=(a,p)=>+a.slice().sort((x,y)=>x-y)[Math.min(a.length-1,Math.ceil(p*a.length)-1)].toFixed(2);
const setv=(el,v)=>{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(el,String(v));el.dispatchEvent(new Event('input',{bubbles:true}))};
const key=(k,o)=>(document.activeElement||document.body).dispatchEvent(new KeyboardEvent('keydown',{key:k,code:'Key'+k.toUpperCase(),bubbles:true,cancelable:true,...o}));
// Frame gaps for ms; step runs in every frame.
const frames=(ms,step)=>new Promise(done=>{const d=[];let last=0,n=0;const s=performance.now();const f=()=>{const now=performance.now();if(last)d.push(now-last);last=now;if(step)step(now-s,n++);if(now-s<ms)requestAnimationFrame(f);else done(d)};requestAnimationFrame(f)});
const fps=d=>+(d.length*1000/d.reduce((a,b)=>a+b,0)).toFixed(1);
const out={name:'speed'};

const startup=async()=>{await until(()=>q('[data-testid=shell][data-ready=true]'),30000);const t=await painted();
 const fcp=performance.getEntriesByType('paint').find(p=>p.name==='first-contentful-paint');
 out['start.page_fcp_ms']=fcp?+fcp.startTime.toFixed(1):null;out['start.page_ready_ms']=+t.toFixed(1);
 await sl(2000);out['start.commands']=commands;out['start.nodes']=nodes()};

// Settings opened and left three times: the first frame after the press and the longest gap.
const transition=async()=>{const first=[],gap=[],count=[];
 for(let i=0;i<3;i++){const c=commands;const s=performance.now();q('[data-testid=nav-settings]').click();const f=await painted();const d=await frames(500);
  first.push(f-s);gap.push(Math.max(...d));count.push(d.length);if(!i){out['settings.commands']=commands-c;out['settings.nodes']=nodes()}
  const back=q('[data-testid=settings-back]')||q('[data-testid=settings-close]');back.click();await sl(800)}
 out['transition.first_frame_ms']=pct(first,.5);out['transition.max_gap_ms']=pct(gap,.5);out['transition.frames500']=pct(count,.5)};

const lesson=async()=>{key('k',{ctrlKey:true});const input=await until(()=>q('dialog[open] input'));await sl(400);setv(input,'Sine');
 const hit=await until(()=>q('[data-testid=search-result]'));await sl(600);
 const c=commands,s=performance.now();hit.click();await until(()=>q('[data-testid=scene-slider]'));const t=await painted();
 out['lesson.open_ms']=+(t-s).toFixed(1);await sl(2000);out['lesson.commands']=commands-c;out['lesson.nodes']=nodes();return q('[data-testid=scene-slider]')};

const slider=async(sld)=>{const c=commands,w=titles;let steps=0;
 const d=await frames(2500,t=>{steps++;setv(sld,Math.round(180-170*Math.cos(t/700)))});
 out['slider.title_writes']=titles-w;out['slider.commands_per_step']=+((commands-c)/steps).toFixed(2);
 out['slider.fps']=fps(d);out['slider.frame_p95_ms']=pct(d,.95);await sl(1200)};

// From a press (a new slider value) to the frame that shows it.
const press=async(sld)=>{const a=[];for(let i=0;i<20;i++){await sl(120+i%5*7);const s=performance.now();setv(sld,30+i*11);a.push(await painted()-s)}
 out['press.paint_p50_ms']=pct(a,.5);out['press.paint_p95_ms']=pct(a,.95);await sl(800)};

const scroll=async()=>{const e=[...document.querySelectorAll('*')].filter(e=>e.scrollHeight>e.clientHeight+80&&/auto|scroll/.test(getComputedStyle(e).overflowY)).sort((a,b)=>b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight)[0];
 if(!e)throw Error('nothing to scroll');const max=Math.min(e.scrollHeight-e.clientHeight,1500);const c=commands;
 const d=await frames(2000,t=>{e.scrollTop=max*(1-Math.cos(t/1000*Math.PI))/2});
 out['scroll.fps']=fps(d);out['scroll.frame_p95_ms']=pct(d,.95);out['scroll.commands']=commands-c};

const run=async()=>{await startup();await transition();const s=await lesson();await slider(s);await press(s);await scroll();say(out)};
const go=()=>run().catch(e=>{say(out);say({name:'error',err:String(e)})}).finally(()=>say({name:'done'}));
// What window.py turns into times from the start of the process.
const start=async()=>{await until(()=>q('[data-testid=shell][data-ready=true]'),30000);const p=await painted();
 say({name:'start',timeOrigin:performance.timeOrigin,paints:performance.getEntriesByType('paint').map(p=>[p.name,p.startTime]),shell_painted_ms:p})};
const boot=()=>{start().catch(()=>{});go()};
document.readyState==='loading'?addEventListener('DOMContentLoaded',boot):boot();
})()
