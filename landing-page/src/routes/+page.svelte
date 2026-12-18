<script lang="ts">
  // @ts-nocheck
  import { onMount } from 'svelte';
  import '$lib/landing/landing.css';

  let version = $state(0);
  class DCLogic {
    props: any; state: any;
    constructor(props?: any) { this.props = props || {}; this.state = {}; }
    setState(s: any) { Object.assign(this.state, s); version++; }
  }
  class Component extends DCLogic {
    constructor(props) {
      super(props);
      const narrow = false;
      this.state = { feat: 0, team: 'finance', mode: 'strict', install: 'pip', copied: false, video: false, menu: false, narrow, statT: 0 };
      this.cache = null;
      this.heroEl = null;
      this.globeEl = null;
      this.heroRef = (el) => { this.heroEl = el; };
      this.globeRef = (el) => { this.globeEl = el; };
      this.statsRef = (el) => {
        if (this.statsIo) { this.statsIo.disconnect(); this.statsIo = null; }
        if (!el) return;
        let reduce = false;
        try { reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches; } catch (e) {}
        if (reduce || !('IntersectionObserver' in window)) { this.setState({ statT: 1 }); return; }
        this.statsIo = new IntersectionObserver((entries) => {
          if (!entries.some((e) => e.isIntersecting) || this.statsStarted) return;
          this.statsStarted = true;
          const t0 = performance.now(), dur = 1600;
          const step = (now) => {
            const t = Math.min(1, (now - t0) / dur);
            this.setState({ statT: t });
            if (t < 1 && !this.dead) requestAnimationFrame(step);
          };
          requestAnimationFrame(step);
        }, { threshold: 0.35 });
        this.statsIo.observe(el);
      };
    }
  
    componentDidMount() {
      let reduce = false;
      try { reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches; } catch (e) {}
      this.reduce = reduce;
      this.hero = this.makeHero();
      this.globe = this.makeGlobe();
      const loop = (now) => {
        if (this.dead) return;
        this.drawHero(now);
        this.drawGlobe(now);
        if (!this.reduce) this.raf = requestAnimationFrame(loop);
      };
      if (reduce) { setTimeout(() => loop(0), 60); } else { this.raf = requestAnimationFrame(loop); }
      this.startTimer();
      try {
        this.mq = window.matchMedia('(max-width: 720px)');
        this.onMq = () => this.setState({ narrow: this.mq.matches });
        this.mq.addEventListener('change', this.onMq);
        this.onMq();
      } catch (e) {}
    }
  
    componentWillUnmount() {
      this.dead = true;
      try { this.mq.removeEventListener('change', this.onMq); } catch (e) {}
      if (this.raf) cancelAnimationFrame(this.raf);
      if (this.timer) clearInterval(this.timer);
    }
  
    startTimer() {
      if (this.timer) clearInterval(this.timer);
      if (this.reduce) return;
      this.timer = setInterval(() => { if (!this.state.narrow) this.setState({ feat: (this.state.feat + 1) % 4 }); }, 7000);
    }
  
    // ---------- canvas helpers ----------
    fit(canvas, designW, designH) {
      if (!canvas || !canvas.isConnected) return null;
      const w = canvas.offsetWidth, h = canvas.offsetHeight;
      if (!w || !h) return null;
      const dpr = Math.min(2, (window.devicePixelRatio || 1));
      if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
        canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
      }
      const ctx = canvas.getContext('2d');
      return { ctx, w, h, dpr };
    }
  
    rng(seed) { let s = seed; return () => { s = (s * 16807) % 2147483647; return (s - 1) / 2147483646; }; }
  
    bez(c, t) {
      const u = 1 - t;
      return {
        x: u*u*u*c[0].x + 3*u*u*t*c[1].x + 3*u*t*t*c[2].x + t*t*t*c[3].x,
        y: u*u*u*c[0].y + 3*u*u*t*c[1].y + 3*u*t*t*c[2].y + t*t*t*c[3].y,
      };
    }
  
    rr(ctx, x, y, w, h, r) {
      ctx.beginPath(); ctx.moveTo(x + r, y); ctx.arcTo(x + w, y, x + w, y + h, r); ctx.arcTo(x + w, y + h, x, y + h, r);
      ctx.arcTo(x, y + h, x, y, r); ctx.arcTo(x, y, x + w, y, r); ctx.closePath();
    }
  
    // ---------- hero: particle flow ----------
    makeHero() { return { wide: this.heroLayout(false), tall: this.heroLayout(true), last: 0 }; }
  
    heroLayout(tall) {
      const rnd = this.rng(tall ? 29 : 11);
      const L = tall
        ? { W: 400, H: 680, N: { x: 200, y: 290 }, X0: 40, TW: 320, top: 362, rowY: (i) => 436 + i * 38, trayY: 628, core: 0.8 }
        : { W: 1200, H: 560, N: { x: 560, y: 300 }, X0: 860, TW: 310, top: 136, rowY: (i) => 214 + i * 46, trayY: 476, core: 1.2 };
      const N = L.N, X0 = L.X0;
      const sources = [];
      while (sources.length < (tall ? 26 : 34)) {
        let x, y;
        if (tall) { x = 24 + rnd() * 352; y = 86 + rnd() * 100; }
        else {
          x = 30 + rnd() * 380; y = 50 + rnd() * 460;
          const dx = (x - 200) / 210, dy = (y - 290) / 250;
          if (dx * dx + dy * dy > 1.05 || (x > 260 && y > 430)) continue;
        }
        sources.push({ x, y, ph: rnd() * 6.28 });
      }
      if (!tall) sources.push({ x: 170, y: 132, ph: 0, chip: 'a' });
      if (tall) sources.push({ x: 104, y: 84, ph: 0, chip: 'a' });
      sources.push(tall ? { x: 300, y: 84, ph: 0, red: true, chip: 'r' } : { x: 300, y: 470, ph: 0, red: true, chip: 'r' });
      const curveFrom = (s) => tall
        ? [{ x: s.x, y: s.y }, { x: s.x, y: s.y + (N.y - s.y) * 0.6 }, { x: N.x + (s.x - N.x) * 0.15, y: N.y - 70 }, N]
        : [{ x: s.x, y: s.y }, { x: s.x + (N.x - s.x) * 0.55, y: s.y }, { x: N.x - 110, y: N.y + (s.y - N.y) * 0.12 }, N];
      sources.forEach((s) => { s.c = curveFrom(s); });
      const outs = [0, 1, 2, 3, 4].map((i) => tall
        ? [N, { x: N.x, y: N.y + 80 }, { x: 8, y: L.rowY(i) }, { x: X0, y: L.rowY(i) }]
        : [N, { x: N.x + 130, y: N.y }, { x: X0 - 140, y: L.rowY(i) }, { x: X0, y: L.rowY(i) }]);
      const tyc = L.trayY + 24;
      const red = tall
        ? [N, { x: N.x + 60, y: N.y + 60 }, { x: 398, y: tyc }, { x: X0 + L.TW, y: tyc }]
        : [N, { x: N.x + 100, y: N.y + 44 }, { x: X0 - 150, y: tyc }, { x: X0, y: tyc }];
      const sep = tall ? ' ' : ' · ';
      const rows = [
        ['Commercial Auto', '712,500', 'apex' + sep + 'C5'], ['Cyber Liability', '294,000', 'apex' + sep + 'C6'], ['General Liability', '528,000', 'apex' + sep + 'C7'],
        ['Commercial Auto', '496,000', 'beacon' + sep + 'D3'], ['Inland Marine', '143,500', 'beacon' + sep + 'D4'],
      ];
      const parts = [];
      if (this.reduce) {
        for (let i = 0; i < 80; i++) { const s = sources[Math.floor(rnd() * (sources.length - 1))]; parts.push({ c: s.c, t: rnd(), v: 0, stage: 0 }); }
        for (let i = 0; i < 10; i++) parts.push({ c: outs[i % 5], t: rnd(), v: 0, stage: 1, row: i % 5 });
        parts.push({ c: red, t: 0.6, v: 0, stage: 2 });
      }
      return { ...L, tall, sources, outs, red, rows, parts, glow: [0, 0, 0, 0, 0], tray: 0, rnd, absorb: 0 };
    }
  
    drawCore(ctx, x, y, k, t, absorb) {
      // HUD-style core: tick ring, counter-rotating dashed ring, arc segments, wireframe octahedron, glow
      ctx.save(); ctx.translate(x, y); ctx.scale(k, k);
      const g = ctx.createRadialGradient(0, 0, 0, 0, 0, 70);
      g.addColorStop(0, 'rgba(240,163,94,' + (0.22 + 0.18 * absorb).toFixed(3) + ')'); g.addColorStop(0.45, 'rgba(240,163,94,.05)'); g.addColorStop(1, 'rgba(240,163,94,0)');
      ctx.fillStyle = g; ctx.beginPath(); ctx.arc(0, 0, 70, 0, 6.283); ctx.fill();
      // tick ring
      const a0 = t * 0.00015;
      for (let i = 0; i < 72; i++) {
        const a = a0 + (i / 72) * 6.283, major = i % 6 === 0;
        const r1 = 50, r2 = major ? 58 : 54;
        const al = 0.18 + 0.5 * Math.max(0, Math.sin(a * 2 - t * 0.002));
        ctx.strokeStyle = 'rgba(240,163,94,' + al.toFixed(3) + ')'; ctx.lineWidth = major ? 1.4 : 1;
        ctx.beginPath(); ctx.moveTo(Math.cos(a) * r1, Math.sin(a) * r1); ctx.lineTo(Math.cos(a) * r2, Math.sin(a) * r2); ctx.stroke();
      }
      // arc segments
      ctx.lineWidth = 2; ctx.lineCap = 'round';
      for (let i = 0; i < 3; i++) {
        const a = -t * 0.0007 + i * 2.094;
        ctx.strokeStyle = 'rgba(246,185,127,.75)'; ctx.beginPath(); ctx.arc(0, 0, 66, a, a + 0.5); ctx.stroke();
      }
      // dashed ring
      ctx.save(); ctx.rotate(t * 0.0009); ctx.setLineDash([2, 5]); ctx.lineWidth = 1; ctx.strokeStyle = 'rgba(236,237,238,.35)';
      ctx.beginPath(); ctx.arc(0, 0, 40, 0, 6.283); ctx.stroke(); ctx.restore();
      ctx.setLineDash([]);
      // wireframe octahedron
      const V = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
      const E = [[0, 2], [0, 3], [0, 4], [0, 5], [1, 2], [1, 3], [1, 4], [1, 5], [2, 4], [4, 3], [3, 5], [5, 2]];
      const ry = t * 0.0011, rx = 0.55 + Math.sin(t * 0.0004) * 0.25, S = 20 + 3 * absorb;
      const P = V.map(([vx, vy, vz]) => {
        const x1 = vx * Math.cos(ry) + vz * Math.sin(ry), z1 = -vx * Math.sin(ry) + vz * Math.cos(ry);
        const y2 = vy * Math.cos(rx) - z1 * Math.sin(rx), z2 = vy * Math.sin(rx) + z1 * Math.cos(rx);
        return [x1 * S, y2 * S, z2];
      });
      E.forEach(([a, b]) => {
        const z = (P[a][2] + P[b][2]) / 2;
        ctx.strokeStyle = 'rgba(246,185,127,' + (0.35 + 0.5 * (z + 1) / 2).toFixed(3) + ')'; ctx.lineWidth = 1.2;
        ctx.beginPath(); ctx.moveTo(P[a][0], P[a][1]); ctx.lineTo(P[b][0], P[b][1]); ctx.stroke();
      });
      P.forEach((p) => { ctx.fillStyle = 'rgba(255,226,196,' + (0.5 + 0.5 * (p[2] + 1) / 2).toFixed(3) + ')'; ctx.beginPath(); ctx.arc(p[0], p[1], 1.8, 0, 6.283); ctx.fill(); });
      ctx.fillStyle = '#FFE2C4'; ctx.beginPath(); ctx.arc(0, 0, 2.2 + absorb, 0, 6.283); ctx.fill();
      ctx.restore();
    }
  
    drawHero(now) {
      const f = this.fit(this.heroEl, 1200, 560);
      if (!this.hero || !f) return;
      const { ctx, w, h, dpr } = f;
      const H = h > w * 0.9 ? this.hero.tall : this.hero.wide;
      const sc = w / H.W;
      ctx.setTransform(dpr * sc, 0, 0, dpr * sc, 0, 0);
      ctx.clearRect(0, 0, H.W, H.H);
      const time = now || 0;
      const dt = this.hero.last ? Math.min(50, time - this.hero.last) / 16.7 : 1; this.hero.last = time;
      const tall = H.tall, N = H.N, X0 = H.X0;
  
      // dotted ribbons
      const span = tall ? 50 : 120, stepX = tall ? 9 : 11;
      for (let k = 0; k < 3; k++) {
        for (let j = 0; j <= span; j++) {
          const x = -20 + j * stepX;
          const y = (tall ? 240 : 300) + Math.sin(j * (tall ? 0.11 : 0.05) + time * 0.00025 + k * 2.1) * ((tall ? 90 : 150) + k * 40) + (k - 1) * 30;
          const edge = Math.min(1, j / 10, (span - j) / 10);
          ctx.fillStyle = 'rgba(163,169,176,' + (0.08 * edge).toFixed(3) + ')';
          ctx.fillRect(x, y, 1.6, 1.6);
        }
      }
      const curve = (c) => { ctx.beginPath(); ctx.moveTo(c[0].x, c[0].y); ctx.bezierCurveTo(c[1].x, c[1].y, c[2].x, c[2].y, c[3].x, c[3].y); ctx.stroke(); };
      ctx.lineWidth = 1;
      H.sources.forEach((s) => { ctx.strokeStyle = s.red ? 'rgba(248,113,113,.22)' : 'rgba(163,169,176,.09)'; curve(s.c); });
      H.outs.forEach((c, i) => { ctx.strokeStyle = 'rgba(240,163,94,' + (0.16 + H.glow[i] * 0.4).toFixed(3) + ')'; curve(c); });
      ctx.strokeStyle = 'rgba(248,113,113,.25)'; ctx.setLineDash([3, 4]); curve(H.red); ctx.setLineDash([]);
      H.sources.forEach((s) => {
        const a = s.red ? 0.9 : 0.35 + 0.3 * Math.sin(time * 0.002 + s.ph);
        ctx.fillStyle = s.red ? '#F87171' : 'rgba(236,237,238,' + a.toFixed(3) + ')';
        ctx.beginPath(); ctx.arc(s.x, s.y, s.red || s.chip ? 3 : 2, 0, 6.283); ctx.fill();
      });
  
      if (!this.reduce) {
        const rnd = H.rnd;
        if (rnd() < (tall ? 0.4 : 0.55) * dt) { const s = H.sources[Math.floor(rnd() * (H.sources.length - 1))]; H.parts.push({ c: s.c, t: 0, v: 0.0045 + rnd() * 0.004, stage: 0 }); }
        if (rnd() < 0.006 * dt) { const s = H.sources[H.sources.length - 1]; H.parts.push({ c: s.c, t: 0, v: 0.006, stage: 0, red: true }); }
        for (const p of H.parts) {
          p.t += p.v * dt;
          if (p.t >= 1) {
            if (p.stage === 0) {
              H.absorb = Math.min(1, H.absorb + 0.12);
              if (p.red) { p.stage = 2; p.c = H.red; p.t = 0; p.v = 0.007; }
              else if (rnd() < 0.35) { const r = Math.floor(rnd() * 5); p.stage = 1; p.row = r; p.c = H.outs[r]; p.t = 0; p.v = 0.008 + rnd() * 0.003; }
              else p.dead = true;
            } else if (p.stage === 1) { H.glow[p.row] = 1; p.dead = true; }
            else { H.tray = 1; p.dead = true; }
          }
        }
        H.parts = H.parts.filter((p) => !p.dead);
        for (let i = 0; i < 5; i++) H.glow[i] *= Math.pow(0.95, dt);
        H.tray *= Math.pow(0.985, dt);
        H.absorb *= Math.pow(0.9, dt);
      }
      for (const p of H.parts) {
        const a = this.bez(p.c, p.t), b = this.bez(p.c, Math.max(0, p.t - (p.stage ? 0.05 : 0.025)));
        ctx.strokeStyle = p.stage === 2 || p.red ? '#F87171' : p.stage === 1 ? '#F6B97F' : 'rgba(236,237,238,.75)';
        ctx.lineWidth = p.stage ? 2 : 1.4; ctx.lineCap = 'round';
        ctx.beginPath(); ctx.moveTo(b.x, b.y); ctx.lineTo(a.x, a.y); ctx.stroke();
      }
  
      this.drawCore(ctx, N.x, N.y, H.core, time, H.absorb);
  
      // label
      ctx.font = "500 12px 'IBM Plex Mono', monospace";
      try { ctx.letterSpacing = '2px'; } catch (e) {}
      ctx.textAlign = tall ? 'left' : 'center';
      ctx.fillStyle = '#F0A35E';
      ctx.textAlign = 'center';
      const ly = tall ? N.y - 66 : N.y - 104, lw = ctx.measureText('READ · CHECK · TRACE').width + 22;
      ctx.fillStyle = 'rgba(8,9,11,.85)'; this.rr(ctx, N.x - lw / 2, ly - 17, lw, 26, 6); ctx.fill();
      ctx.fillStyle = '#F0A35E'; ctx.fillText('READ · CHECK · TRACE', N.x + 1, ly);
      try { ctx.letterSpacing = '0px'; } catch (e) {}
  
      if (tall) {
        const chipT = (x, a, b, red) => {
          ctx.font = "400 11px 'IBM Plex Mono', monospace";
          const cw = 172;
          ctx.fillStyle = red ? '#150D0E' : '#0E1013'; ctx.strokeStyle = red ? '#4A2226' : '#2A2E35'; ctx.lineWidth = 1;
          this.rr(ctx, x, 12, cw, 44, 8); ctx.fill(); ctx.stroke();
          ctx.textAlign = 'left'; ctx.fillStyle = '#ECEDEE'; ctx.fillText(a, x + 10, 30);
          ctx.fillStyle = red ? '#F87171' : '#80868E'; ctx.font = "400 10px 'IBM Plex Mono', monospace"; ctx.fillText(b, x + 10, 46);
        };
        ctx.strokeStyle = 'rgba(163,169,176,.35)'; ctx.lineWidth = 1; ctx.setLineDash([2, 3]);
        ctx.beginPath(); ctx.moveTo(104, 56); ctx.lineTo(104, 81); ctx.moveTo(300, 56); ctx.lineTo(300, 81); ctx.stroke(); ctx.setLineDash([]);
        chipT(18, 'apex_bordereau.xlsx', 'header on row 4', false);
        chipT(210, 'corrupt_upload.xlsx', 'Σ 310,000 ≠ 999,999', true);
      }
      if (!tall) {
        const chip = (x, y, a, b, red) => {
          ctx.font = "400 12px 'IBM Plex Mono', monospace";
          const cw = Math.max(ctx.measureText(a).width, ctx.measureText(b).width) + 24;
          ctx.fillStyle = red ? '#150D0E' : '#0E1013'; ctx.strokeStyle = red ? '#4A2226' : '#2A2E35'; ctx.lineWidth = 1;
          this.rr(ctx, x, y, cw, 46, 8); ctx.fill(); ctx.stroke();
          ctx.textAlign = 'left'; ctx.fillStyle = '#ECEDEE'; ctx.fillText(a, x + 12, y + 19);
          ctx.fillStyle = red ? '#F87171' : '#80868E'; ctx.font = "400 11px 'IBM Plex Mono', monospace"; ctx.fillText(b, x + 12, y + 36);
        };
        ctx.strokeStyle = 'rgba(163,169,176,.35)'; ctx.lineWidth = 1; ctx.setLineDash([2, 3]);
        ctx.beginPath(); ctx.moveTo(170, 106); ctx.lineTo(170, 129); ctx.moveTo(300, 473); ctx.lineTo(300, 492); ctx.stroke(); ctx.setLineDash([]);
        chip(70, 60, 'mga_apex_bordereau.xlsx', 'Q4_Bordereau · header on row 4', false);
        chip(120, 492, 'mga_corrupt_upload.xlsx', 'Σ 310,000 ≠ total 999,999', true);
      }
  
      // result table, same coordinate space as the curves
      const TW = H.TW, top = H.top, bottom = H.rowY(4) + (tall ? 28 : 30);
      const cLoss = tall ? 212 : 190, cSrc = tall ? 226 : 206, cDot = tall ? 306 : 292;
      ctx.fillStyle = '#0E1013'; ctx.strokeStyle = '#2A2E35'; ctx.lineWidth = 1; this.rr(ctx, X0, top, TW, bottom - top, 12); ctx.fill(); ctx.stroke();
      ctx.textAlign = 'left'; ctx.fillStyle = '#ECEDEE'; ctx.font = "500 14px 'IBM Plex Sans', sans-serif"; ctx.fillText('Partner losses', X0 + 18, top + 28);
      ctx.textAlign = 'right'; ctx.fillStyle = '#F0A35E'; ctx.font = "400 12px 'IBM Plex Mono', monospace"; ctx.fillText('4 ms', X0 + TW - 18, top + 28);
      ctx.strokeStyle = '#1E2127'; ctx.beginPath(); ctx.moveTo(X0, top + 42); ctx.lineTo(X0 + TW, top + 42); ctx.stroke();
      ctx.fillStyle = '#5C626A'; ctx.font = "400 10px 'IBM Plex Mono', monospace";
      ctx.textAlign = 'left'; ctx.fillText('PROGRAM', X0 + 18, top + 58); ctx.textAlign = 'right'; ctx.fillText('LOSSES', X0 + cLoss, top + 58); ctx.textAlign = 'left'; ctx.fillText('SOURCE', X0 + cSrc, top + 58);
      const rh = tall ? 32 : 34;
      H.rows.forEach((r, i) => {
        const y = H.rowY(i), g = H.glow[i];
        if (g > 0.02) { ctx.fillStyle = 'rgba(240,163,94,' + (0.12 * g).toFixed(3) + ')'; ctx.fillRect(X0 + 1, y - rh / 2, TW - 2, rh); }
        ctx.fillStyle = '#F0A35E'; ctx.beginPath(); ctx.arc(X0, y, 3, 0, 6.283); ctx.fill();
        ctx.textAlign = 'left'; ctx.fillStyle = '#ECEDEE'; ctx.font = "400 13px 'IBM Plex Sans', sans-serif"; ctx.fillText(r[0], X0 + 18, y + 4.5);
        ctx.textAlign = 'right'; ctx.font = "400 13px 'IBM Plex Mono', monospace"; ctx.fillText(r[1], X0 + cLoss, y + 4.5);
        ctx.textAlign = 'left'; ctx.fillStyle = '#80868E'; ctx.font = "400 11px 'IBM Plex Mono', monospace"; ctx.fillText(r[2], X0 + cSrc, y + 4);
        ctx.fillStyle = g > 0.3 ? '#4ADE80' : 'rgba(74,222,128,.45)'; ctx.beginPath(); ctx.arc(X0 + cDot, y, 3.5, 0, 6.283); ctx.fill();
      });
      const ty = H.trayY, tg = H.tray;
      ctx.fillStyle = 'rgba(248,113,113,' + (0.06 + 0.1 * tg).toFixed(3) + ')'; ctx.strokeStyle = 'rgba(248,113,113,' + (0.3 + 0.4 * tg).toFixed(3) + ')';
      this.rr(ctx, X0, ty, TW, 48, 10); ctx.fill(); ctx.stroke();
      ctx.fillStyle = '#F87171'; ctx.beginPath(); ctx.arc(X0 + 20, ty + 24, 4, 0, 6.283); ctx.fill();
      ctx.textAlign = 'left'; ctx.font = "500 12px 'IBM Plex Mono', monospace"; try { ctx.letterSpacing = '1.5px'; } catch (e) {}
      ctx.fillText('HELD FOR REVIEW', X0 + 34, ty + 28); try { ctx.letterSpacing = '0px'; } catch (e) {}
      ctx.textAlign = 'right'; ctx.fillStyle = '#80868E'; ctx.font = "400 11px 'IBM Plex Mono', monospace"; ctx.fillText(tall ? 'mga_corrupt_upload' : '1 file', X0 + TW - 18, ty + 28);
    }
  
    // ---------- globe ----------
    makeGlobe() {
      const fib = (n, off) => {
        const pts = [], ga = Math.PI * (3 - Math.sqrt(5));
        for (let i = 0; i < n; i++) {
          const y = 1 - (2 * (i + 0.5)) / n, r = Math.sqrt(1 - y * y), th = i * ga + off;
          pts.push([Math.cos(th) * r, y, Math.sin(th) * r]);
        }
        return pts;
      };
      const bad = new Set([37, 142, 233, 318, 401, 512, 618, 707, 803, 921]);
      return { surface: fib(7000, 0.7), books: fib(1000, 0), bad };
    }
  
    drawGlobe(now) {
      const G = this.globe; const f = this.fit(this.globeEl, 600, 600);
      if (!G || !f) return;
      const { ctx, w, h, dpr } = f;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      const cx = w * 0.46, cy = h * 0.52, R = Math.min(w, h) * 0.38;
      const a = (now || 0) * 0.00012, tilt = -0.4;
      const ca = Math.cos(a), sa = Math.sin(a), ct = Math.cos(tilt), st = Math.sin(tilt);
      const proj = (p) => {
        const x1 = p[0] * ca + p[2] * sa, z1 = -p[0] * sa + p[2] * ca;
        const y2 = p[1] * ct - z1 * st, z2 = p[1] * st + z1 * ct;
        return [cx + x1 * R, cy + y2 * R, z2];
      };
      const glow = ctx.createRadialGradient(cx, cy, R * 0.6, cx, cy, R * 1.25);
      glow.addColorStop(0, 'rgba(240,163,94,0)'); glow.addColorStop(0.75, 'rgba(240,163,94,.05)'); glow.addColorStop(1, 'rgba(240,163,94,0)');
      ctx.fillStyle = glow; ctx.fillRect(0, 0, w, h);
      ctx.strokeStyle = 'rgba(236,237,238,.06)'; ctx.lineWidth = 1; ctx.beginPath(); ctx.arc(cx, cy, R + 1, 0, 6.283); ctx.stroke();
      const s1 = Math.max(1, R / 190);
      for (const p of G.surface) {
        const q = proj(p); const al = q[2] > 0 ? 0.1 + 0.32 * q[2] : 0.035;
        ctx.fillStyle = 'rgba(163,169,176,' + al.toFixed(3) + ')'; ctx.fillRect(q[0], q[1], s1, s1);
      }
      const s2 = Math.max(1.8, R / 110);
      const reds = [];
      G.books.forEach((p, i) => {
        const q = proj(p);
        if (G.bad.has(i)) { reds.push(q); return; }
        const al = q[2] > 0 ? 0.4 + 0.6 * q[2] : 0.1;
        ctx.fillStyle = 'rgba(236,237,238,' + al.toFixed(3) + ')'; ctx.fillRect(q[0] - s2 / 2, q[1] - s2 / 2, s2, s2);
      });
      // quarantine anchor
      const ax = w * 0.9, ay = h * 0.12;
      const pul = 0.5 + 0.5 * Math.sin((now || 0) * 0.004);
      reds.forEach((q) => {
        if (q[2] > -0.1) {
          ctx.strokeStyle = 'rgba(248,113,113,' + (0.12 + 0.25 * Math.max(0, q[2])).toFixed(3) + ')'; ctx.lineWidth = 1;
          ctx.beginPath(); ctx.moveTo(q[0], q[1]); ctx.quadraticCurveTo((q[0] + ax) / 2 + 30, Math.min(q[1], ay) - 40, ax, ay); ctx.stroke();
        }
        const front = q[2] > 0;
        ctx.fillStyle = front ? 'rgba(248,113,113,' + (0.18 * pul).toFixed(3) + ')' : 'rgba(248,113,113,0)';
        ctx.beginPath(); ctx.arc(q[0], q[1], 9, 0, 6.283); ctx.fill();
        ctx.fillStyle = front ? '#F87171' : 'rgba(248,113,113,.35)';
        ctx.beginPath(); ctx.arc(q[0], q[1], front ? 3.4 : 2.2, 0, 6.283); ctx.fill();
      });
      ctx.fillStyle = '#F87171'; ctx.beginPath(); ctx.arc(ax, ay, 5, 0, 6.283); ctx.fill();
      ctx.strokeStyle = 'rgba(248,113,113,' + (0.5 * (1 - pul)).toFixed(3) + ')'; ctx.beginPath(); ctx.arc(ax, ay, 5 + 10 * pul, 0, 6.283); ctx.stroke();
      ctx.font = "500 " + Math.max(10, Math.round(w / 52)) + "px 'IBM Plex Mono', monospace"; ctx.textAlign = 'right';
      try { ctx.letterSpacing = '1.5px'; } catch (e) {}
      ctx.fillStyle = '#F87171'; ctx.fillText('HELD FOR REVIEW', ax - 14, ay - 8);
      ctx.fillStyle = '#80868E'; ctx.fillText('10 / 10', ax - 14, ay + 12);
      try { ctx.letterSpacing = '0px'; } catch (e) {}
    }
  
    // ---------- pixel numbers ----------
    pixel(text, cell, on, off, height) {
      const G = {
        '0': ['01110','10001','10011','10101','11001','10001','01110'], '1': ['00100','01100','00100','00100','00100','00100','01110'],
        '2': ['01110','10001','00001','00010','00100','01000','11111'], '3': ['11110','00001','00001','01110','00001','00001','11110'],
        '4': ['00010','00110','01010','10010','11111','00010','00010'], '5': ['11111','10000','11110','00001','00001','10001','01110'],
        '6': ['00110','01000','10000','11110','10001','10001','01110'], '7': ['11111','00001','00010','00100','01000','01000','01000'],
        '8': ['01110','10001','10001','01110','10001','10001','01110'], '9': ['01110','10001','10001','01111','00001','00010','01100'],
        '.': ['0','0','0','0','0','0','1'], ',': ['00','00','00','00','00','01','10'], '/': ['00001','00010','00010','00100','01000','01000','10000'],
        '$': ['00100','01111','10100','01110','00101','11110','00100'], 'm': ['00000','00000','11010','10101','10101','10101','10101'],
        's': ['00000','00000','01111','10000','01110','00001','11110'], ' ': ['00','00','00','00','00','00','00'],
      };
      const rects = []; let x = 0;
      for (const ch of text) {
        const g = G[ch] || G[' '];
        g.forEach((row, r) => row.split('').forEach((b, c) => {
          if (b === '1' || off) rects.push({ x: (x + c) * cell, y: r * cell, s: cell - 1, f: b === '1' ? on : off });
        }));
        x += g[0].length + 1;
      }
      const W = (x - 1) * cell, H = 7 * cell;
      return { rects, vb: '0 0 ' + W + ' ' + H, style: 'display: block; height: ' + height + 'px; width: auto; max-width: 100%' };
    }
  
    icon(rows, cell, on) {
      const rects = [];
      rows.forEach((row, r) => row.split('').forEach((b, c) => { if (b === '1') rects.push({ x: c * cell, y: r * cell, s: cell - 1, f: on }); }));
      return { rects, vb: '0 0 ' + rows[0].length * cell + ' ' + rows.length * cell, style: 'display: block; height: 28px; width: auto; max-width: 40px' };
    }
  
    // ---------- connector grid ----------
    routePath(cells) {
      const P = cells.map(([c, r]) => [c * 80 + 40, r * 80 + 40]);
      if (cells[0][0] < 0) P[0][0] = 0;
      if (cells[0][1] < 0) P[0][1] = 0;
      let d = 'M' + P[0][0] + ' ' + P[0][1];
      const R = 14;
      for (let i = 1; i < P.length - 1; i++) {
        const [px, py] = P[i - 1], [x, y] = P[i], [nx, ny] = P[i + 1];
        const ix = Math.sign(x - px), iy = Math.sign(y - py), ox = Math.sign(nx - x), oy = Math.sign(ny - y);
        d += ' L' + (x - ix * R) + ' ' + (y - iy * R) + ' Q' + x + ' ' + y + ' ' + (x + ox * R) + ' ' + (y + oy * R);
      }
      const L = P[P.length - 1];
      return d + ' L' + L[0] + ' ' + L[1];
    }
  
    statics() {
      if (this.cache) return this.cache;
      const tile = ([c, r, glyph, name, color], out) => ({ tr: 'translate(' + c * 80 + ' ' + r * 80 + ')', glyph, name, color, stroke: out ? 'rgba(240,163,94,.55)' : '#2A2E35' });
      const lines = (cols, rows) => { let d = ''; for (let c = 0; c <= cols; c++) d += 'M' + c * 80 + ' 0V' + rows * 80; for (let r = 0; r <= rows; r++) d += 'M0 ' + r * 80 + 'H' + cols * 80; return d; };
      const SRC = {
        xlsx: ['.xlsx', 'Excel', '#6FCF97'], csv: ['.csv', 'CSV', '#A3A9B0'], pdf: ['.pdf', 'PDF', '#E8826E'], docx: ['.docx', 'Word', '#8FB8DE'],
        jpg: ['.jpg', 'Scans', '#C9A2E8'], pptx: ['.pptx', 'PowerPoint', '#E8A06E'], gdrive: ['gdrive', 'Drive', '#9FD4B5'], s3: ['s3', 'Amazon S3', '#F0A35E'],
        dbx: ['dbx', 'Dropbox', '#8FB8DE'], sp: ['sp', 'SharePoint', '#6FB6C9'], gs: ['gs', 'Cloud Storage', '#C9A2E8'], od: ['od', 'OneDrive', '#8FB8DE'],
        json: ['.json', 'JSON', '#A3A9B0'], pg: ['pg://', 'Postgres in', '#8FB8DE'], into: ['INTO', 'Postgres', '#F0A35E'], mcp: ['MCP', 'AI agents', '#F0A35E'],
      };
      const place = (spec) => spec.map(([k, c, r]) => tile([c, r, ...SRC[k]], k === 'into' || k === 'mcp'));
      const gridW = {
        lines: lines(15, 5),
        routes: [
          { d: this.routePath([[-1, 1], [4, 1], [4, 3], [9, 3], [9, 1], [14, 1]]), cls: 'flowA' },
          { d: this.routePath([[2, 4], [2, 2], [6, 2], [6, 4], [11, 4], [11, 3], [14, 3]]), cls: 'flowB' },
          { d: this.routePath([[7, 0], [12, 0], [12, 1], [14, 1]]), cls: 'flowC' },
        ],
        tiles: place([['pptx', 0, 1], ['xlsx', 2, 1], ['csv', 4, 1], ['od', 3, 2], ['pdf', 2, 4], ['docx', 6, 2], ['jpg', 6, 4], ['pg', 8, 4],
          ['gdrive', 9, 3], ['s3', 9, 1], ['dbx', 7, 0], ['sp', 10, 0], ['json', 12, 0], ['gs', 11, 3], ['into', 14, 1], ['mcp', 14, 3]]),
      };
      const gridN = {
        lines: lines(5, 8),
        routes: [
          { d: this.routePath([[0, -1], [0, 3], [1, 3], [1, 7]]), cls: 'flowA' },
          { d: this.routePath([[4, 0], [4, 2], [3, 2], [3, 7]]), cls: 'flowB' },
          { d: this.routePath([[2, 0], [2, 4], [1, 4], [1, 7]]), cls: 'flowC' },
        ],
        tiles: place([['xlsx', 0, 0], ['s3', 0, 3], ['dbx', 4, 0], ['gs', 4, 2], ['pg', 3, 5], ['pdf', 2, 0], ['jpg', 2, 4], ['into', 1, 7], ['mcp', 3, 7]]),
      };
      const statDefs = [
        ['1,000', 'Workbooks', 'in the public benchmark, five different templates', '#22170C', '#F0A35E', 'rgba(240,163,94,.08)', '#ECEDEE'],
        ['10/10', 'Corrupted files', 'caught and held for review, zero false passes', '#221015', '#F87171', 'rgba(248,113,113,.08)', '#ECEDEE'],
        ['258.5', 'First query, ms', 'to read and index every one of the 1,000 files', '#0E1A2E', '#8FB8DE', 'rgba(143,184,222,.08)', '#ECEDEE'],
        ['$0', 'Token cost', 'no model calls to read, check or trace', '#0F2419', '#7FD1A0', 'rgba(127,209,160,.08)', '#ECEDEE'],
      ];
      const stats = statDefs.map(([value, label, caption, bg, on, off, txt]) => ({
        value, label, caption, on, off,
        box: 'min-height: 280px; padding: 26px; box-sizing: border-box; border-radius: 16px; background: ' + bg + '; display: flex; flex-direction: column',
        lblStyle: "font: 500 12px 'IBM Plex Mono', monospace; letter-spacing: .14em; text-transform: uppercase; color: " + (txt === '#1A1206' ? 'rgba(26,18,6,.7)' : '#A3A9B0'),
        capStyle: 'margin: 16px 0 0; font-size: 15px; line-height: 1.45; color: ' + (txt === '#1A1206' ? 'rgba(26,18,6,.8)' : '#A3A9B0'),
      }));
      const ICON = {
        box: ['1111111111', '1000000001', '1011100001', '1000000001', '1111111111', '1000000001', '1011100001', '1000000001', '1111111111'],
        lock: ['0011111100', '0100000010', '0100000010', '0100000010', '1111111111', '1000000001', '1000110001', '1000110001', '1111111111'],
        noai: ['0011111100', '0100000110', '1000001101', '1000011001', '1000110001', '1001100001', '1011000001', '0110000010', '0011111100'],
        code: ['00100010100', '01000100010', '10000100001', '01001000010', '00101000100'],
      };
      const secRows = [
        ['box', 'Runs inside your network', 'One binary in your VPC or on-prem, next to the files. Or let us host it on Shale Cloud.'],
        ['lock', 'Read-only by design', 'S3 through an IAM role you control. Drive and SharePoint with read scopes. No shared keys.'],
        ['noai', 'No third-party AI', 'Nothing is sent to a model provider to be read, so there is no data processing agreement to negotiate.'],
        ['code', 'Source you can audit', 'The engine is Apache-2.0 on GitHub. Your security team can read every line that touches your data.'],
      ].map(([k, title, text]) => ({ title, text, pix: this.icon(ICON[k], 3, '#F0A35E') }));
      const msPix = this.pixel('42ms', 9, '#F0A35E', 'rgba(240,163,94,.08)', 96);
      const fin = [['Commercial Auto', 1870000, 1208500], ['General Liability', 960000, 528000], ['Cyber Liability', 840000, 294000], ['Inland Marine', 410000, 143500]]
        .map(([label, p, l], i) => ({
          label, lossTxt: l.toLocaleString('en-US'), ratio: (l / p * 100).toFixed(1) + '%',
          txt: 'position: absolute; top: 5px; left: calc(' + (l / 1870000 * 100).toFixed(2) + '% + 10px); font-size: 11.5px; color: #ECEDEE; white-space: nowrap; animation: appear .4s ' + (0.8 + i * 0.08) + 's both',
          prem: 'position: absolute; left: 0; top: 0; bottom: 0; width: ' + (p / 1870000 * 100).toFixed(2) + '%; background: #2A2E35; border-radius: 3px; transform-origin: left; animation: grow .7s ' + (i * 0.08) + 's cubic-bezier(.4,0,.2,1) both',
          loss: 'position: absolute; left: 0; top: 0; bottom: 0; width: ' + (l / 1870000 * 100).toFixed(2) + '%; background: #F0A35E; border-radius: 3px; transform-origin: left; animation: grow .7s ' + (0.3 + i * 0.08) + 's cubic-bezier(.4,0,.2,1) both',
        }));
      const ops = [['Midwest Cold Chain', 12480, 'Q1_payables_rev2.xlsx · B14'], ['Redwood Packaging', 11206.25, 'redwood_0322.pdf · p2'], ['Cascade Paper Co.', 9312.75, 'inv_0412.pdf · p1'], ['Harbor Steel Works', 7940, 'harbor_mar.xlsx · D8'], ['Great Lakes Freight', 7276.5, 'greatlakes.xlsx · C21']]
        .map(([label, a, src], i) => ({
          label, src, amt: '$' + a.toLocaleString('en-US', { minimumFractionDigits: 2 }),
          bar: 'flex: none; height: 14px; width: ' + (a / 12480 * 62).toFixed(1) + '%; background: #F0A35E; border-radius: 2px; transform-origin: left; animation: grow .6s ' + (i * 0.08) + 's cubic-bezier(.4,0,.2,1) both',
        }));
      this.cache = { gridW, gridN, stats, secRows, msPix, fin, ops };
      return this.cache;
    }
  
    renderVals() {
      const S = this.statics();
      const FEATS = [
        ['Reads any layout', 'Every partner sends a different template. You get one table.', 'Three files, three layouts', 'no mapping file'],
        ['Checks every total', 'If a file\u2019s rows don\u2019t add up to its own total, it\u2019s held, not reported.', 'TotalCheck', 'runs on every file'],
        ['Traces every number', 'Every figure links back to its file, sheet and cell.', 'Provenance', 'cell-level'],
        ['Answers in milliseconds', 'The first read builds an index. Everything after is near-instant.', 'Benchmark · 1,000 workbooks', 'no model calls'],
      ];
      const fi = this.state.feat;
      const feats = FEATS.map(([title, text], i) => ({
        title, text, on: i === fi, inline: i === fi && this.state.narrow, cls: 'feat-item' + (i === fi ? ' feat-on' : ''),
        pick: () => { this.setState({ feat: i }); this.startTimer(); },
      }));
      const TEAMS = {
        finance: { label: 'Finance', who: 'CFOs and controllers', q: 'What\u2019s our loss ratio by program, across every partner?', foot: 'Real query across three partner workbooks. One upload was held because its total didn\u2019t match.' },
        ops: { label: 'Operations', who: 'COOs and ops leads', q: 'What did we pay each vendor in March?', foot: 'Sample workspace: 412 invoices in Google Drive.' },
        audit: { label: 'Audit', who: 'Audit and compliance', q: 'Where does Commercial Auto\u2019s 1,208,500 come from?', foot: '' },
        ai: { label: 'Data and AI', who: 'CTOs and data teams', q: 'Give our agents checked numbers, not raw PDFs.', foot: '' },
      };
      const team = this.state.team, t = TEAMS[team];
      const teams = Object.entries(TEAMS).map(([id, v]) => ({
        label: v.label, who: v.who, on: id === team, inline: id === team && this.state.narrow, cls: 'team-item' + (id === team ? ' team-on' : ''),
        titleStyle: 'font-size: 17px; font-weight: 500; color: ' + (id === team ? '#ECEDEE' : '#80868E'),
        pick: () => this.setState({ team: id }),
      }));
      const MODES = [
        { id: 'strict', label: 'Strict', file: 'vendor_invoices.shql', text: 'Stops on anything that doesn\u2019t add up. Use it when the numbers go into your books.' },
        { id: 'semantic', label: 'Semantic', file: 'discover_lake.shql', text: 'Skims thousands of files you\u2019ve never opened and skips the ones that don\u2019t fit.' },
        { id: 'quarantine', label: 'Quarantine', file: 'receipts_quarantine.shql', text: 'Sets bad files aside and keeps going, so one broken file never stops the run.' },
      ];
      const seg = (on) => "min-height: 40px; padding: 0 16px; border: 0; border-radius: 7px; cursor: pointer; font: " + (on ? 600 : 400) + " 15px 'IBM Plex Sans', sans-serif; background: " + (on ? '#1E2127' : 'transparent') + '; color: ' + (on ? '#ECEDEE' : '#80868E');
      const cm = MODES.find((m) => m.id === this.state.mode);
      const INSTALLS = [
        { id: 'pip', label: 'pip', cmd: 'pip install shaledb' },
        { id: 'docker', label: 'Docker', cmd: 'docker pull ghcr.io/jbcallv/shaledb' },
        { id: 'source', label: 'Source', cmd: 'cargo build --release --bin shale' },
      ];
      const curInstall = INSTALLS.find((m) => m.id === this.state.install) || INSTALLS[0];
      const PLANS = [
        { name: 'Developer', price: 'Free', per: '', blurb: 'The open-source engine on your own machine.', cta: 'Get started', href: 'https://docs.shaledb.com/docs/installation', btn: 'btn btn-s', cls: '' },
        { name: 'Shale Cloud', price: '$99', per: ' / mo, from', blurb: 'We host and run it. Connect a drive and go.', cta: 'Start Shale Cloud', href: 'https://dashboard.shaledb.com', btn: 'btn btn-p', cls: 'c2' },
        { name: 'Enterprise', price: 'Custom', per: '', blurb: 'In your cloud, for regulated teams and big volumes.', cta: 'Book a call', href: 'https://eximotech.zohobookings.com/4939300000000042045', btn: 'btn btn-s', cls: '' },
      ];
      const Y = '\u25A0', N = '\u2013';
      const ROWS = [
        ['Every file type and database', Y, Y, Y], ['Totals checking and source tracking', Y, Y, Y], ['CLI, HTTP API and MCP', Y, Y, Y],
        ['Hosted for you', N, Y, 'Optional'], ['Drive, Dropbox, S3 and GCS sync', N, Y, Y], ['Quarantine inbox and re-run', N, Y, Y],
        ['Scheduled Postgres syncs', N, Y, Y], ['Your VPC or on-prem', 'Self-run', N, Y], ['SSO, audit logs, SharePoint, OneDrive', N, N, Y], ['Support', 'GitHub', 'Email', 'Dedicated + SLA'],
      ];
      const planCards = PLANS.map((p, i) => ({
        ...p,
        box: 'padding: 24px; border-radius: 16px; display: flex; flex-direction: column; gap: 10px; border: 1px solid ' + (i === 1 ? 'rgba(240,163,94,.4)' : '#1E2127') + '; background: ' + (i === 1 ? '#0E1013' : '#0B0C0F'),
        items: ROWS.filter((r) => r[i + 1] !== N).map((r) => (r[i + 1] === Y ? r[0] : r[0] + ': ' + r[i + 1])),
      }));
      const narrow = this.state.narrow;
      const p = this.state.statT;
      const ease = 1 - Math.pow(1 - p, 3);
      const countTo = (v) => {
        if (v === '1,000') return Math.round(1000 * ease).toLocaleString('en-US');
        if (v === '10/10') return Math.round(10 * ease) + '/10';
        if (v === '258.5') return (258.5 * ease).toFixed(1);
        return v;
      };
      const stats = S.stats.map((st) => ({ ...st, pix: this.pixel(countTo(st.value), 6, st.on, st.off, 64) }));
      const A = narrow
        ? { vb: '0 0 304 446', tTable: 'translate(-360 244)', tR1: 'translate(0 34)', tR2: 'translate(0 -34)',
            p1: 'M292 89 H296 Q302 89 302 95 V377 Q302 383 296 383 H268', p2: 'M292 221 Q298 221 298 227 V343 Q298 349 292 349 H268' }
        : { vb: '0 0 640 264', tTable: 'translate(0 40)', tR1: 'translate(0 0)', tR2: 'translate(0 0)',
            p1: 'M292 89 C332 89 332 145 372 145', p2: 'M292 221 C340 221 326 179 372 179' };
      const B = narrow ? { vb: '0 0 314 724', t1: 'translate(-8 0)', t2: 'translate(-318 356)' } : { vb: '0 0 640 380', t1: 'translate(0 0)', t2: 'translate(0 0)' };
      const priceRows = ROWS.map(([label, ...vals]) => ({
        label,
        cells: vals.map((v, i) => ({
          v, cls: i === 1 ? 'c2' : '',
          style: v === Y ? 'color: #F0A35E; font-size: 12px' : v === N ? 'color: #3A3F47' : 'color: #ECEDEE; font-size: 14px',
        })),
      }));
      return {
        ...S, stats,
        heroRef: this.heroRef, globeRef: this.globeRef, statsRef: this.statsRef,
        wide: !narrow,
        feats, isA: fi === 0, isB: fi === 1, isCw: fi === 2 && !narrow, isCn: fi === 2 && narrow, isD: fi === 3, A, B,
        featTag: FEATS[fi][2], featMeta: FEATS[fi][3],
        teams, cur: { ...t, isFin: team === 'finance', isOps: team === 'ops', isAudW: team === 'audit' && !narrow, isAudN: team === 'audit' && narrow, isAI: team === 'ai' },
        menu: this.state.menu, menuIcon: this.state.menu ? 'M4 4l10 10M14 4L4 14' : 'M2 5h14M2 9h14M2 13h14',
        toggleMenu: () => this.setState({ menu: !this.state.menu }), closeMenu: () => this.setState({ menu: false }),
        menuLinks: [['Product', '#how'], ['Use cases', '#teams'], ['Security', '#security'], ['Pricing', '#pricing'], ['Docs', 'https://docs.shaledb.com']].map(([label, href]) => ({ label, href })),
        modes: MODES.map((m) => ({ ...m, on: m.id === this.state.mode, tabStyle: seg(m.id === this.state.mode), pick: () => this.setState({ mode: m.id }) })),
        modeText: cm.text, fileName: cm.file, isStrict: cm.id === 'strict', isSemantic: cm.id === 'semantic', isQuarantine: cm.id === 'quarantine',
        copyLabel: this.state.copied ? 'Copied' : 'Copy',
        installs: INSTALLS.map((m) => ({ ...m, on: m.id === this.state.install, tabStyle: seg(m.id === this.state.install), pick: () => this.setState({ install: m.id, copied: false }) })),
        installCmd: curInstall.cmd,
        copy: () => { try { navigator.clipboard.writeText(curInstall.cmd); } catch (e) {} this.setState({ copied: true }); setTimeout(() => this.setState({ copied: false }), 1600); },
        plans: PLANS, priceRows, planCards,
        video: this.state.video, openVideo: () => this.setState({ video: true }), closeVideo: () => this.setState({ video: false }),
      };
    }
  }

  const c = new Component({});
  const vals = $derived.by(() => { version; return c.renderVals(); });
  function ref(node: HTMLElement, fn: (el: HTMLElement | null) => void) {
    fn(node);
    return { destroy() { fn(null); } };
  }
  onMount(() => { c.componentDidMount(); return () => c.componentWillUnmount(); });

  const HOME_FAQS = [
    {
      q: 'What is ShaleDB and how does it query spreadsheets without ETL?',
      a: 'ShaleDB is a zero-ETL query and verification engine written in Rust. You declare the columns you want in ShaleQL, and ShaleDB infers layouts per file automatically, caches Arrow IPC and Parquet shards, and executes SQL over messy Excel (.xlsx, .xls), PDF, CSV, Word, and cloud storage folders in milliseconds.'
    },
    {
      q: 'How does ShaleDB handle files with different headers or broken math?',
      a: 'In Strict mode, any file that fails type validation or TotalCheck conservation (SUM of line items matching the file total within $0.005) stops the run before bad rows reach Postgres. In Quarantine mode, bad files are held aside with cell-level reasons while valid files proceed.'
    },
    {
      q: 'Does ShaleDB use LLMs or send company files to third-party AI APIs?',
      a: 'No. Layout synthesis and verification run 100% deterministically in Rust at $0 LLM API cost. Your files stay locally on your machine, inside your VPC, or inside your isolated Shale Cloud workspace.'
    },
    {
      q: 'How does cell-level provenance work?',
      a: 'Adding WITH PROVENANCE attaches the exact source file, sheet name, and cell coordinate (such as Q4_Bordereau > C5) in a _provenance column for every returned value.'
    },
    {
      q: 'Which cloud drives, databases, and AI agents are supported?',
      a: 'ShaleDB reads local folders, S3, Google Cloud Storage, Google Drive, Dropbox, SharePoint, OneDrive, and PostgreSQL, outputs to Postgres, Parquet, CSV, or BI tools, and exposes an official stdio MCP server (shale mcp) for Claude, Cursor, and Antigravity.'
    },
    {
      q: 'How does ShaleDB compare to Python scripts or DuckDB?',
      a: 'Python openpyxl/pdfplumber pipelines break whenever a vendor shifts columns, and DuckDB expects uniform tables. ShaleDB handles mismatched partner layouts automatically, enforces math checks, and caches repeat queries in 42.0 ms across 1,000 workbooks.'
    }
  ];

  const homeJsonLd = `<script type="application/ld+json">${JSON.stringify({
    '@context': 'https://schema.org',
    '@graph': [
      {
        '@type': 'Organization',
        '@id': 'https://shaledb.com/#org',
        name: 'ShaleDB',
        url: 'https://shaledb.com/',
        email: 'sales@eximotech.com',
        logo: 'https://shaledb.com/icon-512.png',
        sameAs: [
          'https://github.com/jbcallv/shaledb',
          'https://pypi.org/project/shaledb/',
          'https://docs.shaledb.com/'
        ]
      },
      {
        '@type': 'WebSite',
        '@id': 'https://shaledb.com/#website',
        name: 'ShaleDB',
        url: 'https://shaledb.com/',
        publisher: { '@id': 'https://shaledb.com/#org' }
      },
      {
        '@type': 'SoftwareApplication',
        name: 'ShaleDB',
        applicationCategory: 'DeveloperApplication',
        operatingSystem: 'Linux, macOS, Windows',
        license: 'https://opensource.org/licenses/Apache-2.0',
        url: 'https://shaledb.com/',
        downloadUrl: 'https://pypi.org/project/shaledb/',
        softwareVersion: '0.1.3',
        description: 'Zero-ETL Rust query and verification engine for messy Excel spreadsheets, PDFs, Word docs, CSVs, and cloud folders with cell-level provenance and TotalCheck math verification.',
        featureList: [
          'Zero-ETL SQL over heterogeneous .xlsx, .xls, .pdf, .docx, .csv, and cloud folders',
          'Deterministic layout synthesis with zero LLM API calls',
          'TotalCheck math conservation proofs and STRICT/QUARANTINE/SEMANTIC modes',
          'Cell-level provenance tracking (_provenance)',
          'CLI, Python SDK, HTTP API, PostgreSQL sync, and stdio MCP server'
        ],
        offers: [
          { '@type': 'Offer', name: 'Developer (Open Source)', price: '0', priceCurrency: 'USD' },
          { '@type': 'Offer', name: 'Shale Cloud', price: '99', priceCurrency: 'USD' }
        ],
        publisher: { '@id': 'https://shaledb.com/#org' }
      },
      {
        '@type': 'VideoObject',
        name: 'ShaleDB Walkthrough: Query three mismatched partner spreadsheets with cell provenance',
        description: 'One query across three partner loss runs in different layouts returns verified rows, catches corrupted totals, and traces every number to its exact source cell.',
        thumbnailUrl: 'https://shaledb.com/media/exec_walkthrough_poster.jpg',
        contentUrl: 'https://shaledb.com/media/exec_walkthrough_1080p.mp4',
        uploadDate: '2026-12-16T00:00:00Z',
        duration: 'PT1M48S'
      },
      {
        '@type': 'FAQPage',
        mainEntity: HOME_FAQS.map((item) => ({
          '@type': 'Question',
          name: item.q,
          acceptedAnswer: { '@type': 'Answer', text: item.a }
        }))
      }
    ]
  }).replace(/</g, '\\u003c')}<` + '/script>';
</script>

<svelte:head>
  <title>ShaleDB · Query spreadsheets and PDFs with SQL, zero ETL</title>
  <meta name="description" content="Query messy Excel spreadsheets, PDFs, Word docs, CSVs, S3, SharePoint, and Google Drive directly with SQL. Zero ETL scripts, TotalCheck math verification, cell-level provenance, and $0 LLM calls." />
  <meta name="robots" content="index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1" />
  <meta property="og:title" content="ShaleDB · Query spreadsheets and PDFs with SQL, zero ETL" />
  <meta property="og:description" content="Query messy Excel, PDF, and cloud folders directly with SQL. Every number checked against its file's own totals and traced to its exact source cell." />
  <meta name="theme-color" content="#08090B" />
  <link rel="canonical" href="https://shaledb.com/" />
  <meta property="og:url" content="https://shaledb.com/" />
  <meta property="og:type" content="website" />
  <meta property="og:site_name" content="ShaleDB" />
  <meta property="og:image" content="https://shaledb.com/media/exec_walkthrough_poster.jpg" />
  <meta property="og:image:alt" content="ShaleDB querying mismatched spreadsheets with cell provenance and quarantine checks" />
  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:title" content="ShaleDB · Query spreadsheets and PDFs with SQL, zero ETL" />
  <meta name="twitter:description" content="Query messy Excel, PDF, and cloud folders directly with SQL. TotalCheck verification, cell provenance, $0 LLM cost." />
  <meta name="twitter:image" content="https://shaledb.com/media/exec_walkthrough_poster.jpg" />
  <link rel="alternate" type="text/plain" title="LLMs Index" href="https://shaledb.com/llms.txt" />
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous" />
  <link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500&family=IBM+Plex+Sans:wght@300;400;500;600&display=swap" rel="stylesheet" />
  {@html homeJsonLd}
</svelte:head>

<div style="font-family: 'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif; color: #ECEDEE; background: #08090B; -webkit-font-smoothing: antialiased; overflow: hidden">

  <!-- NAV -->
  <header style="position: relative; z-index: 5; border-bottom: 1px solid #14171B">
    <nav aria-label="Main" class="wrap" style="min-height: 64px; display: flex; align-items: center; gap: 32px">
      <a href="/" aria-label="ShaleDB home" style="display: flex; align-items: center; gap: 9px; text-decoration: none; color: #ECEDEE">
        <svg width="27" height="20" viewBox="3.5 4 27.5 20" aria-hidden="true"><path d="M7 4h21l-3.5 5.5H3.5z" fill="#F0A35E"/><path d="M10 11.25h21l-3.5 5.5H6.5z" fill="#F0A35E" opacity=".62"/><path d="M7 18.5h21L24.5 24H3.5z" fill="#F0A35E" opacity=".34"/></svg>
        <span style="font-size: 19px; font-weight: 600; letter-spacing: -0.01em">shale<span style="color: #80868E">db</span></span>
      </a>
      <div class="nav-links">
        <a href="#how">Product</a><a href="#teams">Use cases</a><a href="#security">Security</a><a href="#pricing">Pricing</a><a href="https://docs.shaledb.com">Docs</a>
      </div>
      <div class="nav-cta" style="margin-left: auto; display: flex; align-items: center; gap: 10px">
        <a href="https://github.com/jbcallv/shaledb" class="btn btn-s" aria-label="ShaleDB on GitHub" style="min-height: 40px; padding: 0 14px; font-size: 15px; gap: 8px"><svg width="18" height="18" viewBox="0 0 16 16" aria-hidden="true" fill="currentColor"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>GitHub</a>
        <a href="https://dashboard.shaledb.com" class="btn btn-p" style="min-height: 40px; padding: 0 16px; font-size: 15px">Launch Cloud</a>
      </div>
      <button type="button" class="nav-toggle" onclick={vals.toggleMenu} aria-label="Open menu" aria-expanded={vals.menu} style="margin-left: auto">
        <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path d={vals.menuIcon} stroke="#ECEDEE" stroke-width="1.6" stroke-linecap="round" fill="none"/></svg>
      </button>
    </nav>
    {#if vals.menu}
      <div style="position: absolute; left: 0; right: 0; top: 65px; background: #08090B; border-bottom: 1px solid #1E2127; padding: 8px 20px 24px; display: flex; flex-direction: column; animation: fade .2s ease-out both">
        {#each vals.menuLinks as m}<a href={m.href} onclick={vals.closeMenu} style="padding: 14px 0; border-bottom: 1px solid #14171B; color: #ECEDEE; text-decoration: none; font-size: 18px">{m.label}</a>{/each}
        <div style="display: flex; gap: 12px; margin-top: 20px">
          <a href="https://github.com/jbcallv/shaledb" class="btn btn-s" style="flex: 1 1 0; justify-content: center; box-sizing: border-box; gap: 8px"><svg width="18" height="18" viewBox="0 0 16 16" aria-hidden="true" fill="currentColor"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>GitHub</a>
          <a href="https://dashboard.shaledb.com" class="btn btn-p" style="flex: 1 1 0; justify-content: center; box-sizing: border-box">Launch Cloud</a>
        </div>
      </div>
    {/if}
  </header>

  <main>
  <!-- HERO -->
  <section style="position: relative; padding: 96px 0 24px">
    <div class="wrap">
      <h1 style="margin: 0; max-width: 980px; font-size: clamp(48px, 8vw, 104px); line-height: 0.96; letter-spacing: -0.045em; font-weight: 500; animation: rise .8s ease-out both">Your files are already a database.</h1>
      <div style="margin-top: 30px; display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 24px 40px; animation: rise .8s .12s ease-out both">
        <p style="margin: 0; max-width: 640px; font-size: 22px; line-height: 1.4; font-weight: 300; color: #A3A9B0">Query every spreadsheet and PDF you own. <span style="color: #ECEDEE">Trust every number.</span></p>
        <div style="display: flex; flex-wrap: wrap; gap: 12px">
          <a href="https://eximotech.zohobookings.com/4939300000000042045" class="btn btn-p">Book a 15-min data audit <span aria-hidden="true">→</span></a>
          <a href="https://docs.shaledb.com/docs/installation" class="btn btn-s">Get started free</a>
        </div>
      </div>
    </div>
    <div class="hero-stage" style="margin-top: 24px; max-width: 1440px; margin-left: auto; margin-right: auto; animation: fade 1.2s .3s ease-out both">
      <canvas use:ref={vals.heroRef} aria-label="Fragments from many messy files stream into one point, are checked, and come out as rows of a single table. One file whose rows don't add up is diverted to held for review." style="position: absolute; inset: 0; width: 100%; height: 100%; display: block"></canvas>
    </div>
  </section>

  <!-- HOW IT WORKS -->
  <section id="how" class="wrap sec">
    <p class="lbl">How it works</p>
    <h2 class="h2">From messy files to numbers you can defend.</h2>
    <div style="margin-top: 48px; display: flex; flex-wrap: wrap; gap: 32px 56px; align-items: stretch">
      <div role="tablist" aria-label="Capabilities" class="tabs">
        {#each vals.feats as f}
          <button type="button" role="tab" aria-selected={f.on} onclick={f.pick} class={f.cls}>
            <span style="font-size: 20px; font-weight: 500; letter-spacing: -0.01em">{f.title}</span>
            <span style="font-size: 15.5px; line-height: 1.5; color: #80868E">{f.text}</span>
            <span class="feat-bar">{#if f.on}<span></span>{/if}</span>
          </button>
          {#if f.inline}
            <div class="feat-panel inline-panel"><div class="dots" aria-hidden="true"></div>

        <!-- A: reads any layout -->
        {#if vals.isA}
          <svg viewBox={vals.A.vb} role="img" aria-label="Two partner workbooks with different layouts map into one table" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <!-- doc 1: apex -->
            <g class="d" style="animation-delay: .05s">
              <rect x="12" y="12" width="280" height="116" rx="8" fill="#0E1013" stroke="#2A2E35"/>
              <text x="22" y="32" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text>
              <text x="284" y="32" font-size="9.5" fill="#5C626A" text-anchor="end" font-family="IBM Plex Mono, monospace">Q4_Bordereau</text>
              <g fill="none" stroke="#1E2127"><path d="M22 44H286M22 62H286M22 80H286M22 98H286M22 116H286M122 62V116M204 62V116"/></g>
              <g font-size="9" fill="#80868E"><text x="26" y="56.5">APEX MGA HOLDINGS…</text><text x="26" y="74.5">Program</text><text x="126" y="74.5">Written Premium</text><text x="208" y="74.5">Incurred Losses</text></g>
              <rect x="204" y="80" width="82" height="18" fill="rgba(240,163,94,.16)" stroke="#F0A35E"/>
              <g font-size="9.5" fill="#ECEDEE"><text x="26" y="92.5">Commercial Auto</text><text x="126" y="92.5" font-family="IBM Plex Mono, monospace">$1,250,000.00</text><text x="208" y="92.5" font-family="IBM Plex Mono, monospace" fill="#F0A35E">$712,500.00</text><text x="26" y="110.5" fill="#80868E">Cyber Liability</text></g>
              <circle cx="292" cy="89" r="3" fill="#F0A35E"/>
            </g>
            <!-- doc 2: beacon -->
            <g class="d" style="animation-delay: .2s">
              <rect x="12" y="144" width="280" height="108" rx="8" fill="#0E1013" stroke="#2A2E35"/>
              <text x="22" y="164" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_beacon_claims.xlsx</text>
              <text x="284" y="164" font-size="9.5" fill="#5C626A" text-anchor="end" font-family="IBM Plex Mono, monospace">LossRun</text>
              <g fill="none" stroke="#1E2127"><path d="M22 176H286M22 194H286M22 212H286M22 230H286M22 248H286M42 194V248M130 194V248M204 194V248"/></g>
              <g font-size="9" fill="#80868E"><text x="46" y="188.5">BEACON UNDERWRITING LOSS RUN</text><text x="46" y="206.5">Program Line</text><text x="134" y="206.5">Gross Premium</text><text x="208" y="206.5">Incurred Loss ($)</text></g>
              <rect x="204" y="212" width="82" height="18" fill="rgba(240,163,94,.16)" stroke="#F0A35E"/>
              <g font-size="9.5" fill="#ECEDEE"><text x="46" y="224.5">Commercial Auto</text><text x="134" y="224.5" font-family="IBM Plex Mono, monospace">620000.0</text><text x="208" y="224.5" font-family="IBM Plex Mono, monospace" fill="#F0A35E">496000.0</text><text x="46" y="242.5" fill="#80868E">Inland Marine</text></g>
              <circle cx="292" cy="221" r="3" fill="#F0A35E"/>
            </g>
            <!-- connectors -->
            <path d={vals.A.p1} pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: .6s"/>
            <path d={vals.A.p2} pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: 1s"/>
            <!-- unified table -->
            <g transform={vals.A.tTable}>
            <text x="372" y="52" font-size="10" fill="#F0A35E" font-family="IBM Plex Mono, monospace" class="d" style="animation-delay: .4s">EXTRACT {'{'} program, premium, losses {'}'}</text>
            <g class="d" style="animation-delay: .45s">
              <rect x="372" y="64" width="256" height="126" rx="8" fill="#0E1013" stroke="#2A2E35"/>
              <g font-size="9" fill="#5C626A" font-family="IBM Plex Mono, monospace" letter-spacing="1"><text x="384" y="81">PROGRAM</text><text x="545" y="81" text-anchor="end">PREMIUM</text><text x="616" y="81" text-anchor="end">LOSSES</text></g>
              <path d="M372 88H628M372 122H628M372 156H628" stroke="#1E2127"/>
            </g>
            <g font-size="10.5" fill="#ECEDEE">
              <g class="d" style="animation-delay: 1s"><g transform={vals.A.tR1}><text x="384" y="109">Commercial Auto</text><text x="545" y="109" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#A3A9B0">1,250,000</text><text x="616" y="109" text-anchor="end" font-family="IBM Plex Mono, monospace">712,500</text></g></g>
              <g class="d" style="animation-delay: 1.45s"><g transform={vals.A.tR2}><text x="384" y="143">Commercial Auto</text><text x="545" y="143" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#A3A9B0">620,000</text><text x="616" y="143" text-anchor="end" font-family="IBM Plex Mono, monospace">496,000</text></g></g>
              <g class="d" style="animation-delay: 2s"><text x="384" y="177" fill="#F0A35E">Total</text><text x="545" y="177" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F0A35E">1,870,000</text><text x="616" y="177" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F0A35E">1,208,500</text></g>
            </g>
            </g>
          </svg>
        {/if}

        <!-- B: checks every total -->
        {#if vals.isB}
          <svg viewBox={vals.B.vb} role="img" aria-label="Rows of one file add up to its grand total and are kept; the other file does not and is held for review" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <g transform={vals.B.t1}>
            <g class="d"><rect x="20" y="20" width="290" height="340" rx="12" fill="#0E1013" stroke="#2A2E35"/><text x="40" y="52" font-size="11.5" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text><text x="40" y="72" font-size="10" fill="#5C626A" font-family="IBM Plex Mono, monospace">INCURRED LOSSES</text></g>
            <g font-size="13" fill="#ECEDEE">
              <rect x="28" y="84" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: .5s"/>
              <rect x="28" y="118" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: 1.1s"/>
              <rect x="28" y="152" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: 1.7s"/>
              <g class="d" style="animation-delay: .15s"><text x="40" y="104">Commercial Auto</text><text x="290" y="104" text-anchor="end" font-family="IBM Plex Mono, monospace">712,500</text><text x="40" y="138">Cyber Liability</text><text x="290" y="138" text-anchor="end" font-family="IBM Plex Mono, monospace">294,000</text><text x="40" y="172">General Liability</text><text x="290" y="172" text-anchor="end" font-family="IBM Plex Mono, monospace">528,000</text></g>
              <path d="M40 198H290" stroke="#2A2E35"/>
              <text x="40" y="226" fill="#80868E" class="d" style="animation-delay: .3s">Sum of rows</text>
              <g font-family="IBM Plex Mono, monospace" text-anchor="end">
                <g class="d" style="animation-delay: .5s"><rect x="180" y="210" width="114" height="24" fill="#0E1013"/><text x="290" y="226">712,500</text></g>
                <g class="d" style="animation-delay: 1.1s"><rect x="180" y="210" width="114" height="24" fill="#0E1013"/><text x="290" y="226">1,006,500</text></g>
                <g class="d" style="animation-delay: 1.7s"><rect x="180" y="210" width="114" height="24" fill="#0E1013"/><text x="290" y="226" fill="#F0A35E">1,534,500</text></g>
              </g>
              <g class="d" style="animation-delay: 2.2s"><text x="40" y="258" fill="#80868E">Grand Total in file</text><text x="290" y="258" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F0A35E">1,534,500</text></g>
              <g class="d" style="animation-delay: 2.7s"><rect x="40" y="290" width="250" height="40" rx="8" fill="rgba(74,222,128,.08)" stroke="rgba(74,222,128,.35)"/><path d="M56 310l5 5 9-10" fill="none" stroke="#4ADE80" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><text x="82" y="315" fill="#4ADE80" font-weight="500">Adds up. Rows kept.</text></g>
            </g>
            </g>
            <g transform={vals.B.t2}>
            <g class="d" style="animation-delay: 3s"><rect x="330" y="20" width="290" height="340" rx="12" fill="#0E1013" stroke="#2A2E35"/><text x="350" y="52" font-size="11.5" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_corrupt_upload.xlsx</text><text x="350" y="72" font-size="10" fill="#5C626A" font-family="IBM Plex Mono, monospace">INCURRED LOSSES</text></g>
            <g font-size="13" fill="#ECEDEE">
              <rect x="338" y="84" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: 3.4s"/>
              <g class="d" style="animation-delay: 3.1s"><text x="350" y="104">Commercial Auto</text><text x="600" y="104" text-anchor="end" font-family="IBM Plex Mono, monospace">310,000</text></g>
              <path d="M350 198H600" stroke="#2A2E35" class="d" style="animation-delay: 3.1s"/>
              <g class="d" style="animation-delay: 3.4s"><text x="350" y="226" fill="#80868E">Sum of rows</text><text x="600" y="226" text-anchor="end" font-family="IBM Plex Mono, monospace">310,000</text></g>
              <g class="d" style="animation-delay: 3.9s"><text x="350" y="258" fill="#80868E">Grand Total in file</text><text x="600" y="258" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F87171">999,999</text></g>
              <g class="d" style="animation-delay: 4.4s"><rect x="350" y="290" width="250" height="40" rx="8" fill="rgba(248,113,113,.08)" stroke="rgba(248,113,113,.4)"/><path d="M366 304l12 12M378 304l-12 12" stroke="#F87171" stroke-width="2" stroke-linecap="round"/><text x="392" y="315" fill="#F87171" font-weight="500">Off by 689,999. Held.</text></g>
            </g>
            </g>
          </svg>
        {/if}

        <!-- C: traces every number -->
        {#if vals.isCw}
          <svg viewBox="0 0 640 400" role="img" aria-label="Clicking 712,500 in a result opens the exact cell C5 on sheet Q4_Bordereau of mga_apex_bordereau.xlsx" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <g class="d">
              <rect x="20" y="20" width="600" height="96" rx="12" fill="#0E1013" stroke="#2A2E35"/>
              <g font-size="9.5" fill="#5C626A" font-family="IBM Plex Mono, monospace" letter-spacing="1"><text x="40" y="44">PROGRAM</text><text x="250" y="44">PARTNER</text><text x="592" y="44" text-anchor="end">INCURRED LOSSES</text></g>
              <path d="M20 56H620" stroke="#1E2127"/>
              <g font-size="13.5" fill="#ECEDEE"><text x="40" y="90">Commercial Auto</text><text x="250" y="90" fill="#A3A9B0">Apex Specialty MGA</text></g>
            </g>
            <rect x="488" y="68" width="112" height="32" rx="6" fill="rgba(240,163,94,.14)" stroke="#F0A35E" class="d" style="animation-delay: 1.2s"/>
            <text x="592" y="90" font-size="13.5" text-anchor="end" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">712,500</text>
            <g style="animation: cursor 1.2s cubic-bezier(.4,0,.2,1) both"><path d="M0 0 L0 15 L4 11.5 L7 18 L9.5 17 L6.6 10.6 L12 10.6 Z" fill="#ECEDEE" stroke="#08090B" stroke-width="1"/></g>
            <path d="M600 84 C632 84 632 298 578 298" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: 1.5s"/>
            <g class="d" style="animation-delay: 1.5s">
              <text x="120" y="156" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx <tspan fill="#5C626A">›</tspan> Q4_Bordereau <tspan fill="#5C626A">›</tspan> <tspan fill="#F0A35E">C5</tspan></text>
              <rect x="120" y="170" width="458" height="212" fill="#0B0C0F" stroke="#2A2E35"/>
              <rect x="120" y="170" width="458" height="20" fill="#111317"/>
              <rect x="120" y="170" width="28" height="212" fill="#111317"/>
              <g stroke="#1E2127"><path d="M120 190H578M120 214H578M120 238H578M120 262H578M120 286H578M120 310H578M120 334H578M120 358H578M148 170V382M318 170V382M448 170V382"/></g>
              <g font-size="9.5" fill="#5C626A" font-family="IBM Plex Mono, monospace" text-anchor="middle"><text x="233" y="184">A</text><text x="383" y="184">B</text><text x="513" y="184">C</text><text x="134" y="206">1</text><text x="134" y="230">2</text><text x="134" y="254">3</text><text x="134" y="278">4</text><text x="134" y="302" fill="#F0A35E">5</text><text x="134" y="326">6</text><text x="134" y="350">7</text><text x="134" y="374">8</text></g>
              <g font-size="10" fill="#A3A9B0">
                <text x="154" y="206" font-weight="500">APEX MGA HOLDINGS · Q4 BORDEREAU EXPORT</text>
                <text x="154" y="230">Partner: Apex Specialty MGA</text><text x="454" y="230">Quarter: 2026-Q4</text>
                <text x="154" y="278" fill="#80868E">Program</text><text x="324" y="278" fill="#80868E">Written Premium</text><text x="454" y="278" fill="#80868E">Incurred Losses</text>
                <text x="154" y="302" fill="#ECEDEE">Commercial Auto</text><text x="324" y="302" font-family="IBM Plex Mono, monospace">$1,250,000.00</text>
                <text x="154" y="326">Cyber Liability</text><text x="324" y="326" font-family="IBM Plex Mono, monospace">$840,000.00</text><text x="454" y="326" font-family="IBM Plex Mono, monospace">$294,000.00</text>
                <text x="154" y="350">General Liability</text><text x="324" y="350" font-family="IBM Plex Mono, monospace">$960,000.00</text><text x="454" y="350" font-family="IBM Plex Mono, monospace">$528,000.00</text>
                <text x="154" y="374">Grand Total</text><text x="324" y="374" font-family="IBM Plex Mono, monospace">$3,050,000.00</text><text x="454" y="374" font-family="IBM Plex Mono, monospace">$1,534,500.00</text>
              </g>
            </g>
            <rect x="448" y="286" width="130" height="24" fill="rgba(240,163,94,.18)" stroke="#F0A35E" stroke-width="1.5" class="d" style="animation-delay: 2.2s"/>
            <text x="454" y="302" font-size="10" fill="#F0A35E" font-family="IBM Plex Mono, monospace" class="d" style="animation-delay: 2.2s">$712,500.00</text>
          </svg>
        {/if}

        {#if vals.isCn}
          <svg viewBox="0 0 340 396" role="img" aria-label="Clicking 712,500 opens the exact cell C5 on sheet Q4_Bordereau of mga_apex_bordereau.xlsx" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <g class="d">
              <rect x="10" y="10" width="320" height="82" rx="12" fill="#0E1013" stroke="#2A2E35"/>
              <g font-size="9" fill="#5C626A" font-family="IBM Plex Mono, monospace" letter-spacing="1"><text x="26" y="32">PROGRAM</text><text x="314" y="32" text-anchor="end">INCURRED LOSSES</text></g>
              <path d="M10 42H330" stroke="#1E2127"/>
              <text x="26" y="72" font-size="13.5" fill="#ECEDEE">Commercial Auto</text>
            </g>
            <rect x="214" y="52" width="108" height="30" rx="6" fill="rgba(240,163,94,.14)" stroke="#F0A35E" class="d" style="animation-delay: 1.2s"/>
            <text x="314" y="72" font-size="13.5" text-anchor="end" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">712,500</text>
            <g style="animation: cursorN 1.2s cubic-bezier(.4,0,.2,1) both"><path d="M0 0 L0 15 L4 11.5 L7 18 L9.5 17 L6.6 10.6 L12 10.6 Z" fill="#ECEDEE" stroke="#08090B" stroke-width="1"/></g>
            <path d="M322 67 C340 67 340 287 330 287" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: 1.5s"/>
            <g class="d" style="animation-delay: 1.5s">
              <text x="10" y="136" font-size="10" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx <tspan fill="#5C626A">›</tspan> Q4_Bordereau <tspan fill="#5C626A">›</tspan> <tspan fill="#F0A35E">C5</tspan></text>
              <rect x="10" y="150" width="320" height="228" fill="#0B0C0F" stroke="#2A2E35"/>
              <rect x="10" y="150" width="320" height="20" fill="#111317"/>
              <rect x="10" y="150" width="24" height="228" fill="#111317"/>
              <rect x="184" y="150" width="14" height="228" fill="#14171B"/>
              <g stroke="#1E2127"><path d="M10 170H330M10 196H330M10 222H330M10 248H330M10 274H330M10 300H330M10 326H330M10 352H330M34 150V378M184 150V378M198 150V378"/></g>
              <g font-size="9" fill="#5C626A" font-family="IBM Plex Mono, monospace" text-anchor="middle"><text x="109" y="164">A</text><text x="191" y="164">B</text><text x="264" y="164">C</text><text x="22" y="187">1</text><text x="22" y="213">2</text><text x="22" y="239">3</text><text x="22" y="265">4</text><text x="22" y="291" fill="#F0A35E">5</text><text x="22" y="317">6</text><text x="22" y="343">7</text><text x="22" y="369">8</text></g>
              <g font-size="9.5" fill="#A3A9B0">
                <text x="40" y="187" font-weight="500">APEX MGA HOLDINGS · Q4 BORDEREAU EXPORT</text>
                <text x="40" y="213">Partner: Apex Specialty MGA</text><text x="204" y="213">Quarter: 2026-Q4</text>
                <text x="40" y="265" fill="#80868E">Program</text><text x="204" y="265" fill="#80868E">Incurred Losses</text>
                <text x="40" y="291" fill="#ECEDEE">Commercial Auto</text>
                <text x="40" y="317">Cyber Liability</text><text x="204" y="317" font-family="IBM Plex Mono, monospace">$294,000.00</text>
                <text x="40" y="343">General Liability</text><text x="204" y="343" font-family="IBM Plex Mono, monospace">$528,000.00</text>
                <text x="40" y="369">Grand Total</text><text x="204" y="369" font-family="IBM Plex Mono, monospace">$1,534,500.00</text>
              </g>
            </g>
            <rect x="198" y="274" width="132" height="26" fill="rgba(240,163,94,.18)" stroke="#F0A35E" stroke-width="1.5" class="d" style="animation-delay: 2.2s"/>
            <text x="204" y="291" font-size="9.5" fill="#F0A35E" font-family="IBM Plex Mono, monospace" class="d" style="animation-delay: 2.2s">$712,500.00</text>
          </svg>
        {/if}

        <!-- D: answers in milliseconds -->
        {#if vals.isD}
          <div style="padding: clamp(20px, 4vw, 36px); display: flex; flex-direction: column; justify-content: center; gap: 36px; min-height: 380px; box-sizing: border-box">
            <div style="display: flex; flex-wrap: wrap; align-items: flex-end; gap: 16px 28px">
              <svg viewBox={vals.msPix.vb} style={vals.msPix.style} role="img" aria-label="42 milliseconds">
                {#each vals.msPix.rects as r}<rect x={r.x} y={r.y} width={r.s} height={r.s} fill={r.f}/>{/each}
              </svg>
              <p style="margin: 0 0 6px; font-size: 16px; line-height: 1.5; color: #A3A9B0; max-width: 300px">Every query after the first, across all 1,000 benchmark workbooks.</p>
            </div>
            <div style="display: flex; flex-direction: column; gap: 18px">
              <div>
                <div style="display: flex; justify-content: space-between; font-size: 14px; color: #A3A9B0"><span>First query reads and indexes every file</span><span class="mono">258.5 ms</span></div>
                <div style="margin-top: 8px; height: 10px; border-radius: 3px; background: #14171B; overflow: hidden"><div style="height: 100%; width: 100%; background: #3A3F47; animation: bar 1.2s .2s cubic-bezier(.4,0,.2,1) both"></div></div>
              </div>
              <div>
                <div style="display: flex; justify-content: space-between; font-size: 14px; color: #ECEDEE"><span>Every query after</span><span class="mono" style="color: #F0A35E">42.0 ms</span></div>
                <div style="margin-top: 8px; height: 10px; border-radius: 3px; background: #14171B; overflow: hidden"><div style="height: 100%; width: 16.2%; background: #F0A35E; animation: bar .8s 1s cubic-bezier(.4,0,.2,1) both"></div></div>
              </div>
            </div>
          </div>
        {/if}
            </div>
          {/if}
        {/each}
      </div>
{#if vals.wide}
      <div class="panel feat-panel">
        <div class="dots" aria-hidden="true"></div>

        <!-- A: reads any layout -->
        {#if vals.isA}
          <svg viewBox={vals.A.vb} role="img" aria-label="Two partner workbooks with different layouts map into one table" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <!-- doc 1: apex -->
            <g class="d" style="animation-delay: .05s">
              <rect x="12" y="12" width="280" height="116" rx="8" fill="#0E1013" stroke="#2A2E35"/>
              <text x="22" y="32" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text>
              <text x="284" y="32" font-size="9.5" fill="#5C626A" text-anchor="end" font-family="IBM Plex Mono, monospace">Q4_Bordereau</text>
              <g fill="none" stroke="#1E2127"><path d="M22 44H286M22 62H286M22 80H286M22 98H286M22 116H286M122 62V116M204 62V116"/></g>
              <g font-size="9" fill="#80868E"><text x="26" y="56.5">APEX MGA HOLDINGS…</text><text x="26" y="74.5">Program</text><text x="126" y="74.5">Written Premium</text><text x="208" y="74.5">Incurred Losses</text></g>
              <rect x="204" y="80" width="82" height="18" fill="rgba(240,163,94,.16)" stroke="#F0A35E"/>
              <g font-size="9.5" fill="#ECEDEE"><text x="26" y="92.5">Commercial Auto</text><text x="126" y="92.5" font-family="IBM Plex Mono, monospace">$1,250,000.00</text><text x="208" y="92.5" font-family="IBM Plex Mono, monospace" fill="#F0A35E">$712,500.00</text><text x="26" y="110.5" fill="#80868E">Cyber Liability</text></g>
              <circle cx="292" cy="89" r="3" fill="#F0A35E"/>
            </g>
            <!-- doc 2: beacon -->
            <g class="d" style="animation-delay: .2s">
              <rect x="12" y="144" width="280" height="108" rx="8" fill="#0E1013" stroke="#2A2E35"/>
              <text x="22" y="164" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_beacon_claims.xlsx</text>
              <text x="284" y="164" font-size="9.5" fill="#5C626A" text-anchor="end" font-family="IBM Plex Mono, monospace">LossRun</text>
              <g fill="none" stroke="#1E2127"><path d="M22 176H286M22 194H286M22 212H286M22 230H286M22 248H286M42 194V248M130 194V248M204 194V248"/></g>
              <g font-size="9" fill="#80868E"><text x="46" y="188.5">BEACON UNDERWRITING LOSS RUN</text><text x="46" y="206.5">Program Line</text><text x="134" y="206.5">Gross Premium</text><text x="208" y="206.5">Incurred Loss ($)</text></g>
              <rect x="204" y="212" width="82" height="18" fill="rgba(240,163,94,.16)" stroke="#F0A35E"/>
              <g font-size="9.5" fill="#ECEDEE"><text x="46" y="224.5">Commercial Auto</text><text x="134" y="224.5" font-family="IBM Plex Mono, monospace">620000.0</text><text x="208" y="224.5" font-family="IBM Plex Mono, monospace" fill="#F0A35E">496000.0</text><text x="46" y="242.5" fill="#80868E">Inland Marine</text></g>
              <circle cx="292" cy="221" r="3" fill="#F0A35E"/>
            </g>
            <!-- connectors -->
            <path d={vals.A.p1} pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: .6s"/>
            <path d={vals.A.p2} pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: 1s"/>
            <!-- unified table -->
            <g transform={vals.A.tTable}>
            <text x="372" y="52" font-size="10" fill="#F0A35E" font-family="IBM Plex Mono, monospace" class="d" style="animation-delay: .4s">EXTRACT {'{'} program, premium, losses {'}'}</text>
            <g class="d" style="animation-delay: .45s">
              <rect x="372" y="64" width="256" height="126" rx="8" fill="#0E1013" stroke="#2A2E35"/>
              <g font-size="9" fill="#5C626A" font-family="IBM Plex Mono, monospace" letter-spacing="1"><text x="384" y="81">PROGRAM</text><text x="545" y="81" text-anchor="end">PREMIUM</text><text x="616" y="81" text-anchor="end">LOSSES</text></g>
              <path d="M372 88H628M372 122H628M372 156H628" stroke="#1E2127"/>
            </g>
            <g font-size="10.5" fill="#ECEDEE">
              <g class="d" style="animation-delay: 1s"><g transform={vals.A.tR1}><text x="384" y="109">Commercial Auto</text><text x="545" y="109" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#A3A9B0">1,250,000</text><text x="616" y="109" text-anchor="end" font-family="IBM Plex Mono, monospace">712,500</text></g></g>
              <g class="d" style="animation-delay: 1.45s"><g transform={vals.A.tR2}><text x="384" y="143">Commercial Auto</text><text x="545" y="143" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#A3A9B0">620,000</text><text x="616" y="143" text-anchor="end" font-family="IBM Plex Mono, monospace">496,000</text></g></g>
              <g class="d" style="animation-delay: 2s"><text x="384" y="177" fill="#F0A35E">Total</text><text x="545" y="177" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F0A35E">1,870,000</text><text x="616" y="177" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F0A35E">1,208,500</text></g>
            </g>
            </g>
          </svg>
        {/if}

        <!-- B: checks every total -->
        {#if vals.isB}
          <svg viewBox={vals.B.vb} role="img" aria-label="Rows of one file add up to its grand total and are kept; the other file does not and is held for review" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <g transform={vals.B.t1}>
            <g class="d"><rect x="20" y="20" width="290" height="340" rx="12" fill="#0E1013" stroke="#2A2E35"/><text x="40" y="52" font-size="11.5" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text><text x="40" y="72" font-size="10" fill="#5C626A" font-family="IBM Plex Mono, monospace">INCURRED LOSSES</text></g>
            <g font-size="13" fill="#ECEDEE">
              <rect x="28" y="84" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: .5s"/>
              <rect x="28" y="118" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: 1.1s"/>
              <rect x="28" y="152" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: 1.7s"/>
              <g class="d" style="animation-delay: .15s"><text x="40" y="104">Commercial Auto</text><text x="290" y="104" text-anchor="end" font-family="IBM Plex Mono, monospace">712,500</text><text x="40" y="138">Cyber Liability</text><text x="290" y="138" text-anchor="end" font-family="IBM Plex Mono, monospace">294,000</text><text x="40" y="172">General Liability</text><text x="290" y="172" text-anchor="end" font-family="IBM Plex Mono, monospace">528,000</text></g>
              <path d="M40 198H290" stroke="#2A2E35"/>
              <text x="40" y="226" fill="#80868E" class="d" style="animation-delay: .3s">Sum of rows</text>
              <g font-family="IBM Plex Mono, monospace" text-anchor="end">
                <g class="d" style="animation-delay: .5s"><rect x="180" y="210" width="114" height="24" fill="#0E1013"/><text x="290" y="226">712,500</text></g>
                <g class="d" style="animation-delay: 1.1s"><rect x="180" y="210" width="114" height="24" fill="#0E1013"/><text x="290" y="226">1,006,500</text></g>
                <g class="d" style="animation-delay: 1.7s"><rect x="180" y="210" width="114" height="24" fill="#0E1013"/><text x="290" y="226" fill="#F0A35E">1,534,500</text></g>
              </g>
              <g class="d" style="animation-delay: 2.2s"><text x="40" y="258" fill="#80868E">Grand Total in file</text><text x="290" y="258" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F0A35E">1,534,500</text></g>
              <g class="d" style="animation-delay: 2.7s"><rect x="40" y="290" width="250" height="40" rx="8" fill="rgba(74,222,128,.08)" stroke="rgba(74,222,128,.35)"/><path d="M56 310l5 5 9-10" fill="none" stroke="#4ADE80" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><text x="82" y="315" fill="#4ADE80" font-weight="500">Adds up. Rows kept.</text></g>
            </g>
            </g>
            <g transform={vals.B.t2}>
            <g class="d" style="animation-delay: 3s"><rect x="330" y="20" width="290" height="340" rx="12" fill="#0E1013" stroke="#2A2E35"/><text x="350" y="52" font-size="11.5" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_corrupt_upload.xlsx</text><text x="350" y="72" font-size="10" fill="#5C626A" font-family="IBM Plex Mono, monospace">INCURRED LOSSES</text></g>
            <g font-size="13" fill="#ECEDEE">
              <rect x="338" y="84" width="274" height="30" rx="6" fill="rgba(240,163,94,.12)" class="d" style="animation-delay: 3.4s"/>
              <g class="d" style="animation-delay: 3.1s"><text x="350" y="104">Commercial Auto</text><text x="600" y="104" text-anchor="end" font-family="IBM Plex Mono, monospace">310,000</text></g>
              <path d="M350 198H600" stroke="#2A2E35" class="d" style="animation-delay: 3.1s"/>
              <g class="d" style="animation-delay: 3.4s"><text x="350" y="226" fill="#80868E">Sum of rows</text><text x="600" y="226" text-anchor="end" font-family="IBM Plex Mono, monospace">310,000</text></g>
              <g class="d" style="animation-delay: 3.9s"><text x="350" y="258" fill="#80868E">Grand Total in file</text><text x="600" y="258" text-anchor="end" font-family="IBM Plex Mono, monospace" fill="#F87171">999,999</text></g>
              <g class="d" style="animation-delay: 4.4s"><rect x="350" y="290" width="250" height="40" rx="8" fill="rgba(248,113,113,.08)" stroke="rgba(248,113,113,.4)"/><path d="M366 304l12 12M378 304l-12 12" stroke="#F87171" stroke-width="2" stroke-linecap="round"/><text x="392" y="315" fill="#F87171" font-weight="500">Off by 689,999. Held.</text></g>
            </g>
            </g>
          </svg>
        {/if}

        <!-- C: traces every number -->
        {#if vals.isCw}
          <svg viewBox="0 0 640 400" role="img" aria-label="Clicking 712,500 in a result opens the exact cell C5 on sheet Q4_Bordereau of mga_apex_bordereau.xlsx" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <g class="d">
              <rect x="20" y="20" width="600" height="96" rx="12" fill="#0E1013" stroke="#2A2E35"/>
              <g font-size="9.5" fill="#5C626A" font-family="IBM Plex Mono, monospace" letter-spacing="1"><text x="40" y="44">PROGRAM</text><text x="250" y="44">PARTNER</text><text x="592" y="44" text-anchor="end">INCURRED LOSSES</text></g>
              <path d="M20 56H620" stroke="#1E2127"/>
              <g font-size="13.5" fill="#ECEDEE"><text x="40" y="90">Commercial Auto</text><text x="250" y="90" fill="#A3A9B0">Apex Specialty MGA</text></g>
            </g>
            <rect x="488" y="68" width="112" height="32" rx="6" fill="rgba(240,163,94,.14)" stroke="#F0A35E" class="d" style="animation-delay: 1.2s"/>
            <text x="592" y="90" font-size="13.5" text-anchor="end" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">712,500</text>
            <g style="animation: cursor 1.2s cubic-bezier(.4,0,.2,1) both"><path d="M0 0 L0 15 L4 11.5 L7 18 L9.5 17 L6.6 10.6 L12 10.6 Z" fill="#ECEDEE" stroke="#08090B" stroke-width="1"/></g>
            <path d="M600 84 C632 84 632 298 578 298" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: 1.5s"/>
            <g class="d" style="animation-delay: 1.5s">
              <text x="120" y="156" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx <tspan fill="#5C626A">›</tspan> Q4_Bordereau <tspan fill="#5C626A">›</tspan> <tspan fill="#F0A35E">C5</tspan></text>
              <rect x="120" y="170" width="458" height="212" fill="#0B0C0F" stroke="#2A2E35"/>
              <rect x="120" y="170" width="458" height="20" fill="#111317"/>
              <rect x="120" y="170" width="28" height="212" fill="#111317"/>
              <g stroke="#1E2127"><path d="M120 190H578M120 214H578M120 238H578M120 262H578M120 286H578M120 310H578M120 334H578M120 358H578M148 170V382M318 170V382M448 170V382"/></g>
              <g font-size="9.5" fill="#5C626A" font-family="IBM Plex Mono, monospace" text-anchor="middle"><text x="233" y="184">A</text><text x="383" y="184">B</text><text x="513" y="184">C</text><text x="134" y="206">1</text><text x="134" y="230">2</text><text x="134" y="254">3</text><text x="134" y="278">4</text><text x="134" y="302" fill="#F0A35E">5</text><text x="134" y="326">6</text><text x="134" y="350">7</text><text x="134" y="374">8</text></g>
              <g font-size="10" fill="#A3A9B0">
                <text x="154" y="206" font-weight="500">APEX MGA HOLDINGS · Q4 BORDEREAU EXPORT</text>
                <text x="154" y="230">Partner: Apex Specialty MGA</text><text x="454" y="230">Quarter: 2026-Q4</text>
                <text x="154" y="278" fill="#80868E">Program</text><text x="324" y="278" fill="#80868E">Written Premium</text><text x="454" y="278" fill="#80868E">Incurred Losses</text>
                <text x="154" y="302" fill="#ECEDEE">Commercial Auto</text><text x="324" y="302" font-family="IBM Plex Mono, monospace">$1,250,000.00</text>
                <text x="154" y="326">Cyber Liability</text><text x="324" y="326" font-family="IBM Plex Mono, monospace">$840,000.00</text><text x="454" y="326" font-family="IBM Plex Mono, monospace">$294,000.00</text>
                <text x="154" y="350">General Liability</text><text x="324" y="350" font-family="IBM Plex Mono, monospace">$960,000.00</text><text x="454" y="350" font-family="IBM Plex Mono, monospace">$528,000.00</text>
                <text x="154" y="374">Grand Total</text><text x="324" y="374" font-family="IBM Plex Mono, monospace">$3,050,000.00</text><text x="454" y="374" font-family="IBM Plex Mono, monospace">$1,534,500.00</text>
              </g>
            </g>
            <rect x="448" y="286" width="130" height="24" fill="rgba(240,163,94,.18)" stroke="#F0A35E" stroke-width="1.5" class="d" style="animation-delay: 2.2s"/>
            <text x="454" y="302" font-size="10" fill="#F0A35E" font-family="IBM Plex Mono, monospace" class="d" style="animation-delay: 2.2s">$712,500.00</text>
          </svg>
        {/if}

        {#if vals.isCn}
          <svg viewBox="0 0 340 396" role="img" aria-label="Clicking 712,500 opens the exact cell C5 on sheet Q4_Bordereau of mga_apex_bordereau.xlsx" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <g class="d">
              <rect x="10" y="10" width="320" height="82" rx="12" fill="#0E1013" stroke="#2A2E35"/>
              <g font-size="9" fill="#5C626A" font-family="IBM Plex Mono, monospace" letter-spacing="1"><text x="26" y="32">PROGRAM</text><text x="314" y="32" text-anchor="end">INCURRED LOSSES</text></g>
              <path d="M10 42H330" stroke="#1E2127"/>
              <text x="26" y="72" font-size="13.5" fill="#ECEDEE">Commercial Auto</text>
            </g>
            <rect x="214" y="52" width="108" height="30" rx="6" fill="rgba(240,163,94,.14)" stroke="#F0A35E" class="d" style="animation-delay: 1.2s"/>
            <text x="314" y="72" font-size="13.5" text-anchor="end" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">712,500</text>
            <g style="animation: cursorN 1.2s cubic-bezier(.4,0,.2,1) both"><path d="M0 0 L0 15 L4 11.5 L7 18 L9.5 17 L6.6 10.6 L12 10.6 Z" fill="#ECEDEE" stroke="#08090B" stroke-width="1"/></g>
            <path d="M322 67 C340 67 340 287 330 287" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: 1.5s"/>
            <g class="d" style="animation-delay: 1.5s">
              <text x="10" y="136" font-size="10" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx <tspan fill="#5C626A">›</tspan> Q4_Bordereau <tspan fill="#5C626A">›</tspan> <tspan fill="#F0A35E">C5</tspan></text>
              <rect x="10" y="150" width="320" height="228" fill="#0B0C0F" stroke="#2A2E35"/>
              <rect x="10" y="150" width="320" height="20" fill="#111317"/>
              <rect x="10" y="150" width="24" height="228" fill="#111317"/>
              <rect x="184" y="150" width="14" height="228" fill="#14171B"/>
              <g stroke="#1E2127"><path d="M10 170H330M10 196H330M10 222H330M10 248H330M10 274H330M10 300H330M10 326H330M10 352H330M34 150V378M184 150V378M198 150V378"/></g>
              <g font-size="9" fill="#5C626A" font-family="IBM Plex Mono, monospace" text-anchor="middle"><text x="109" y="164">A</text><text x="191" y="164">B</text><text x="264" y="164">C</text><text x="22" y="187">1</text><text x="22" y="213">2</text><text x="22" y="239">3</text><text x="22" y="265">4</text><text x="22" y="291" fill="#F0A35E">5</text><text x="22" y="317">6</text><text x="22" y="343">7</text><text x="22" y="369">8</text></g>
              <g font-size="9.5" fill="#A3A9B0">
                <text x="40" y="187" font-weight="500">APEX MGA HOLDINGS · Q4 BORDEREAU EXPORT</text>
                <text x="40" y="213">Partner: Apex Specialty MGA</text><text x="204" y="213">Quarter: 2026-Q4</text>
                <text x="40" y="265" fill="#80868E">Program</text><text x="204" y="265" fill="#80868E">Incurred Losses</text>
                <text x="40" y="291" fill="#ECEDEE">Commercial Auto</text>
                <text x="40" y="317">Cyber Liability</text><text x="204" y="317" font-family="IBM Plex Mono, monospace">$294,000.00</text>
                <text x="40" y="343">General Liability</text><text x="204" y="343" font-family="IBM Plex Mono, monospace">$528,000.00</text>
                <text x="40" y="369">Grand Total</text><text x="204" y="369" font-family="IBM Plex Mono, monospace">$1,534,500.00</text>
              </g>
            </g>
            <rect x="198" y="274" width="132" height="26" fill="rgba(240,163,94,.18)" stroke="#F0A35E" stroke-width="1.5" class="d" style="animation-delay: 2.2s"/>
            <text x="204" y="291" font-size="9.5" fill="#F0A35E" font-family="IBM Plex Mono, monospace" class="d" style="animation-delay: 2.2s">$712,500.00</text>
          </svg>
        {/if}

        <!-- D: answers in milliseconds -->
        {#if vals.isD}
          <div style="padding: clamp(20px, 4vw, 36px); display: flex; flex-direction: column; justify-content: center; gap: 36px; min-height: 380px; box-sizing: border-box">
            <div style="display: flex; flex-wrap: wrap; align-items: flex-end; gap: 16px 28px">
              <svg viewBox={vals.msPix.vb} style={vals.msPix.style} role="img" aria-label="42 milliseconds">
                {#each vals.msPix.rects as r}<rect x={r.x} y={r.y} width={r.s} height={r.s} fill={r.f}/>{/each}
              </svg>
              <p style="margin: 0 0 6px; font-size: 16px; line-height: 1.5; color: #A3A9B0; max-width: 300px">Every query after the first, across all 1,000 benchmark workbooks.</p>
            </div>
            <div style="display: flex; flex-direction: column; gap: 18px">
              <div>
                <div style="display: flex; justify-content: space-between; font-size: 14px; color: #A3A9B0"><span>First query reads and indexes every file</span><span class="mono">258.5 ms</span></div>
                <div style="margin-top: 8px; height: 10px; border-radius: 3px; background: #14171B; overflow: hidden"><div style="height: 100%; width: 100%; background: #3A3F47; animation: bar 1.2s .2s cubic-bezier(.4,0,.2,1) both"></div></div>
              </div>
              <div>
                <div style="display: flex; justify-content: space-between; font-size: 14px; color: #ECEDEE"><span>Every query after</span><span class="mono" style="color: #F0A35E">42.0 ms</span></div>
                <div style="margin-top: 8px; height: 10px; border-radius: 3px; background: #14171B; overflow: hidden"><div style="height: 100%; width: 16.2%; background: #F0A35E; animation: bar .8s 1s cubic-bezier(.4,0,.2,1) both"></div></div>
              </div>
            </div>
          </div>
        {/if}
      </div>
      {/if}
    </div>
  </section>

  <!-- BENCHMARK -->
  <section class="sec" style="position: relative">
    <div class="wrap" style="display: grid; grid-template-columns: repeat(auto-fit, minmax(min(460px, 100%), 1fr)); align-items: center; gap: 24px 48px">
      <div>
        <p class="lbl">Public benchmark</p>
        <h2 class="h2" style="font-size: clamp(32px, 4vw, 52px)">1,000 messy workbooks. 10 corrupted on purpose. <span style="color: #F87171">All 10 caught.</span></h2>
        <p class="sub">Each bright dot is one workbook. No mapping files, no model calls.</p>
        <div style="margin-top: 24px; display: flex; flex-wrap: wrap; gap: 20px">
          <a href="https://github.com/jbcallv/shaledb/tree/main/benchmarks" style="font-size: 16px; text-decoration: none">Run it yourself →</a>
          <a href="/compare" style="font-size: 16px; text-decoration: none; color: #A3A9B0">Compare vs Python &amp; DuckDB →</a>
        </div>
      </div>
      <div style="position: relative; width: 100%; max-width: 600px; aspect-ratio: 1 / 1; margin: 0 auto">
        <canvas use:ref={vals.globeRef} aria-label="A rotating globe of 1,000 dots, one per benchmark workbook, with 10 red dots for the corrupted files linked to a held for review marker" style="position: absolute; inset: 0; width: 100%; height: 100%; display: block"></canvas>
      </div>
    </div>
    <div class="wrap" use:ref={vals.statsRef} style="margin-top: 40px; display: grid; grid-template-columns: repeat(auto-fit, minmax(min(250px, 100%), 1fr)); gap: 16px">
      {#each vals.stats as s}
        <div class="stat" style={s.box}>
          <span style={s.lblStyle}>{s.label}</span>
          <div style="margin-top: auto">
            <svg viewBox={s.pix.vb} style={s.pix.style} role="img" aria-label={s.value}>
              {#each s.pix.rects as r}<rect x={r.x} y={r.y} width={r.s} height={r.s} fill={r.f}/>{/each}
            </svg>
            <p style={s.capStyle}>{s.caption}</p>
          </div>
        </div>
      {/each}
    </div>
  </section>

  <!-- USE CASES -->
  <section id="teams" class="wrap sec">
    <div style="display: flex; flex-wrap: wrap; justify-content: space-between; align-items: flex-end; gap: 20px">
      <div><p class="lbl">Use cases</p><h2 class="h2">Ask the question your team actually has.</h2></div>
      <a href="/use-cases" class="btn btn-s">Explore use cases →</a>
    </div>
    <div style="margin-top: 48px; display: flex; flex-wrap: wrap; gap: 32px 56px; align-items: stretch">
      <div role="tablist" aria-label="Teams" class="team-tabs">
        {#each vals.teams as t}
          <button type="button" role="tab" aria-selected={t.on} onclick={t.pick} class={t.cls}><span style={t.titleStyle}>{t.label}</span><span style="font-size: 14px; color: #5C626A">{t.who}</span></button>
          {#if t.inline}
            <div class="case-panel inline-panel">
        <div>
          <p style="margin: 0; font-size: clamp(22px, 2.4vw, 30px); line-height: 1.25; letter-spacing: -0.02em; font-weight: 500">{vals.cur.q}</p>
        </div>

        {#if vals.cur.isFin}
          <div style="display: flex; flex-direction: column; gap: 20px">
            {#each vals.fin as b}
              <div class="bar-row">
                <span class="ga-l" style="font-size: 15px">{b.label}</span>
                <div class="ga-b" style="position: relative; height: 26px">
                  <div style={b.prem}></div>
                  <div style={b.loss}></div>
                  <span class="mono" style={b.txt}>{b.lossTxt}</span>
                </div>
                <span class="mono ga-r" style="font-size: 15px; text-align: right; color: #F0A35E">{b.ratio}</span>
              </div>
            {/each}
            <div style="display: flex; gap: 20px; font-size: 13px; color: #80868E"><span><span style="display: inline-block; width: 10px; height: 10px; background: #F0A35E; margin-right: 8px"></span>Incurred losses</span><span><span style="display: inline-block; width: 10px; height: 10px; background: #2A2E35; margin-right: 8px"></span>Written premium</span></div>
          </div>
        {/if}

        {#if vals.cur.isOps}
          <div style="display: flex; flex-direction: column; gap: 14px">
            {#each vals.ops as b}
              <div class="ops-row">
                <span class="ga-l" style="font-size: 15px">{b.label}</span>
                <div class="ga-b" style="position: relative; height: 22px; display: flex; align-items: center; gap: 10px; min-width: 0"><div style={b.bar}></div><span class="mono" style="font-size: 11px; color: #5C626A; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{b.src}</span></div>
                <span class="mono ga-r" style="font-size: 14px; text-align: right">{b.amt}</span>
              </div>
            {/each}
            <div style="display: flex; flex-wrap: wrap; gap: 6px 16px; padding-top: 14px; border-top: 1px dashed #2A1A1C; font-size: 14px; color: #F87171"><span style="min-width: 164px">draft_freight.xlsx</span><span style="color: #A3A9B0">Held: cell R9:C4 says "see email", not an amount</span></div>
          </div>
        {/if}

        {#if vals.cur.isAudW}
          <svg viewBox="0 0 640 250" role="img" aria-label="1,208,500 is the sum of 712,500 from mga_apex_bordereau.xlsx cell C5 and 496,000 from mga_beacon_claims.xlsx cell D3" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <path d="M320 76 C320 124 170 120 170 168" fill="none" stroke="#F0A35E" stroke-width="1.4" pathLength="1" class="ln" style="animation-delay: .3s"/>
            <path d="M320 76 C320 124 470 120 470 168" fill="none" stroke="#F0A35E" stroke-width="1.4" pathLength="1" class="ln" style="animation-delay: .5s"/>
            <g class="d"><rect x="210" y="16" width="220" height="60" rx="10" fill="#14171B" stroke="#F0A35E"/><text x="320" y="40" text-anchor="middle" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">COMMERCIAL AUTO · LOSSES</text><text x="320" y="64" text-anchor="middle" font-size="19" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">1,208,500</text></g>
            <g class="d" style="animation-delay: .9s"><rect x="40" y="168" width="260" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="58" y="192" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text><text x="58" y="212" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">Q4_Bordereau › C5</text><text x="282" y="224" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">712,500</text></g>
            <g class="d" style="animation-delay: 1.1s"><rect x="340" y="168" width="260" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="358" y="192" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_beacon_claims.xlsx</text><text x="358" y="212" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">LossRun › D3</text><text x="582" y="224" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">496,000</text></g>
          </svg>
        {/if}

        {#if vals.cur.isAudN}
          <svg viewBox="0 0 320 300" role="img" aria-label="1,208,500 is the sum of 712,500 from mga_apex_bordereau.xlsx cell C5 and 496,000 from mga_beacon_claims.xlsx cell D3" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <path d="M160 68 V116" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: .3s"/>
            <path d="M200 68 C200 88 308 82 308 108 V226 Q308 236 298 236 H296" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: .5s"/>
            <g class="d"><rect x="50" y="8" width="220" height="60" rx="10" fill="#14171B" stroke="#F0A35E"/><text x="160" y="32" text-anchor="middle" font-size="10.5" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">COMMERCIAL AUTO · LOSSES</text><text x="160" y="56" text-anchor="middle" font-size="18" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">1,208,500</text></g>
            <g class="d" style="animation-delay: .9s"><rect x="8" y="116" width="288" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="24" y="140" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text><text x="24" y="168" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">Q4_Bordereau › C5</text><text x="280" y="170" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">712,500</text></g>
            <g class="d" style="animation-delay: 1.1s"><rect x="8" y="202" width="288" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="24" y="226" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_beacon_claims.xlsx</text><text x="24" y="254" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">LossRun › D3</text><text x="280" y="256" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">496,000</text></g>
          </svg>
        {/if}

        {#if vals.cur.isAI}
          <div style="display: flex; flex-direction: column; gap: 14px; width: 100%">
            <div class="d" style="align-self: flex-end; max-width: min(460px, 82%); padding: 14px 18px; border-radius: 18px 18px 4px 18px; background: #ECEDEE; color: #111317; font-size: 15.5px; line-height: 1.45">What's our Commercial Auto loss ratio across partners?</div>
            <div class="d mono" style="animation-delay: .6s; align-self: flex-start; display: inline-flex; gap: 10px; align-items: center; padding: 8px 12px; border-radius: 8px; border: 1px solid #2A2E35; font-size: 12.5px; color: #A3A9B0"><span style="width: 7px; height: 7px; border-radius: 50%; background: #4ADE80"></span>shale_query · MCP · 4 ms · 1 file held</div>
            <div class="d" style="animation-delay: 1.2s; align-self: flex-start; max-width: min(560px, 88%); padding: 14px 18px; border-radius: 18px 18px 18px 4px; background: #1A1D22; border: 1px solid #2A2E35; font-size: 15.5px; line-height: 1.55">64.6%. Losses of 1,208,500 on 1,870,000 premium, from <span class="mono" style="font-size: 13.5px; color: #F0A35E">apex C5</span> and <span class="mono" style="font-size: 13.5px; color: #F0A35E">beacon D3</span>. One upload was held because its total didn't match.</div>
            <div class="d" style="animation-delay: 1.9s; align-self: flex-end; max-width: min(460px, 82%); padding: 14px 18px; border-radius: 18px 18px 4px 18px; background: #ECEDEE; color: #111317; font-size: 15.5px; line-height: 1.45">Which partner drives most of it?</div>
            <div class="d" style="animation-delay: 2.6s; align-self: flex-start; max-width: min(560px, 88%); padding: 14px 18px; border-radius: 18px 18px 18px 4px; background: #1A1D22; border: 1px solid #2A2E35; font-size: 15.5px; line-height: 1.55">Apex. 712,500 of the 1,208,500, about 59%, from <span class="mono" style="font-size: 13.5px; color: #F0A35E">apex C5</span>.</div>
          </div>
        {/if}

        {#if vals.cur.foot}<p class="mono" style="margin: auto 0 0; padding-top: 18px; border-top: 1px solid #1A1D22; font-size: 12px; line-height: 1.6; color: #5C626A">{vals.cur.foot}</p>{/if}
            </div>
          {/if}
        {/each}
      </div>
{#if vals.wide}
      <div class="panel case-panel">
        <div>
          <p style="margin: 0; font-size: clamp(22px, 2.4vw, 30px); line-height: 1.25; letter-spacing: -0.02em; font-weight: 500">{vals.cur.q}</p>
        </div>

        {#if vals.cur.isFin}
          <div style="display: flex; flex-direction: column; gap: 20px">
            {#each vals.fin as b}
              <div class="bar-row">
                <span class="ga-l" style="font-size: 15px">{b.label}</span>
                <div class="ga-b" style="position: relative; height: 26px">
                  <div style={b.prem}></div>
                  <div style={b.loss}></div>
                  <span class="mono" style={b.txt}>{b.lossTxt}</span>
                </div>
                <span class="mono ga-r" style="font-size: 15px; text-align: right; color: #F0A35E">{b.ratio}</span>
              </div>
            {/each}
            <div style="display: flex; gap: 20px; font-size: 13px; color: #80868E"><span><span style="display: inline-block; width: 10px; height: 10px; background: #F0A35E; margin-right: 8px"></span>Incurred losses</span><span><span style="display: inline-block; width: 10px; height: 10px; background: #2A2E35; margin-right: 8px"></span>Written premium</span></div>
          </div>
        {/if}

        {#if vals.cur.isOps}
          <div style="display: flex; flex-direction: column; gap: 14px">
            {#each vals.ops as b}
              <div class="ops-row">
                <span class="ga-l" style="font-size: 15px">{b.label}</span>
                <div class="ga-b" style="position: relative; height: 22px; display: flex; align-items: center; gap: 10px; min-width: 0"><div style={b.bar}></div><span class="mono" style="font-size: 11px; color: #5C626A; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{b.src}</span></div>
                <span class="mono ga-r" style="font-size: 14px; text-align: right">{b.amt}</span>
              </div>
            {/each}
            <div style="display: flex; flex-wrap: wrap; gap: 6px 16px; padding-top: 14px; border-top: 1px dashed #2A1A1C; font-size: 14px; color: #F87171"><span style="min-width: 164px">draft_freight.xlsx</span><span style="color: #A3A9B0">Held: cell R9:C4 says "see email", not an amount</span></div>
          </div>
        {/if}

        {#if vals.cur.isAudW}
          <svg viewBox="0 0 640 250" role="img" aria-label="1,208,500 is the sum of 712,500 from mga_apex_bordereau.xlsx cell C5 and 496,000 from mga_beacon_claims.xlsx cell D3" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <path d="M320 76 C320 124 170 120 170 168" fill="none" stroke="#F0A35E" stroke-width="1.4" pathLength="1" class="ln" style="animation-delay: .3s"/>
            <path d="M320 76 C320 124 470 120 470 168" fill="none" stroke="#F0A35E" stroke-width="1.4" pathLength="1" class="ln" style="animation-delay: .5s"/>
            <g class="d"><rect x="210" y="16" width="220" height="60" rx="10" fill="#14171B" stroke="#F0A35E"/><text x="320" y="40" text-anchor="middle" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">COMMERCIAL AUTO · LOSSES</text><text x="320" y="64" text-anchor="middle" font-size="19" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">1,208,500</text></g>
            <g class="d" style="animation-delay: .9s"><rect x="40" y="168" width="260" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="58" y="192" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text><text x="58" y="212" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">Q4_Bordereau › C5</text><text x="282" y="224" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">712,500</text></g>
            <g class="d" style="animation-delay: 1.1s"><rect x="340" y="168" width="260" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="358" y="192" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_beacon_claims.xlsx</text><text x="358" y="212" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">LossRun › D3</text><text x="582" y="224" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">496,000</text></g>
          </svg>
        {/if}

        {#if vals.cur.isAudN}
          <svg viewBox="0 0 320 300" role="img" aria-label="1,208,500 is the sum of 712,500 from mga_apex_bordereau.xlsx cell C5 and 496,000 from mga_beacon_claims.xlsx cell D3" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Sans', sans-serif">
            <path d="M160 68 V116" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: .3s"/>
            <path d="M200 68 C200 88 308 82 308 108 V226 Q308 236 298 236 H296" pathLength="1" fill="none" stroke="#F0A35E" stroke-width="1.4" class="ln" style="animation-delay: .5s"/>
            <g class="d"><rect x="50" y="8" width="220" height="60" rx="10" fill="#14171B" stroke="#F0A35E"/><text x="160" y="32" text-anchor="middle" font-size="10.5" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">COMMERCIAL AUTO · LOSSES</text><text x="160" y="56" text-anchor="middle" font-size="18" fill="#ECEDEE" font-family="IBM Plex Mono, monospace">1,208,500</text></g>
            <g class="d" style="animation-delay: .9s"><rect x="8" y="116" width="288" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="24" y="140" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_apex_bordereau.xlsx</text><text x="24" y="168" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">Q4_Bordereau › C5</text><text x="280" y="170" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">712,500</text></g>
            <g class="d" style="animation-delay: 1.1s"><rect x="8" y="202" width="288" height="70" rx="10" fill="#0B0C0F" stroke="#2A2E35"/><text x="24" y="226" font-size="11" fill="#A3A9B0" font-family="IBM Plex Mono, monospace">mga_beacon_claims.xlsx</text><text x="24" y="254" font-size="11" fill="#5C626A" font-family="IBM Plex Mono, monospace">LossRun › D3</text><text x="280" y="256" text-anchor="end" font-size="16" fill="#F0A35E" font-family="IBM Plex Mono, monospace">496,000</text></g>
          </svg>
        {/if}

        {#if vals.cur.isAI}
          <div style="display: flex; flex-direction: column; gap: 14px; width: 100%">
            <div class="d" style="align-self: flex-end; max-width: min(460px, 82%); padding: 14px 18px; border-radius: 18px 18px 4px 18px; background: #ECEDEE; color: #111317; font-size: 15.5px; line-height: 1.45">What's our Commercial Auto loss ratio across partners?</div>
            <div class="d mono" style="animation-delay: .6s; align-self: flex-start; display: inline-flex; gap: 10px; align-items: center; padding: 8px 12px; border-radius: 8px; border: 1px solid #2A2E35; font-size: 12.5px; color: #A3A9B0"><span style="width: 7px; height: 7px; border-radius: 50%; background: #4ADE80"></span>shale_query · MCP · 4 ms · 1 file held</div>
            <div class="d" style="animation-delay: 1.2s; align-self: flex-start; max-width: min(560px, 88%); padding: 14px 18px; border-radius: 18px 18px 18px 4px; background: #1A1D22; border: 1px solid #2A2E35; font-size: 15.5px; line-height: 1.55">64.6%. Losses of 1,208,500 on 1,870,000 premium, from <span class="mono" style="font-size: 13.5px; color: #F0A35E">apex C5</span> and <span class="mono" style="font-size: 13.5px; color: #F0A35E">beacon D3</span>. One upload was held because its total didn't match.</div>
            <div class="d" style="animation-delay: 1.9s; align-self: flex-end; max-width: min(460px, 82%); padding: 14px 18px; border-radius: 18px 18px 4px 18px; background: #ECEDEE; color: #111317; font-size: 15.5px; line-height: 1.45">Which partner drives most of it?</div>
            <div class="d" style="animation-delay: 2.6s; align-self: flex-start; max-width: min(560px, 88%); padding: 14px 18px; border-radius: 18px 18px 18px 4px; background: #1A1D22; border: 1px solid #2A2E35; font-size: 15.5px; line-height: 1.55">Apex. 712,500 of the 1,208,500, about 59%, from <span class="mono" style="font-size: 13.5px; color: #F0A35E">apex C5</span>.</div>
          </div>
        {/if}

        {#if vals.cur.foot}<p class="mono" style="margin: auto 0 0; padding-top: 18px; border-top: 1px solid #1A1D22; font-size: 12px; line-height: 1.6; color: #5C626A">{vals.cur.foot}</p>{/if}
      </div>
      {/if}
    </div>
  </section>

  <!-- SOURCES -->
  <section class="wrap sec">
    <div style="display: flex; flex-wrap: wrap; justify-content: space-between; align-items: flex-end; gap: 20px">
      <div><p class="lbl">Connectors</p><h2 class="h2">Works where your files already live.</h2><p class="sub">Drives, buckets and databases in. Postgres, Parquet, BI tools and agents out.</p></div>
      <a href="https://docs.shaledb.com/docs/connectors" class="btn btn-s">See connectors →</a>
    </div>
    <div class="only-wide" style="margin-top: 44px">
      <svg viewBox="0 0 1200 400" role="img" aria-label="Grid of sources such as Excel, CSV, PDF, Word, images, S3, Google Drive, Dropbox, SharePoint, OneDrive and Google Cloud Storage, all connected by lines to Postgres and AI agents" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Mono', monospace">
        <defs><radialGradient id="gfW" cx="50%" cy="50%" r="50%"><stop offset="55%" stop-color="#fff"/><stop offset="100%" stop-color="#000"/></radialGradient><mask id="gmW"><rect width="1200" height="400" fill="url(#gfW)"/></mask></defs>
        <g mask="url(#gmW)"><path d={vals.gridW.lines} stroke="#1A1D22" fill="none"/></g>
        {#each vals.gridW.routes as r}
          <path d={r.d} fill="none" stroke="rgba(240,163,94,.28)" stroke-width="1.4"/>
          <path d={r.d} fill="none" stroke="#F6B97F" stroke-width="2.2" stroke-linecap="round" class={r.cls}/>
        {/each}
        {#each vals.gridW.tiles as t}
          <g transform={t.tr}>
            <rect x="6" y="6" width="68" height="68" rx="14" fill="#111317" stroke={t.stroke}/>
            <text x="40" y="39" text-anchor="middle" font-size="14" font-weight="500" fill={t.color}>{t.glyph}</text>
            <text x="40" y="58" text-anchor="middle" font-size="9.5" fill="#80868E" font-family="IBM Plex Sans, sans-serif">{t.name}</text>
          </g>
        {/each}
      </svg>
    </div>
    <div class="only-narrow" style="margin-top: 36px">
      <svg viewBox="0 0 400 640" role="img" aria-label="Grid of sources connected by lines to Postgres and AI agents" style="display: block; width: 100%; height: auto; font-family: 'IBM Plex Mono', monospace">
        <defs><radialGradient id="gfN" cx="50%" cy="50%" r="50%"><stop offset="55%" stop-color="#fff"/><stop offset="100%" stop-color="#000"/></radialGradient><mask id="gmN"><rect width="400" height="640" fill="url(#gfN)"/></mask></defs>
        <g mask="url(#gmN)"><path d={vals.gridN.lines} stroke="#1A1D22" fill="none"/></g>
        {#each vals.gridN.routes as r}
          <path d={r.d} fill="none" stroke="rgba(240,163,94,.28)" stroke-width="1.4"/>
          <path d={r.d} fill="none" stroke="#F6B97F" stroke-width="2.2" stroke-linecap="round" class={r.cls}/>
        {/each}
        {#each vals.gridN.tiles as t}
          <g transform={t.tr}>
            <rect x="6" y="6" width="68" height="68" rx="14" fill="#111317" stroke={t.stroke}/>
            <text x="40" y="39" text-anchor="middle" font-size="14" font-weight="500" fill={t.color}>{t.glyph}</text>
            <text x="40" y="58" text-anchor="middle" font-size="9.5" fill="#80868E" font-family="IBM Plex Sans, sans-serif">{t.name}</text>
          </g>
        {/each}
      </svg>
    </div>
  </section>

  <!-- WALKTHROUGH -->
  <section id="demo" class="wrap sec">
    <div class="walk" style="position: relative; border-radius: 20px; overflow: hidden; aspect-ratio: 16 / 7.5; min-height: 380px; background: #0B0E14; border: 1px solid #1E2127">
      <img class="walk-img" src="/media/walkthrough_frame.jpg" alt="" style="position: absolute; left: 34%; top: -24%; width: 66%; height: 136%; object-fit: cover; object-position: 30% 60%; opacity: .85">
      <div style="position: absolute; inset: 0; background: linear-gradient(90deg, rgba(8,9,11,1) 0%, rgba(8,9,11,.96) 38%, rgba(8,9,11,.2) 75%, rgba(8,9,11,.35) 100%), linear-gradient(0deg, rgba(8,9,11,.9) 0%, rgba(8,9,11,0) 45%)"></div>
      <div class="walk-body" style="position: relative; height: 100%; padding: clamp(24px, 5vw, 56px); display: flex; flex-direction: column; justify-content: flex-end; gap: 16px; max-width: 560px; box-sizing: border-box">
        <p class="lbl">Walkthrough, 1:48</p>
        <p style="margin: 0; font-size: clamp(26px, 3.2vw, 40px); line-height: 1.12; letter-spacing: -0.025em; font-weight: 500">Three partners. Three layouts. One answer you can audit.</p>
        <button type="button" onclick={vals.openVideo} class="btn btn-p" style="align-self: flex-start; border: 0; cursor: pointer; font-family: 'IBM Plex Sans', sans-serif"><svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M3 1.5 12.5 7 3 12.5z" fill="#1A1206"/></svg>Watch the walkthrough</button>
      </div>
    </div>
  </section>

  <!-- SECURITY -->
  <section id="security" class="wrap sec">
    <div style="display: flex; flex-wrap: wrap; justify-content: space-between; align-items: flex-end; gap: 20px">
      <div><p class="lbl">Security</p><h2 class="h2">Your files never leave your walls.</h2></div>
      <a href="/security" class="btn btn-s">Security architecture →</a>
    </div>
    <div style="margin-top: 48px; border-bottom: 1px solid #1E2127">
      {#each vals.secRows as s}
        <div class="prow">
          <div style="display: flex; align-items: center; gap: 22px">
            <span style="flex: none; width: 40px; display: flex"><svg viewBox={s.pix.vb} style={s.pix.style} aria-hidden="true">{#each s.pix.rects as r}<rect x={r.x} y={r.y} width={r.s} height={r.s} fill={r.f}/>{/each}</svg></span>
            <span style="font-size: clamp(22px, 2.4vw, 30px); letter-spacing: -0.02em; font-weight: 400">{s.title}</span>
          </div>
          <p style="margin: 0; font-size: 18px; line-height: 1.6; color: #8A9098; font-weight: 300">{s.text}</p>
        </div>
      {/each}
    </div>
  </section>

  <!-- ENGINEERS -->
  <section id="developers" class="wrap sec" style="display: grid; grid-template-columns: repeat(auto-fit, minmax(min(420px, 100%), 1fr)); gap: 40px 64px; align-items: center">
    <div>
      <p class="lbl">For engineers</p>
      <h2 class="h2" style="font-size: clamp(30px, 3.6vw, 46px)">Declare the table you want. Run it anywhere.</h2>
      <p class="sub">Name the columns you want. Shale finds them in every file, whatever the layout, and keeps the source cell for each value.</p>
      <p style="margin: 14px 0 0; font-size: 16px; line-height: 1.6; color: #A3A9B0">The same query runs from the CLI, HTTP, Python or MCP.</p>
      <div role="tablist" aria-label="Install" style="margin-top: 24px; display: inline-flex; gap: 4px; padding: 4px; border: 1px solid #1E2127; border-radius: 10px; background: #0E1013">
        {#each vals.installs as m}
          <button type="button" role="tab" aria-selected={m.on} onclick={m.pick} style={m.tabStyle}>{m.label}</button>
        {/each}
      </div>
      <button type="button" onclick={vals.copy} style="margin-top: 12px; display: flex; align-items: center; gap: 12px; width: 100%; max-width: 420px; min-height: 48px; padding: 0 16px; border: 1px solid #2A2E35; border-radius: 10px; background: #0E1013; font: 400 15px 'IBM Plex Mono', monospace; color: #ECEDEE; cursor: pointer; text-align: left">
        <span style="color: #80868E">$</span><span style="flex: 1; min-width: 0; overflow-x: auto; white-space: nowrap">{vals.installCmd}</span><span style="font-family: 'IBM Plex Sans', sans-serif; font-size: 14px; font-weight: 500; color: #F0A35E">{vals.copyLabel}</span>
      </button>
    </div>
    <div style="background: #0B0D10; border: 1px solid #1E2127; border-radius: 14px; overflow: hidden">
      <div style="display: flex; justify-content: space-between; padding: 12px 20px; border-bottom: 1px solid #1E2127; font: 400 13px 'IBM Plex Mono', monospace; color: #80868E"><span>partner_losses.shql</span><span>ShaleQL</span></div>
      <pre style="margin: 0; padding: clamp(16px, 4vw, 22px) clamp(14px, 4vw, 20px); font: 400 clamp(11.5px, 3vw, 14px)/1.75 'IBM Plex Mono', monospace; color: #ECEDEE; white-space: pre-wrap; overflow-wrap: anywhere"><span style="color: #F0A35E">FROM</span> source(<span style="color: #9FD4B5">"gdrive://Finance/Partners"</span>)
<span style="color: #F0A35E">EXTRACT</span> {'{'}
  program: <span style="color: #8FB8DE">STRING</span>,
  premium: <span style="color: #8FB8DE">CURRENCY</span>,
  losses:  <span style="color: #8FB8DE">CURRENCY</span>
{'}'}
<span style="color: #F0A35E">WITH PROVENANCE</span>
<span style="color: #F0A35E">INTO</span> postgres(
  <span style="color: #9FD4B5">"postgres://fin-prod/reporting"</span>,
  table = <span style="color: #9FD4B5">"partner_losses"</span>
)</pre>
    </div>
  </section>

  <!-- PRICING -->
  <section id="pricing" class="wrap sec">
    <p class="lbl">Pricing</p>
    <h2 class="h2">Free to build with. Pay when we run it.</h2>
    <div class="only-narrow" style="margin-top: 36px">
      <div style="display: flex; flex-direction: column; gap: 14px">
        {#each vals.planCards as p}
          <div style={p.box}>
            <span class="mono" style="font-size: 12px; letter-spacing: .14em; text-transform: uppercase; color: #80868E">{p.name}</span>
            <span style="font-size: 34px; font-weight: 500; letter-spacing: -0.03em">{p.price}<span style="font-size: 15px; font-weight: 400; color: #80868E">{p.per}</span></span>
            <span style="font-size: 15px; line-height: 1.5; color: #8A9098">{p.blurb}</span>
            <ul style="margin: 6px 0 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 8px; font-size: 14.5px; color: #A3A9B0">
              {#each p.items as it}<li style="display: flex; gap: 10px"><span style="flex: none; margin-top: 7px; width: 6px; height: 6px; background: #F0A35E"></span>{it}</li>{/each}
            </ul>
            <a href={p.href} class={p.btn} style="margin-top: 8px; justify-content: center">{p.cta}</a>
          </div>
        {/each}
      </div>
    </div>
    <div class="only-wide" style="margin-top: 44px; overflow-x: auto">
      <div class="price-grid">
        <div style="display: flex; align-items: flex-end; padding: 28px 22px; font-size: 14px; color: #5C626A">Compare plans</div>
        {#each vals.plans as p}
          <div class={p.cls} style="padding: 28px 22px; display: flex; flex-direction: column; gap: 10px">
            <span class="mono" style="font-size: 12px; letter-spacing: .14em; text-transform: uppercase; color: #80868E">{p.name}</span>
            <span style="font-size: 36px; font-weight: 500; letter-spacing: -0.03em; color: #ECEDEE">{p.price}<span style="font-size: 15px; font-weight: 400; color: #80868E">{p.per}</span></span>
            <span style="font-size: 14.5px; line-height: 1.5; color: #8A9098; min-height: 44px">{p.blurb}</span>
            <a href={p.href} class={p.btn} style="margin-top: 6px; min-height: 42px; font-size: 15px; justify-content: center">{p.cta}</a>
          </div>
        {/each}
        {#each vals.priceRows as row}
          <div style="color: #A3A9B0">{row.label}</div>
          {#each row.cells as c}<div class={c.cls}><span style={c.style}>{c.v}</span></div>{/each}
        {/each}
      </div>
    </div>
  </section>

  <!-- FAQ -->
  <section id="faq" class="wrap sec">
    <div style="display: flex; flex-wrap: wrap; justify-content: space-between; align-items: flex-end; gap: 20px">
      <div><p class="lbl">FAQ</p><h2 class="h2">Common questions.</h2></div>
      <a href="/faq" class="btn btn-s">All questions →</a>
    </div>
    <div style="margin-top: 40px; border-top: 1px solid #1E2127">
      {#each HOME_FAQS as item}
        <details class="faq-row">
          <summary>{item.q}</summary>
          <p>{item.a}</p>
        </details>
      {/each}
    </div>
  </section>

  <!-- FINAL CTA -->
  <section class="wrap sec">
    <div style="position: relative; text-align: center; padding: 120px 20px">
      <div aria-hidden="true" style="position: absolute; inset: -40px 0; pointer-events: none; background-image: radial-gradient(circle at center, #2A2E35 1px, transparent 1.4px); background-size: 20px 20px; -webkit-mask-image: radial-gradient(ellipse 50% 50% at 50% 50%, #000 15%, transparent 100%); mask-image: radial-gradient(ellipse 50% 50% at 50% 50%, #000 15%, transparent 100%)"></div>
      <div style="position: relative">
      <svg width="120" height="88" viewBox="3.5 4 27.5 20" aria-hidden="true" style="display: block; margin: 0 auto"><path d="M7 4h21l-3.5 5.5H3.5z" fill="#F0A35E"/><path d="M10 11.25h21l-3.5 5.5H6.5z" fill="#F0A35E" opacity=".62"/><path d="M7 18.5h21L24.5 24H3.5z" fill="#F0A35E" opacity=".34"/></svg>
      <p style="margin: 32px auto 0; max-width: 720px; font-size: clamp(32px, 4.4vw, 54px); line-height: 1.05; letter-spacing: -0.035em; font-weight: 500">Bring us two of your messiest files.</p>
      <p style="margin: 16px auto 0; max-width: 520px; font-size: 18px; line-height: 1.55; color: #A3A9B0; font-weight: 300">In 15 minutes we'll query them live and show you what reconciles, what doesn't, and where every number came from.</p>
      <div style="margin-top: 30px; display: flex; flex-wrap: wrap; justify-content: center; gap: 12px">
        <a href="https://eximotech.zohobookings.com/4939300000000042045" class="btn btn-p">Book a 15-min data audit</a>
        <a href="mailto:sales@eximotech.com" class="btn btn-s">sales@eximotech.com</a>
      </div>
      </div>
    </div>
  </section>
  </main>

  <!-- FOOTER -->
  <footer class="wrap" style="padding-top: 80px; padding-bottom: 40px">
    <div class="foot" style="border-top: 1px solid #1E2127; padding-top: 32px">
      <a href="/" aria-label="ShaleDB home" style="display: flex; align-items: center; gap: 9px; text-decoration: none; color: #ECEDEE">
        <svg width="24" height="18" viewBox="3.5 4 27.5 20" aria-hidden="true"><path d="M7 4h21l-3.5 5.5H3.5z" fill="#F0A35E"/><path d="M10 11.25h21l-3.5 5.5H6.5z" fill="#F0A35E" opacity=".62"/><path d="M7 18.5h21L24.5 24H3.5z" fill="#F0A35E" opacity=".34"/></svg>
        <span style="font-size: 17px; font-weight: 600; letter-spacing: -0.01em">shale<span style="color: #80868E">db</span></span>
      </a>
      <nav aria-label="Footer" class="foot-links">
        <a href="/use-cases">Use cases</a><a href="/compare">Compare</a><a href="/security">Security</a><a href="/faq">FAQ</a><a href="https://docs.shaledb.com">Docs</a><a href="https://dashboard.shaledb.com">Dashboard</a><a href="#pricing">Pricing</a><a href="https://github.com/jbcallv/shaledb">GitHub</a><a href="/privacy">Privacy</a><a href="/terms">Terms</a>
      </nav>
    </div>
    <div class="foot" style="margin-top: 28px; font-size: 13.5px; color: #5C626A">
      <span>© 2026 ShaleDB</span>
      <a href="mailto:sales@eximotech.com" style="color: #80868E; text-decoration: none">sales@eximotech.com</a>
    </div>
  </footer>

  <!-- VIDEO LIGHTBOX -->
  {#if vals.video}
    <div role="dialog" aria-modal="true" aria-label="Walkthrough video" style="position: fixed; inset: 0; z-index: 50; background: rgba(4,5,6,.88); backdrop-filter: blur(6px); display: flex; align-items: center; justify-content: center; padding: 24px; animation: fade .25s ease-out both">
      <div style="position: relative; width: min(1120px, 100%); aspect-ratio: 16 / 9; border-radius: 14px; overflow: hidden; border: 1px solid #2A2E35; background: #000; animation: rise .35s ease-out both">
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src="/media/exec_walkthrough_1080p.mp4" poster="/media/exec_walkthrough_poster.jpg" controls autoplay playsinline style="width: 100%; height: 100%; display: block; background: #000"></video>
      </div>
      <button type="button" onclick={vals.closeVideo} aria-label="Close video" style="position: absolute; top: 20px; right: 20px; width: 44px; height: 44px; border-radius: 50%; border: 1px solid #2A2E35; background: #111317; color: #ECEDEE; font-size: 20px; cursor: pointer">×</button>
    </div>
  {/if}
</div>
