<script>
  const wave = "M122 147C144 147 141 115 166 124S187 95 210 106S232 128 254 98S275 122 303 91L327 68";
</script>

<svg viewBox="0 0 640 510" aria-hidden="true" class="w-full overflow-visible">
  <defs>
    <linearGradient id="blue" x2="1" y2="1">
      <stop stop-color="#44caff"/><stop offset=".48" stop-color="#2368ff"/><stop offset="1" stop-color="#253adc"/>
    </linearGradient>
    <linearGradient id="edge">
      <stop stop-color="#3479ff"/><stop offset=".4" stop-color="#1334c1"/><stop offset=".42" stop-color="#438aff"/><stop offset=".98" stop-color="#192ddb"/>
    </linearGradient>
    <linearGradient id="glass" x2=".2" y2="1">
      <stop stop-color="#acdcff"/><stop offset=".8" stop-color="#83b4ff" stop-opacity=".58"/><stop offset="1" stop-color="#c6eeff"/>
    </linearGradient>
    <linearGradient id="paper" x2=".2" y2="1">
      <stop stop-color="#fff"/><stop offset="1" stop-color="#e9f2ff"/>
    </linearGradient>
    <linearGradient id="chart" x2="0" y2="1">
      <stop stop-color="#3980ff" stop-opacity=".6"/><stop offset="1" stop-color="#3980ff" stop-opacity="0"/>
    </linearGradient>
    <pattern id="grid" width="32" height="32" patternUnits="userSpaceOnUse">
      <path d="M32 0H0V32" fill="none" stroke="currentColor" stroke-width="1.2"/>
    </pattern>
    <radialGradient id="fade"><stop stop-color="white"/><stop offset="1" stop-color="black"/></radialGradient>
    <mask id="field"><ellipse cx="318" cy="268" rx="520" ry="360" fill="url(#fade)"/></mask>
    <rect id="plane" width="370" height="260" rx="24"/>
    <filter id="soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="24"/></filter>
  </defs>
  <g mask="url(#field)" color="#7ca5ee" opacity=".56">
    <path fill="url(#grid)" transform="matrix(.88 -.43 .86 .46 40 206)" d="M-400 -400h1200V800H-400z"/>
  </g>
  <g transform="matrix(.88 -.43 .86 .46 40 346)">
    <use href="#plane" y="32" x="-24" fill="#376ceb" opacity=".44" filter="url(#soft)"/>
    <use href="#plane" y="10" x="-10" fill="url(#edge)"/>
    <use href="#plane" fill="url(#blue)" stroke="#91caff" stroke-width="2"/>
    <use href="#plane" fill="url(#grid)" color="#d0efff" opacity=".3"/>
    {#each [0,1,2] as i}
      <rect x={22+i*108} y="22" width="99" height="214" rx="10" fill="none" stroke="white" stroke-dasharray="5 5" opacity=".6"/>
    {/each}
  </g>
  <g transform="matrix(.88 -.43 .86 .46 40 278)">
    <use href="#plane" y="6" x="-6" fill="#83bfff" fill-opacity=".45" stroke="#538eff"/>
    <use href="#plane" fill="url(#glass)" stroke="white" stroke-width="2"/>
    <g fill="none" stroke="white" stroke-width="2" opacity=".95">
      <rect x="17" y="17" width="74" height="226" rx="12"/>
      <rect x="104" y="17" width="248" height="155" rx="12"/>
      <rect x="104" y="184" width="248" height="59" rx="12"/>
    </g>
  </g>
  <g class="surface">
    <g transform="matrix(.88 -.43 .86 .46 40 202)">
      <use href="#plane" y="10" x="-10" fill="#91baff" stroke="#668fec"/>
      <use href="#plane" y="5" x="-5" fill="#c8deff" stroke="white"/>
      <use href="#plane" fill="url(#paper)" stroke="#a5c6ff" stroke-width="1.5"/>
      <path d="M94 0v260" stroke="#d6e5ff"/>
      {#each [0,1,2] as i}
        <circle cx={23+i*16} cy="24" r="5" fill={['#2e68ff','#81acff','#bad4ff'][i]}/>
      {/each}
      {#each [0,1,2,3,4] as i}
        <g transform={'translate(13 '+(54+i*32)+')'}>
          {#if !i}<rect width="69" height="24" rx="7" fill="url(#blue)"/>{/if}
          <g fill={i ? '#b6cef7' : 'white'}><rect x="8" y="7" width="10" height="10" rx="3"/><rect x="25" y="9" width={i%2 ? 24 : 34} height="6" rx="3"/></g>
        </g>
      {/each}
      <rect x="114" y="22" width="73" height="10" rx="5" fill="#2c4d91"/>
      <rect x="296" y="17" width="48" height="19" rx="9" fill="#3265ff"/>
      <circle cx="334" cy="26" r="7" fill="white"/>
      <rect x="111" y="51" width="237" height="120" fill="white" stroke="#d8e7ff" rx="12"/>
      <path d="M122 80h210m-210 27h210m-210 27h210" stroke="#ddeaff"/>
      <path d={wave + 'V161H122Z'} fill="url(#chart)"/>
      <path d={wave} fill="none" stroke="#2968ff" stroke-width="4.5" stroke-linecap="round"/>
      <circle cx="327" cy="68" r="6" fill="#295aff" stroke="white" stroke-width="2"/>
      {#each [0,1,2] as i}
        <g transform={'translate('+(111+i*82)+' 184)'}>
          <rect width="73" height="55" rx="10" fill="white" stroke="#d8e7ff"/>
          {#each [16,23,12,31,21,35] as h,j}
            <rect x={10+j*9} y={44-h+i*2} width="6" height={h-i*2} rx="2" fill={i===1 ? '#78b1ff' : '#356dff'}/>
          {/each}
        </g>
      {/each}
    </g>
  </g>
  {#each [[30,119],[487,50],[585,362],[129,420]] as [x,y]}
    <path d="M-6 0H6M0 -6V6" transform={'translate('+x+' '+y+')'} stroke="#719deb" stroke-width="1.5"/>
  {/each}
</svg>

<style>
  @media (prefers-reduced-motion: no-preference) {
    .surface { animation: hover 7s ease-in-out infinite; }
    @keyframes hover { 50% { transform: translateY(-10px); } }
  }
</style>
