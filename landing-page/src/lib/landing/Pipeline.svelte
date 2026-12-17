<script lang="ts">
  const files = [
    { tag: 'XLS', color: '#1F9D55', name: 'Q1_payables_rev2.xlsx' },
    { tag: 'PDF', color: '#E5484D', name: 'inv_2026_0412.pdf' },
    { tag: 'DOC', color: '#3B82F6', name: 'MSA_Westfield_2026.docx' },
    { tag: 'PPT', color: '#EA6A2A', name: 'Board_Ops_Q1.pptx' },
    { tag: 'CSV', color: '#7C8591', name: 'settlement_export.csv' },
    { tag: '{ }', color: '#C9971F', name: 'ap_batches.json' },
    { tag: 'IMG', color: '#8B5CF6', name: 'receipt_scan_088.jpg' },
    { tag: 'DB', color: '#336791', name: 'Postgres: ap_ledger' }
  ];
  const delays = [0, 0.9, 0.35, 1.5, 0.6, 1.9, 1.15, 2.2];
  const stages = [
    ['Discover sources', 'Drive · folders · DB'],
    ['Infer each layout', 'once per template'],
    ['Check line math', 'fixed-point i128'],
    ['Materialize cache', 'Arrow & Parquet'],
    ['Return rows', 'with cell provenance']
  ];
  const rows = [
    ['Midwest Cold Chain', 'Mar 4', '$12,480.00'],
    ['Cascade Paper Co.', 'Mar 9', '$9,312.75'],
    ['Harbor Steel Works', 'Mar 15', '$7,940.00'],
    ['Redwood Packaging', 'Mar 22', '$11,206.25'],
    ['Great Lakes Freight', 'Mar 28', '$7,276.50']
  ];
  const outs = [
    { x: 820, w: 72, label: 'Postgres' },
    { x: 898, w: 96, label: 'CSV / Parquet' },
    { x: 1000, w: 88, label: 'Dashboards' },
    { x: 1094, w: 76, label: 'AI agents', hot: true }
  ];
  const y = (i: number) => 50 + i * 52;
  const path = (i: number) => `M240 ${y(i)} C 370 ${y(i)}, 380 230, 480 230`;
</script>

<div class="frame">
  <div class="bar">
    <span class="cmd"><span class="q">$</span> FROM source("./q1-payables/*") EXTRACT &#123; vendor, date, amount &#125; WITH PROVENANCE</span>
    <span class="ok">● TotalCheck verified</span>
  </div>
  <svg
    class="desk"
    viewBox="0 0 1200 470"
    role="img"
    aria-label="Spreadsheets, PDFs, Word and PowerPoint files, CSVs, scanned receipts and a database flow into Shale, which finds them, learns their layout, checks the math, keeps them ready and answers with a verified table whose line items add up to the total."
  >
    <g font-family="Inter, system-ui, sans-serif">
      <g fill="none" stroke="#22262C" stroke-width="1.5">
        {#each files as _, i}<path d={path(i)} />{/each}
        <path d="M740 230 L 820 230" />
      </g>
      <g fill="none" stroke="#F0A35E" stroke-width="2" stroke-linecap="round">
        {#each files as _, i}<path class="flow" style="animation-delay:{delays[i]}s" d={path(i)} />{/each}
        <path class="flow" style="animation-delay:.5s;animation-duration:1.4s" d="M740 230 L 820 230" />
      </g>

      {#each files as f, i}
        <g>
          <rect x="30" y={y(i) - 20} width="210" height="40" rx="10" fill="#111317" stroke="#24282F" />
          <rect x="40" y={y(i) - 14} width="24" height="28" rx="5" fill={f.color} />
          <text x="52" y={y(i) + 4} text-anchor="middle" font-size="8" font-weight="700" fill="#fff">{f.tag}</text>
          <text x="76" y={y(i) + 5} font-size="13" fill="#D5D8DC">{f.name}</text>
        </g>
      {/each}

      <rect class="pulse" x="480" y="70" width="260" height="320" rx="16" fill="#111317" stroke="#F0A35E" stroke-width="1.2" />
      <g transform="translate(500 90) scale(0.75)">
        <path d="M7 6h21l-3.5 5.5H3.5z" fill="#F0A35E" /><path d="M10 13.25h21l-3.5 5.5H6.5z" fill="#F0A35E" opacity=".62" /><path d="M7 20.5h21L24.5 26H3.5z" fill="#F0A35E" opacity=".34" />
      </g>
      <text x="532" y="108" font-size="15" font-weight="600" fill="#ECEDEE">Shale</text>
      <text x="722" y="108" text-anchor="end" font-size="11" fill="#80868E">local engine</text>
      {#each stages as s, i}
        <rect class="stage" style="animation-delay:{i * 1.2}s" x="494" y={130 + i * 50} width="232" height="44" rx="9" fill="rgba(240,163,94,0.12)" stroke="rgba(240,163,94,0.5)" />
        <text x="510" y={157 + i * 50} font-size="14" font-weight="500" fill="#ECEDEE"><tspan fill="#F0A35E" font-size="11" font-family="JetBrains Mono, monospace">0{i + 1}</tspan>  {s[0]}</text>
      {/each}

      <rect x="820" y="70" width="350" height="320" rx="16" fill="#111317" stroke="#24282F" />
      <text x="840" y="104" font-size="13" font-weight="600" fill="#ECEDEE">March vendor payables</text>
      <text x="1150" y="104" text-anchor="end" font-size="11" font-family="JetBrains Mono, monospace" fill="#80868E">5 rows · 1.4ms</text>
      <line x1="820" y1="124" x2="1170" y2="124" stroke="#1E2127" />
      <g font-size="11" fill="#80868E"><text x="840" y="146">Vendor</text><text x="990" y="146">Date</text><text x="1150" y="146" text-anchor="end">Amount</text></g>
      {#each rows as r, i}
        <g class="row" style="animation-delay:{0.2 + i * 0.15}s" font-size="13" fill="#D5D8DC">
          <text x="840" y={178 + i * 32}>{r[0]}</text>
          <text x="990" y={178 + i * 32} fill="#80868E" font-size="12">{r[1]}</text>
          <text x="1150" y={178 + i * 32} text-anchor="end" font-family="JetBrains Mono, monospace" font-size="12">{r[2]}</text>
        </g>
      {/each}
      <line x1="840" y1="326" x2="1150" y2="326" stroke="#2A2E35" stroke-dasharray="3 4" />
      <g class="row" style="animation-delay:1.05s">
        <text x="840" y="360" font-size="12" fill="#7FD1A0">Adds up to the invoice total ✓</text>
        <text x="1150" y="360" text-anchor="end" font-size="14" font-weight="600" fill="#ECEDEE" font-family="JetBrains Mono, monospace">$48,215.50</text>
      </g>

      {#each outs as o}
        <rect x={o.x} y="410" width={o.w} height="28" rx="14" fill={o.hot ? 'rgba(240,163,94,0.1)' : '#111317'} stroke={o.hot ? 'rgba(240,163,94,0.45)' : '#24282F'} />
        <text x={o.x + o.w / 2} y="428" text-anchor="middle" font-size="11" fill={o.hot ? '#F0A35E' : '#B4B9BF'}>{o.label}</text>
      {/each}
    </g>
  </svg>

  <div class="mob">
    <div class="mstep">
      <p class="mlabel"><span>1</span> Your messy sources</p>
      <ul class="mfiles">
        {#each files as f}
          <li><i style="background:{f.color}">{f.tag}</i><span>{f.name}</span></li>
        {/each}
      </ul>
    </div>
    <div class="arrow" aria-hidden="true"><b></b></div>
    <div class="mstep hot">
      <p class="mlabel"><span>2</span> Shale learns &amp; checks math</p>
      <ul class="mchecks">
        {#each stages as st, i}<li style="animation-delay:{i * 0.12}s">{st[0]} <small>{st[1]}</small></li>{/each}
      </ul>
    </div>
    <div class="arrow" aria-hidden="true"><b></b></div>
    <div class="mstep">
      <div class="mhead">
        <p class="mlabel"><span>3</span> Verified output</p>
        <span class="mchip">✓ Checked</span>
      </div>
      <table>
        <tbody>
          {#each rows as r}<tr><td>{r[0]}</td><td>{r[2]}</td></tr>{/each}
        </tbody>
        <tfoot><tr><td class="ok">Total ✓</td><td><b>$48,215.50</b></td></tr></tfoot>
      </table>
      <div class="mouts">
        {#each outs as o}<span class:hot={o.hot}>{o.label}</span>{/each}
      </div>
    </div>
  </div>
</div>

<style>
  .frame { border: 1px solid #1e2127; border-radius: 20px; background: #0e1013; padding: 20px; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; padding: 4px 8px 12px; font-size: 13px; color: #b4b9bf; }
  .cmd { font-family: 'JetBrains Mono', monospace; font-size: 12px; color: #c5c9ce; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 100%; }
  .q { color: #f0a35e; margin-right: 4px; }
  .ok { color: #7fd1a0; font-size: 12px; }
  svg { width: 100%; height: auto; display: block; }
  .flow { stroke-dasharray: 18 420; animation: flow 2.6s linear infinite; }
  @keyframes flow { from { stroke-dashoffset: 438; } to { stroke-dashoffset: 0; } }
  .stage { opacity: 0; animation: stage 6s ease-in-out infinite; }
  @keyframes stage { 0% { opacity: 0; } 3%, 17% { opacity: 1; } 21%, 100% { opacity: 0; } }
  .row { opacity: 0; animation: rowin 0.45s ease-out forwards; }
  @keyframes rowin { from { opacity: 0; transform: translateY(4px); } to { opacity: 1; transform: none; } }
  .pulse { animation: pulse 3s ease-in-out infinite; }
  @keyframes pulse { 0%, 100% { stroke-opacity: 0.35; } 50% { stroke-opacity: 1; } }
  .mob { display: none; }
  @media (max-width: 767px) {
    .frame { padding: 14px; border-radius: 16px; }
    .desk { display: none; }
    .mob { display: flex; flex-direction: column; }
  }
  .mstep { border: 1px solid #24282f; background: #111317; border-radius: 14px; padding: 15px; }
  .mstep.hot { border-color: rgba(240, 163, 94, 0.5); background: linear-gradient(180deg, rgba(240, 163, 94, 0.08), #111317 65%); }
  .mhead { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 10px; }
  .mhead .mlabel { margin: 0; }
  .mchip { font-size: 11px; font-weight: 600; color: #7fd1a0; background: rgba(127, 209, 160, 0.12); padding: 3px 9px; border-radius: 999px; white-space: nowrap; }
  .mlabel { margin: 0 0 11px; font-size: 13px; font-weight: 600; color: #ecedee; display: flex; align-items: center; gap: 8px; }
  .mlabel span { width: 21px; height: 21px; border-radius: 50%; background: rgba(240, 163, 94, 0.15); color: #f0a35e; font-size: 11px; display: inline-flex; align-items: center; justify-content: center; }
  .mfiles { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 7px; }
  .mfiles li { display: flex; align-items: center; gap: 8px; min-width: 0; font-size: 12px; color: #d5d8dc; background: #0b0d10; border: 1px solid #1d2128; border-radius: 8px; padding: 6px 8px; }
  .mfiles li span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mfiles i { font-style: normal; font-size: 8px; font-weight: 700; color: #fff; width: 24px; height: 20px; border-radius: 4px; display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; }
  .mchecks { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .mchecks li { display: flex; justify-content: space-between; gap: 8px; font-size: 13px; color: #d5d8dc; padding-left: 20px; position: relative; opacity: 0; animation: rowin 0.4s ease-out forwards; }
  .mchecks li small { color: #80868e; font-size: 11px; font-family: 'JetBrains Mono', monospace; white-space: nowrap; }
  .mchecks li::before { content: '✓'; position: absolute; left: 0; color: #7fd1a0; }
  .arrow { position: relative; width: 2px; height: 24px; margin: 0 auto; background: linear-gradient(#24282f, rgba(240, 163, 94, 0.45)); overflow: hidden; }
  .arrow b { position: absolute; left: -1px; top: -8px; width: 4px; height: 10px; border-radius: 4px; background: #f0a35e; animation: drop 1.6s linear infinite; }
  @keyframes drop { from { transform: translateY(0); opacity: 0; } 30% { opacity: 1; } to { transform: translateY(32px); opacity: 0; } }
  .mstep table { width: 100%; border-collapse: collapse; font-size: 13px; }
  .mstep td { padding: 6px 0; color: #d5d8dc; border-bottom: 1px solid #1e2127; }
  .mstep td:last-child { text-align: right; font-family: 'JetBrains Mono', monospace; font-size: 12px; }
  .mstep tfoot td { border-bottom: 0; padding-top: 9px; }
  .mstep .ok { color: #7fd1a0; }
  .mouts { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 12px; padding-top: 10px; border-top: 1px solid #1e2127; }
  .mouts span { font-size: 11px; color: #b4b9bf; background: #0b0d10; border: 1px solid #24282f; border-radius: 999px; padding: 3px 10px; }
  .mouts span.hot { color: #f0a35e; border-color: rgba(240, 163, 94, 0.45); background: rgba(240, 163, 94, 0.1); }
  @media (prefers-reduced-motion: reduce) {
    .flow, .stage, .row, .pulse, .mchecks li, .arrow b { animation: none; }
    .row, .mchecks li { opacity: 1; }
  }
</style>
