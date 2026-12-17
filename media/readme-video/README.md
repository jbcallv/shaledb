# README hero animation (source)

14-second, 1080x620 loop shown at the top of the repo README (`docs/assets/readme_hero.gif`),
with a compact H.264 companion at `media/demos/readme_hero.mp4`.

The table and quarantine line are the real output of:

```bash
cd examples/industries
shale query 'FROM source("./insurance") MODE QUARANTINE EXTRACT { program: STRING, written_premium: CURRENCY, incurred_losses: CURRENCY } WITH PROVENANCE'
```

The benchmark card uses `benchmarks/latest_results.json`
(`BENCH_FILES=1000 BENCH_BAD=10 python3 benchmarks/run_benchmark.py`).

## Render

```bash
cd media/readme-video && npm install          # fonts (Playwright + ffmpeg must be installed)
node render.cjs --frames 2 6 12.5             # preview PNGs
node render.cjs                               # -> media/demos/readme_hero.mp4 (24 fps, PNG capture)
node render.cjs --pngdir /tmp/rh              # lossless 20 fps frames for the GIF

# GIF: two-pass diff palette from the lossless frames (< 1.8 MB)
ffmpeg -y -framerate 20 -i /tmp/rh/%04d.png -vf "scale=960:-1:flags=lanczos,palettegen=stats_mode=diff" /tmp/palette.png
ffmpeg -y -framerate 20 -i /tmp/rh/%04d.png -i /tmp/palette.png \
  -lavfi "scale=960:-1:flags=lanczos [x]; [x][1:v] paletteuse=dither=bayer:bayer_scale=3:diff_mode=rectangle" \
  ../../docs/assets/readme_hero.gif
```

The GIF is built from PNG frames rather than the MP4: H.264 noise changes every pixel each frame,
which defeats `diff_mode=rectangle` and pushes the GIF to ~2.9 MB.
