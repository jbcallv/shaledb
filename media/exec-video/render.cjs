const { chromium } = require('playwright');
const { spawn } = require('child_process');
const fs = require('fs');
const FPS = 30, DUR = 108, SEG = 12;
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1920, height: 1080 } });
  const errs = []; p.on('pageerror', e => errs.push(e.message));
  await p.goto('file://' + __dirname + '/index.html');
  await p.evaluate(() => document.fonts.ready);
  fs.mkdirSync(__dirname + '/seg', { recursive: true });
  const list = [];
  for (let s = 0; s * SEG < DUR; s++) {
    const name = `${__dirname}/seg/s${String(s).padStart(2, '0')}.mp4`;
    list.push(name);
    if (fs.existsSync(name)) continue;
    const tmp = name.replace('.mp4', '.tmp.mp4');
    const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-framerate', String(FPS), '-i', '-',
      '-c:v', 'libx264', '-crf', '18', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', '-r', String(FPS), tmp], { stdio: ['pipe', 'inherit', 'inherit'] });
    const done = new Promise((res, rej) => ff.on('exit', c => c === 0 ? res() : rej(new Error('ffmpeg ' + c))));
    const n0 = s * SEG * FPS, n1 = Math.min(DUR, (s + 1) * SEG) * FPS;
    for (let n = n0; n < n1; n++) {
      await p.evaluate(t => render(t), n / FPS);
      const buf = await p.screenshot({ type: 'jpeg', quality: 92 });
      if (!ff.stdin.write(buf)) await new Promise(r => ff.stdin.once('drain', r));
    }
    ff.stdin.end(); await done; fs.renameSync(tmp, name);
    console.log('segment', s, 'done', new Date().toISOString());
  }
  fs.writeFileSync(__dirname + '/seg/list.txt', list.map(f => `file '${f}'`).join('\n'));
  console.log('errors', errs);
  await b.close();
})();
