<script lang="ts">
  const files = [
    { tag: 'XLS', color: '#1F9D55', name: 'Q3 vendors FINAL (2).xlsx' },
    { tag: 'PDF', color: '#E5484D', name: 'invoice_0412.pdf' },
    { tag: 'DOC', color: '#3B82F6', name: 'Acme contract v4.docx' },
    { tag: 'PPT', color: '#EA6A2A', name: 'Board deck Q3.pptx' },
    { tag: 'CSV', color: '#7C8591', name: 'bank_export.csv' },
    { tag: '{ }', color: '#C9971F', name: 'orders.json' },
    { tag: 'IMG', color: '#8B5CF6', name: 'receipt_scan_88.jpg' },
    { tag: 'DB', color: '#336791', name: 'Postgres: finance' }
  ];
  const delays = [0, 0.9, 0.35, 1.5, 0.6, 1.9, 1.15, 2.2];
  const stages = [
    ['Find your files', 'Drive · folders · DB'],
    ['Learn each layout', 'once, not per row'],
    ['Check the math', 'totals to the cent'],
    ['Keep it ready', 'cached locally'],
    ['Answer', 'in milliseconds']
  ];
  const rows = [
    ['Acme Supply', 'Mar 4', '$12,480.00'],
    ['Northwind Co.', 'Mar 9', '$9,312.75'],
    ['Globex Freight', 'Mar 15', '$7,940.00'],
    ['Initech Labs', 'Mar 22', '$11,206.25'],
    ['Stark Metals', 'Mar 28', '$7,276.50']
  ];
  const outs = [
    { x: 820, w: 80, label: 'Postgres' },
    { x: 910, w: 74, label: 'Excel' },
    { x: 994, w: 90, label: 'Dashboards' },
    { x: 1094, w: 76, label: 'AI agents', hot: true }
  ];
  const y = (i: number) => 50 + i * 52;
  const path = (i: number) => `M240 ${y(i)} C 370 ${y(i)}, 380 230, 480 230`;
</script>

<div class="frame">
  <div class="bar">
    <span><span class="q">Ask:</span> “What did we pay each vendor in March?”</span>
    <span class="ok">● Totals verified</span>
  </div>
  <svg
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
      <text x="722" y="108" text-anchor="end" font-size="11" fill="#80868E">runs on your machine</text>
      {#each stages as s, i}
        <rect class="stage" style="animation-delay:{i * 1.2}s" x="494" y={130 + i * 50} width="232" height="44" rx="9" fill="rgba(240,163,94,0.12)" stroke="rgba(240,163,94,0.5)" />
        <text x="510" y={157 + i * 50} font-size="14" font-weight="500" fill="#ECEDEE"><tspan fill="#F0A35E" font-size="11" font-family="JetBrains Mono, monospace">0{i + 1}</tspan>  {s[0]}</text>
      {/each}

      <rect x="820" y="70" width="350" height="320" rx="16" fill="#111317" stroke="#24282F" />
      <text x="840" y="104" font-size="13" font-weight="600" fill="#ECEDEE">March vendor payments</text>
      <rect x="1060" y="88" width="94" height="24" rx="12" fill="rgba(127,209,160,0.12)" />
      <text x="1107" y="104" text-anchor="middle" font-size="11" font-weight="600" fill="#7FD1A0">✓ Checked</text>
      <line x1="820" y1="124" x2="1170" y2="124" stroke="#1E2127" />
      <g font-size="11" fill="#80868E"><text x="840" y="146">Vendor</text><text x="990" y="146">Date</text><text x="1150" y="146" text-anchor="end">Amount</text></g>
      {#each rows as r, i}
        <g class="row" style="animation-delay:{4.9 + i * 0.15}s" font-size="13" fill="#D5D8DC">
          <text x="840" y={178 + i * 32}>{r[0]}</text>
          <text x="990" y={178 + i * 32} fill="#80868E" font-size="12">{r[1]}</text>
          <text x="1150" y={178 + i * 32} text-anchor="end" font-family="JetBrains Mono, monospace" font-size="12">{r[2]}</text>
        </g>
      {/each}
      <line x1="840" y1="326" x2="1150" y2="326" stroke="#2A2E35" stroke-dasharray="3 4" />
      <g class="row" style="animation-delay:5.7s">
        <text x="840" y="360" font-size="12" fill="#7FD1A0">Adds up to the invoice total ✓</text>
        <text x="1150" y="360" text-anchor="end" font-size="14" font-weight="600" fill="#ECEDEE" font-family="JetBrains Mono, monospace">$48,215.50</text>
      </g>

      {#each outs as o}
        <rect x={o.x} y="410" width={o.w} height="28" rx="14" fill={o.hot ? 'rgba(240,163,94,0.1)' : '#111317'} stroke={o.hot ? 'rgba(240,163,94,0.45)' : '#24282F'} />
        <text x={o.x + o.w / 2} y="428" text-anchor="middle" font-size="11" fill={o.hot ? '#F0A35E' : '#B4B9BF'}>{o.label}</text>
      {/each}
    </g>
  </svg>
</div>

<style>
  .frame { border: 1px solid #1e2127; border-radius: 20px; background: #0e1013; padding: 20px; }
  .bar { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 8px; padding: 4px 8px 12px; font-size: 13px; color: #b4b9bf; }
  .q { color: #80868e; }
  .ok { color: #7fd1a0; font-size: 12px; }
  svg { width: 100%; height: auto; display: block; }
  .flow { stroke-dasharray: 18 420; animation: flow 2.6s linear infinite; }
  @keyframes flow { from { stroke-dashoffset: 438; } to { stroke-dashoffset: 0; } }
  .stage { opacity: 0; animation: stage 6s ease-in-out infinite; }
  @keyframes stage { 0% { opacity: 0; } 3%, 17% { opacity: 1; } 21%, 100% { opacity: 0; } }
  .row { opacity: 0; animation: rowin 6s ease-out infinite; }
  @keyframes rowin { 0% { opacity: 0; } 6%, 88% { opacity: 1; } 96%, 100% { opacity: 0; } }
  .pulse { animation: pulse 3s ease-in-out infinite; }
  @keyframes pulse { 0%, 100% { stroke-opacity: 0.35; } 50% { stroke-opacity: 1; } }
  @media (max-width: 640px) { .frame { padding: 10px; border-radius: 14px; } }
  @media (prefers-reduced-motion: reduce) {
    .flow, .stage, .row, .pulse { animation: none; }
    .row { opacity: 1; }
  }
</style>
