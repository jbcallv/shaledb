# Executive walkthrough video (source)

The 1:48 walkthrough in `media/demos/exec_walkthrough_1080p.mp4` is rendered from `index.html`:
one deterministic timeline (`render(t)`), screenshotted frame by frame at 1920x1080, 30 fps.
Every line of terminal output comes from the real engine via `gen_data.py`.

```bash
# from the repo root
cargo build --release --bin shale
python3 media/exec-video/gen_data.py          # refresh data.js with real output
cd media/exec-video && npm install            # fonts
node render.cjs                               # writes seg/*.mp4 (needs Playwright + ffmpeg)
ffmpeg -f concat -safe 0 -i seg/list.txt -c copy walkthrough.mp4
node poster.cjs                               # README poster frame
```

Change copy or timing in `index.html` (`CAPS` for captions, `SCREENS` for terminal beats),
delete only the affected `seg/sNN.mp4` files, and re-run `render.cjs`: it skips finished segments.
