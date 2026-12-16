const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1920, height: 1080 } });
  await p.goto('file://' + __dirname + '/index.html');
  await p.evaluate(() => document.fonts.ready);
  await p.evaluate(() => {
    render(6.5); document.getElementById('cap').style.display='none';
    const d = document.createElement('div');
    d.innerHTML = `
    <div style="position:absolute;left:50%;top:800px;transform:translate(-50%,-50%);display:flex;align-items:center;gap:26px;padding:22px 40px 22px 24px;border-radius:999px;background:rgba(20,25,35,.92);border:1px solid rgba(240,163,94,.55);box-shadow:0 30px 80px rgba(0,0,0,.6)">
      <div style="width:84px;height:84px;border-radius:50%;background:#F0A35E;display:grid;place-items:center"><svg width="34" height="38" viewBox="0 0 34 38"><path d="M4 2 L32 19 L4 36 Z" fill="#0B0E14"/></svg></div>
      <div style="font:600 34px Inter;color:#ECEDEE;letter-spacing:-.01em">Watch the 2-minute walkthrough<div style="font:400 22px Inter;color:#A9AEB5;margin-top:4px">Messy partner files to a verified answer, no ETL</div></div></div>`;
    document.getElementById('stage').appendChild(d);
  });
  await p.screenshot({ path: __dirname + '/exec_walkthrough_poster.jpg', type: 'jpeg', quality: 88 });
  await b.close();
})();
