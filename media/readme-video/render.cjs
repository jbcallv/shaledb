// Renders readme_hero.mp4 (PNG frames -> H.264) and, with --frames t1 t2 ..., preview PNGs.
const { chromium } = require('playwright');
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const ROOT = path.resolve(__dirname, '../..');
const FPS = 24, W = 1080, H = 620;
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: 1 });
  const errs = []; p.on('pageerror', e => errs.push(e.message));
  await p.goto('file://' + __dirname + '/index.html');
  const svg = fs.readFileSync(path.join(ROOT, 'docs/assets/shaledb-logo.svg'), 'utf8');
  await p.evaluate(s => { document.getElementById('logo').innerHTML = s; }, svg);
  await p.evaluate(() => document.fonts.ready);
  const i = process.argv.indexOf('--frames');
  const j = process.argv.indexOf('--pngdir');
  if (j > -1) {
    // lossless frames at the GIF rate, so static regions stay bit-identical between frames
    const dir = process.argv[j + 1]; fs.mkdirSync(dir, { recursive: true });
    const DUR = await p.evaluate(() => window.DUR), GF = 20;
    for (let n = 0; n < DUR * GF; n++) {
      await p.evaluate(t => render(t), n / GF);
      await p.screenshot({ path: path.join(dir, String(n).padStart(4, '0') + '.png'), type: 'png' });
    }
  } else if (i > -1) {
    for (const t of process.argv.slice(i + 1).map(Number)) {
      await p.evaluate(t => render(t), t);
      await p.screenshot({ path: path.join(__dirname, `preview_${t}.png`), type: 'png' });
    }
  } else {
    const out = path.join(ROOT, 'media/demos/readme_hero.mp4'), tmp = out.replace('.mp4', '.tmp.mp4');
    const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-c:v', 'png', '-framerate', String(FPS), '-i', '-',
      '-c:v', 'libx264', '-preset', 'slow', '-crf', '20', '-tune', 'animation', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', tmp], { stdio: ['pipe', 'inherit', 'inherit'] });
    const done = new Promise((res, rej) => ff.on('exit', c => c === 0 ? res() : rej(new Error('ffmpeg ' + c))));
    const DUR = await p.evaluate(() => window.DUR);
    for (let n = 0; n < DUR * FPS; n++) {
      await p.evaluate(t => render(t), n / FPS);
      const buf = await p.screenshot({ type: 'png' });
      if (!ff.stdin.write(buf)) await new Promise(r => ff.stdin.once('drain', r));
    }
    ff.stdin.end(); await done; fs.renameSync(tmp, out);
    console.log('wrote', out);
  }
  console.log('errors', errs);
  await b.close();
})();
