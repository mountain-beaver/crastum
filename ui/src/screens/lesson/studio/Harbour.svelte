<script lang="ts">
 let {angle,uid}:{angle:number;uid:string}=$props()
 const rnd=(i:number)=>{const n=Math.sin(i*127.1+311.7)*43758.5453;return n-Math.floor(n)}
 const city=Array.from({length:51},(_,i)=>({x:i*7-4,y:214-Math.floor(rnd(i+5)*27),w:6+rnd(i)*8}))
 const ribs=Array.from({length:16},(_,i)=>i*22.5)
</script>
<defs>
 <linearGradient id="{uid}-sky" x2="0" y2="1">
 <stop stop-color="var(--night)"/><stop offset=".31" stop-color="var(--dusk)"/><stop offset=".56" stop-color="var(--twilight)"/><stop offset=".69" stop-color="var(--rose)"/><stop offset=".76" stop-color="var(--sunset)"/><stop offset="1" stop-color="var(--night)"/>
 </linearGradient>
 <radialGradient id="{uid}-glow"><stop stop-color="var(--sun)" stop-opacity=".85"/><stop offset="1" stop-color="var(--rose)" stop-opacity="0"/></radialGradient>
 <linearGradient id="{uid}-lake" x2="0" y2="1"><stop stop-color="var(--twilight)"/><stop offset=".25" stop-color="var(--dusk)"/><stop offset="1" stop-color="var(--deep)"/></linearGradient>
</defs>
<rect width="360" height="300" fill="url(#{uid}-sky)"/>
<ellipse cx="46" cy="199" rx="131" ry="80" fill="url(#{uid}-glow)"/>
<circle cx="47" cy="196" r="13" fill="var(--cream)"/>
{#each Array(82) as _,i}
 <circle cx={rnd(i+200)*340} cy={rnd(i+620)*132} r={0.25+rnd(i+7)*.78} fill="var(--cream)" opacity={.28+rnd(i)*.67}/>
{/each}
{#each [23,248,298,79] as sx,i}
 <path d="M-3.5 0L-.6 -.6 0 -4 .6 -.6 3.5 0 .6 .6 0 4 -.6 .6Z" fill="var(--cream)" transform="translate({sx} {37+i%3*24})"/>
{/each}
{#each Array(12) as _,i}
  <path d="M{rnd(i+41)*280-40} {140+rnd(i+54)*55} q20 -3 28 -1 q26 -5 54 0z" fill="var(--edge)" opacity=".21"/>
{/each}
<path d="M0 191l28 9 23 7 28 -13 13 3 35 -17 29 9 22 -6 22 8 34 -13 10 4 20 -10 15 2 50 -26 30 4V238H0Z" fill="var(--isle)" opacity=".75"/>
<path d="M0 204l24 -4 40 14 57 -13 27 3 23 -4 21 9 24 -6 21 -10 11 2 30 -9 36 -20 40 4V232H0Z" fill="var(--hill)"/>
<path d="M0 218H350V300H0Z" fill="url(#{uid}-lake)"/>
{#each city as b,i}
 <rect x={b.x} y={b.y} width={b.w} height={221-b.y} fill={i%3?'var(--port)':'var(--hill)'}/>
 {#if i%6===0}<path d="M{b.x+4} {b.y}v-10" stroke="var(--port)" stroke-width="1"/>{/if}
 {#each [0,1,2,3,4] as row}
  {#if rnd(i+52*row)>.46}<rect x={b.x+2} y={b.y+3+row*4} width={i%2?1.6:2.8} height="1.5" opacity=".8" fill={i%3===0?'var(--edge)':'var(--sun)'}/>{/if}
 {/each}
{/each}
<path d="M0 218H360V225H0Z" fill="var(--port)"/>
{#each Array(145) as _,i}
 <path d="M{rnd(i+400)*340} {226+rnd(i+305)**2*69}h{1+rnd(i+35)*15}" stroke={i%3?'var(--edge)':'var(--cable)'} stroke-width={rnd(i+778)*1.6+.3} opacity={rnd(i)*.41}/>
{/each}
{#each [40,51,200,260] as x}
 {#each Array(18) as _,i}<path d="M{x+rnd(i+x)*10-8} {227+i*2.7}h{3+rnd(i+x)*7}" stroke="var(--sun)" opacity={.45-i*.023}/>{/each}
{/each}
<g transform="translate(149 138)">
 <path d="M-56 120L-3 -2H3L56 120H44L0 12 -44 120Z" fill="var(--port)" stroke="var(--spoke)" stroke-width="1.3"/>
 <path d="M-48 114 L0 0 48 114 M-30 72H30M-36 87L31 72M36 87L-31 72" fill="none" stroke="var(--steel)" stroke-width="3"/>
 <g transform="rotate({-angle})">
  {#each ribs as t}
   <g transform="rotate({t})">
    <path d="M0 0L103 0L86 17 95 39M103 0L86 -17" fill="none" stroke="var(--cable)" opacity=".79" stroke-width="1.2"/>
    <path d="M12 0L86 17" stroke="var(--cable)" opacity=".43" stroke-width=".8"/>
   </g>
  {/each}
  <circle r="103" fill="none" stroke="var(--edge)" stroke-width="2.3"/>
  <circle r="100" fill="none" stroke="var(--sun)" stroke-width="1.9" stroke-dasharray=".1 5.51" stroke-linecap="round"/>
  <circle r="88" fill="none" stroke="var(--cable)" stroke-width="1.5"/>
  {#each ribs.slice(1) as t}
    <g transform="rotate({t}) translate(103 0) rotate({angle-t})">
      <path d="M0 0V4M-6 6L0 3 6 6V12Q6 16 2 16H-2Q-6 16 -6 12Z" fill="var(--port)" stroke="var(--edge)" stroke-width="1"/>
      <rect x="-4.5" y="7" width="3.7" height="4" rx=".7" fill="var(--sun)"/>
      <rect x=".6" y="7" width="3.7" height="4" rx=".7" fill="var(--sun)"/>
      <path d="M-4 14H4" stroke="var(--rose)" stroke-width="1.6"/>
    </g>
  {/each}
 </g>
 <circle r="10" fill="var(--hill)" stroke="var(--sun)" stroke-width="1.5"/>
 <circle r="6" fill="var(--edge)"/>
</g>
<path d="M0 258H239V266H0Z M62 265h5v32h-5z M107 265h5v35h-5z M179 265h5v35h-5z M224 265h5v31h-5z" fill="var(--deep)"/>
<path d="M0 257H237 M0 252H229" stroke="var(--spoke)"/>
{#each Array(30) as _,i}<path d="M{i*8} 258v-6" stroke="var(--port)"/>{/each}
<path d="M0 300V275l6 -3 2 -12 7 -2 6 4 5 -25 6 18 7 -5 7 16 3 2 7 -9 15 16 14 -1 8 9 9 -2 4 10 28 9Z" fill="var(--deep)"/>
<path d="M22 254V231M75 254V231M22 231Q48 252 75 231" stroke="var(--port)" stroke-width="1.6" fill="none"/>
{#each Array(9) as _,i}<circle cx={22+i*6.6} cy={232+10.5*(1-((i-4)/4)**2)} r="1.6" fill="var(--cream)"/>{/each}
