<script lang="ts">
 // What turns in the scene, and the pier in front of it. The rest is one still picture (harbour.ts).
 let {angle}:{angle:number}=$props()
 const ribs=Array.from({length:16},(_,i)=>i*22.5)
 const posts=Array.from({length:30},(_,i)=>`M${i*8} 258v-6`).join('')
</script>
<g transform="translate(149 138)">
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
<path d="{posts}" stroke="var(--port)"/>
