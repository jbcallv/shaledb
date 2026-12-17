// Ledger on Shale: every panel calls the FastAPI backend, which runs a ShaleQL
// query against raw spreadsheets in ./data. No build step, no framework.

const $ = (s) => document.querySelector(s);
const charts = {};
const loaded = {};
const money = (n, d = 0) => (n == null ? '–' : '$' + Number(n).toLocaleString(undefined, { maximumFractionDigits: d, minimumFractionDigits: d }));
const num = (n) => (n == null ? '–' : Number(n).toLocaleString());
const pct = (n, d = 1) => (n == null ? '–' : `${n >= 0 ? '+' : ''}${n.toFixed(d)}%`);
const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

const ACCENT = '#F0A35E', ACCENT_SOFT = 'rgba(240,163,94,0.35)', GRID = '#1E2127', TEXT = '#A3A9B0', OK = '#7FD1A0';

async function api(path, opts) {
  const res = await fetch(path, opts);
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(body.error || body.detail || `Request failed (${res.status})`);
  return body;
}

function chart(id, config) {
  if (!window.Chart) return;
  charts[id]?.destroy();
  const canvas = document.getElementById(id);
  if (!canvas.parentElement.classList.contains('chart-box')) {
    const box = document.createElement('div');
    box.className = 'chart-box';
    canvas.replaceWith(box);
    box.appendChild(canvas);
  }
  Chart.defaults.animation = false;
  Chart.defaults.color = TEXT;
  Chart.defaults.font.family = 'Inter, system-ui, sans-serif';
  Chart.defaults.borderColor = GRID;
  charts[id] = new Chart(canvas, {
    ...config,
    options: { responsive: true, maintainAspectRatio: false, plugins: { legend: { display: false } }, ...config.options }
  });
}

function kpis(el, items) {
  $(el).innerHTML = items.map(([label, value, cls]) => `<div class="kpi ${cls || ''}"><span>${label}</span><strong>${value}</strong></div>`).join('');
}
function insights(el, list) {
  $(el).innerHTML = list.map((t) => `<li>${esc(t)}</li>`).join('');
}

function highlight(q) {
  return esc(q)
    .replace(/(--[^\n]*)/g, '<span class="c">$1</span>')
    .replace(/(&quot;[^&\n]*&quot;)/g, '<span class="s">$1</span>')
    .replace(/\b(WITH PROVENANCE|WITH|FROM|MODE|EXTRACT|JOIN|ON|WHERE|AGGREGATE|BY|ORDER|LIMIT|INTO|AS|SEMANTIC|STRICT|QUARANTINE)\b/g, '<span class="k">$1</span>')
    .replace(/\b(STRING|CURRENCY|INT|FLOAT|DATE|BOOL)\b/g, '<span class="ty">$1</span>');
}

function histogram(xs, edges) {
  const bins = edges.map((lo, i) => ({
    from: lo,
    to: i + 1 < edges.length ? edges[i + 1] : null,
    count: 0
  }));
  for (const x of xs) {
    if (x == null) continue;
    for (let i = bins.length - 1; i >= 0; i--) {
      if (x >= bins[i].from) {
        bins[i].count++;
        break;
      }
    }
  }
  return bins;
}

function queryPanel(el, meta, title = 'ShaleQL query & execution stats', rows = null) {
  const q = meta.quarantined?.length ? `<span>${meta.quarantined.length} quarantined</span>` : '';
  let sampleHtml = '';
  if (Array.isArray(rows) && rows.length) {
    const sample = rows.slice(0, 20);
    const cols = Object.keys(sample[0]);
    sampleHtml = `<details style="margin-top:8px"><summary class="small dim">Query output rows (${num(rows.length)} total, first ${sample.length} shown)</summary>
      <div class="scroll" style="margin-top:8px"><table class="t"><thead><tr>${cols.map((c) => `<th>${esc(c)}</th>`).join('')}</tr></thead>
      <tbody>${sample.map((r) => `<tr>${cols.map((c) => `<td>${esc(r[c])}</td>`).join('')}</tr>`).join('')}</tbody></table></div></details>`;
  }
  $(el).innerHTML = `<summary>${title}
      <span class="badges"><span class="hot">${meta.engine_ms} ms engine</span><span>${meta.roundtrip_ms} ms round trip</span>
      <span>${meta.files_scanned} file${meta.files_scanned === 1 ? '' : 's'}</span><span>${num(meta.rows)} rows</span>
      <span>${meta.cache_hits ? 'warm cache' : 'cold read'}</span>${q}</span></summary>
    <pre class="code">${highlight(meta.shaleql)}</pre>${sampleHtml}`;
}

function rowsTable(el, cols, rows) {
  $(el).innerHTML = `<thead><tr>${cols.map(([h, , r]) => `<th class="${r ? 'r' : ''}">${h}</th>`).join('')}</tr></thead>
    <tbody>${rows.map((row) => `<tr>${cols.map(([, f, r]) => `<td class="${r ? 'r' : ''}">${f(row)}</td>`).join('')}</tr>`).join('')}</tbody>`;
}

function fail(panel, err) {
  $(`#tab-${panel}`).insertAdjacentHTML('afterbegin', `<p class="error">${esc(err.message)}</p>`);
}

// ------------------------------------------------------------------ panels
const panels = {
  async revenue() {
    const d = await api('/api/revenue');
    kpis('#revenue-kpis', [
      ['Firms matched', num(d.kpis.firms)],
      ['2002 revenue', money(d.kpis.revenue_2002)],
      ['Median growth', pct(d.kpis.median_growth)],
      ['Query time', `${d.meta.engine_ms} ms`, 'timing']
    ]);
    insights('#revenue-insights', d.insights);
    const years = [2000, 2001, 2002];
    const totalsByYear = years.map((y) => ({
      year: y,
      revenue: d.rows.reduce((s, r) => s + (r[`rev_${y}`] > 0 ? r[`rev_${y}`] : 0), 0)
    }));
    const growthPts = d.rows
      .filter((r) => r.rev_2001 > 0 && r.rev_2002 > 0)
      .map((r) => ({ x: r.rev_2001, y: (r.rev_2002 / r.rev_2001 - 1) * 100, firm: r.firm }));
    const growthHist = histogram(growthPts.map((p) => p.y), [-100, -50, -25, -10, 0, 10, 25, 50, 100]);

    chart('revenue-years', {
      type: 'bar',
      data: { labels: totalsByYear.map((x) => x.year), datasets: [{ data: totalsByYear.map((x) => x.revenue), backgroundColor: ACCENT, borderRadius: 6 }] },
      options: { scales: { y: { ticks: { callback: (v) => '$' + v / 1e6 + 'M' } } } }
    });
    chart('revenue-hist', {
      type: 'bar',
      data: {
        labels: growthHist.map((b) => (b.to == null ? `≥${b.from}%` : `${b.from}…${b.to}%`)),
        datasets: [{ data: growthHist.map((b) => b.count), backgroundColor: growthHist.map((b) => (b.from < 0 ? '#5a3b2a' : ACCENT)), borderRadius: 6 }]
      }
    });
    chart('revenue-scatter', {
      type: 'scatter',
      data: { datasets: [{ data: growthPts.map((p) => ({ x: p.x, y: Math.max(-100, Math.min(p.y, 300)), firm: p.firm })), backgroundColor: ACCENT_SOFT, borderColor: ACCENT }] },
      options: {
        scales: { x: { type: 'logarithmic', title: { display: true, text: '2001 revenue (log)' }, ticks: { callback: (v) => '$' + Number(v).toLocaleString() } }, y: { title: { display: true, text: 'growth %' } } },
        plugins: { legend: { display: false }, tooltip: { callbacks: { label: (c) => `${c.raw.firm}: ${pct(c.raw.y)}` } } }
      }
    });
    const cols = [['Firm', (r) => esc(r.firm)], ['2001', (r) => money(r.rev_2001), 1], ['2002', (r) => money(r.rev_2002), 1], ['Change', (r) => `<span class="${r.growth_pct >= 0 ? 'up' : 'down'}">${pct(r.growth_pct)}</span>`, 1]];
    rowsTable('#revenue-up', cols, d.movers_up);
    rowsTable('#revenue-down', cols, d.movers_down);
    queryPanel('#revenue-query', d.meta, 'ShaleQL query & execution stats', d.rows);
  },

  async disbursements() {
    const d = await api('/api/disbursements');
    kpis('#disb-kpis', [
      ['Checks', num(d.kpis.checks)],
      ['Total paid', money(d.kpis.total)],
      ['Median check', money(d.kpis.median, 2)],
      ['Query time', `${d.meta.engine_ms} ms`, 'timing']
    ]);
    insights('#disb-insights', d.insights);

    const monthlyMap = {};
    const dayNames = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
    const weekdayMap = { Mon: 0, Tue: 0, Wed: 0, Thu: 0, Fri: 0, Sat: 0, Sun: 0 };
    for (const r of d.rows) {
      const m = String(r.date).slice(0, 7);
      monthlyMap[m] = (monthlyMap[m] || 0) + r.amount;
      const day = dayNames[new Date(`${r.date}T00:00:00Z`).getUTCDay()];
      if (day) weekdayMap[day] += r.amount;
    }
    const monthly = Object.keys(monthlyMap).sort().map((m) => ({ month: m, total: monthlyMap[m] }));
    const weekday = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((day) => ({ day, total: weekdayMap[day] }));

    chart('disb-monthly', {
      type: 'line',
      data: { labels: monthly.map((m) => m.month), datasets: [{ data: monthly.map((m) => m.total), borderColor: ACCENT, backgroundColor: 'rgba(240,163,94,0.12)', fill: true, tension: 0.3, pointRadius: 2 }] },
      options: { scales: { y: { ticks: { callback: (v) => '$' + Number(v).toLocaleString() } } } }
    });
    const digits = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    chart('disb-benford', {
      type: 'bar',
      data: {
        labels: digits,
        datasets: [
          { label: 'Observed', data: digits.map((x) => d.benford.observed[x] * 100), backgroundColor: ACCENT, borderRadius: 4 },
          { label: "Benford's law", type: 'line', data: digits.map((x) => d.benford.expected[x] * 100), borderColor: OK, pointRadius: 3 }
        ]
      },
      options: { plugins: { legend: { display: true, labels: { boxWidth: 10 } } }, scales: { y: { ticks: { callback: (v) => v + '%' } } } }
    });
    chart('disb-weekday', {
      type: 'bar',
      data: { labels: weekday.map((w) => w.day), datasets: [{ data: weekday.map((w) => w.total), backgroundColor: ACCENT, borderRadius: 6 }] },
      options: { scales: { y: { ticks: { callback: (v) => '$' + Number(v).toLocaleString() } } } }
    });
    rowsTable('#disb-outliers', [['Date', (r) => r.date], ['Memo', (r) => esc(r.memo)], ['Amount', (r) => money(r.amount, 2), 1], ['Found at', (r) => `<span class="src">${esc(r.source)}</span>`]], d.outliers);
    queryPanel('#disbursements-query', d.meta, 'ShaleQL query & execution stats', d.rows);
  },

  async training() {
    const d = await api('/api/training');
    kpis('#train-kpis', [
      ['Employers', num(d.kpis.employers)],
      ['People trained', num(d.kpis.trainees)],
      ['Saved', money(d.kpis.saved)],
      ['Query time', `${d.meta.engine_ms} ms`, 'timing']
    ]);
    insights('#train-insights', d.insights);
    const rateHist = histogram(d.rows.map((r) => r.savings_rate), [0, 30, 40, 50, 60, 70]);
    chart('train-hist', {
      type: 'bar',
      data: { labels: rateHist.map((b) => (b.to == null ? `≥${b.from}%` : `${b.from}–${b.to}%`)), datasets: [{ data: rateHist.map((b) => b.count), backgroundColor: ACCENT, borderRadius: 6 }] }
    });
    chart('train-scatter', {
      type: 'scatter',
      data: { datasets: [{ data: d.rows.map((r) => ({ x: Math.max(r.class_participants || 0, 1), y: r.savings_rate, company: r.company_name })), backgroundColor: ACCENT_SOFT, borderColor: ACCENT }] },
      options: {
        scales: { x: { type: 'logarithmic', title: { display: true, text: 'people trained (log)' } }, y: { title: { display: true, text: 'savings rate %' } } },
        plugins: { legend: { display: false }, tooltip: { callbacks: { label: (c) => `${c.raw.company}: ${c.raw.y.toFixed(0)}%` } } }
      }
    });
    rowsTable('#train-top', [['Employer', (r) => esc(r.company)], ['People', (r) => num(r.participants), 1], ['Saved', (r) => money(r.saved), 1], ['Rate', (r) => r.rate + '%', 1]], d.top_savers);
    queryPanel('#training-query', d.meta, 'ShaleQL query & execution stats', d.rows);
  },

  async quality() {
    const d = await api('/api/quality');
    $('#quality-body').innerHTML = d.quarantined.length
      ? `<h3>${d.quarantined.length} file quarantined, ${d.rows} rows let through</h3>
         ${d.quarantined.map((q) => `<div class="quar">${esc(q.reason)}</div>`).join('')}
         <p class="dim small">Quarantined entries identify the failing sheet, row, and column coordinate rather than silently coercing bad strings to <span class="mono">NaN</span> or <span class="mono">0</span>. Switch to the Revenue tab to see the same workbook run in <span class="mono">SEMANTIC</span> mode, which skips malformed rows while preserving passing records.</p>`
      : `<h3>No problems found</h3><p class="dim">Every cell matched its declared type.</p>`;
    queryPanel('#quality-query', d.meta, 'The strict query');
  },

  async files() {
    const files = await api('/api/files');
    const byFolder = files.reduce((m, f) => ((m[f.folder] ||= []).push(f), m), {});
    $('#file-list').innerHTML = Object.entries(byFolder)
      .map(([folder, fs]) => `<li class="folder">${esc(folder)}</li>` + fs.map((f) => `<li><button data-path="${esc(f.path)}">${esc(f.path.split('/').pop())}<span class="dim small">${(f.bytes / 1024).toFixed(0)} KB</span></button></li>`).join(''))
      .join('') || '<li class="dim small">No files yet. Drop some into data/inbox.</li>';
  }
};

async function previewFile(path, btn) {
  document.querySelectorAll('.files-list button').forEach((b) => b.classList.toggle('on', b === btn));
  const box = $('#file-preview');
  box.innerHTML = `<p class="dim">Reading ${esc(path)}…</p>`;
  try {
    const d = await api('/api/files/preview?path=' + encodeURIComponent(path));
    const table = (cols, rows) => `<div class="scroll"><table class="t"><thead><tr>${cols.map((c) => `<th>${esc(c)}</th>`).join('')}</tr></thead>
      <tbody>${rows.map((r) => `<tr>${cols.map((c, i) => `<td>${esc(Array.isArray(r) ? r[i] : r[c])}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
    const extracted = d.extracted
      ? `<h3>Auto-extracted rows <span class="badges"><span class="hot">${d.meta.engine_ms} ms engine</span><span>${num(d.meta.rows)} rows</span></span></h3>${table(d.extracted.columns.map((c) => c.name), d.extracted.rows)}`
      : `<p class="dim small">Auto-extract (<span class="mono">EXTRACT *</span>) couldn't unify every sheet in this workbook: ${esc(d.extract_error)}. Name the columns you want in the playground below instead.</p>`;
    box.innerHTML = `
      <div class="row"><h3>${esc(path)}</h3><span class="badges"><span class="hot">${d.discover_ms} ms to read + map</span><span>${d.sheets.length} sheet${d.sheets.length === 1 ? '' : 's'}</span><span>${d.layouts.length} layout${d.layouts.length === 1 ? '' : 's'}</span></span></div>
      <div class="layouts">${d.layouts.slice(0, 6).map((l) => `<div class="layout"><b>${esc(l.sheet)}</b>: ${l.columns.slice(0, 12).map((c) => `${esc(c.name)} <span class="dim">${c.dtype}${c.nullable ? '?' : ''}</span>`).join(', ')}${l.columns.length > 12 ? ' …' : ''}</div>`).join('')}</div>
      ${extracted}
      ${d.sheets.map((sh) => `<details><summary class="small">Raw sheet <b>${esc(sh.name)}</b> <span class="dim">(${sh.rows} rows × ${sh.cols} cols, first ${sh.preview.length} shown)</span></summary>${table(sh.preview[0]?.map((_, i) => 'C' + (i + 1)) ?? [], sh.preview)}</details>`).join('')}`;
    $('#pg-query').value = `FROM source("./data/${path}")\nMODE SEMANTIC\nEXTRACT *\nLIMIT 50`;
  } catch (e) {
    box.innerHTML = `<p class="error">${esc(e.message)}</p>`;
  }
}

async function runPlayground() {
  const out = $('#pg-out');
  $('#pg-run').disabled = true;
  try {
    const d = await api('/api/query', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ query: $('#pg-query').value }) });
    $('#pg-meta').textContent = `${d.meta.engine_ms} ms engine · ${d.meta.roundtrip_ms} ms round trip · ${d.meta.rows} rows`;
    const cols = d.columns.map((c) => c.name);
    out.innerHTML = `<div class="scroll"><table class="t"><thead><tr>${cols.map((c) => `<th>${esc(c)}</th>`).join('')}</tr></thead>
      <tbody>${d.rows.map((r) => `<tr>${cols.map((c) => `<td>${esc(r[c])}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
  } catch (e) {
    $('#pg-meta').textContent = '';
    out.innerHTML = `<p class="error">${esc(e.message)}</p>`;
  } finally {
    $('#pg-run').disabled = false;
  }
}

async function show(tab) {
  document.querySelectorAll('.tabs button').forEach((b) => b.setAttribute('aria-selected', b.dataset.tab === tab));
  document.querySelectorAll('.panel').forEach((p) => (p.hidden = p.id !== `tab-${tab}`));
  if (!loaded[tab]) {
    loaded[tab] = true;
    try { await panels[tab](); } catch (e) { fail(tab, e); }
  }
}

async function status() {
  try {
    const h = await api('/api/health');
    const ok = h.engine.status === 'ok';
    $('#engine').className = `pill ${ok ? 'ok' : 'off'}`;
    $('#engine').textContent = ok ? `Engine ${h.engine.version} up` : 'Engine down';
    $('#lake').textContent = `${h.files} files · ${(h.bytes / 1e6).toFixed(1)} MB`;
    if (h.public) document.querySelectorAll('[data-local]').forEach((el) => { el.textContent = el.dataset.local; });
  } catch {
    $('#engine').textContent = 'API down';
  }
}

document.addEventListener('DOMContentLoaded', () => {
  document.querySelectorAll('.tabs button').forEach((b) => b.addEventListener('click', () => show(b.dataset.tab)));
  document.querySelectorAll('.rerun').forEach((b) =>
    b.addEventListener('click', async () => {
      b.disabled = true;
      try { await panels[b.dataset.tab](); } catch (e) { fail(b.dataset.tab, e); } finally { b.disabled = false; }
    })
  );
  $('#file-list').addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-path]');
    if (btn) previewFile(btn.dataset.path, btn);
  });
  $('#files-refresh').addEventListener('click', () => { panels.files(); status(); });
  $('#pg-run').addEventListener('click', runPlayground);
  $('#pg-query').addEventListener('keydown', (e) => { if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') { e.preventDefault(); runPlayground(); } });
  status();
  show('revenue');
});
