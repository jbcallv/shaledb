"""Capture real engine output for the walkthrough video. Run from the repo root."""
import json, re, subprocess, tempfile

S = "target/release/shale"
cache = tempfile.mkdtemp()

def run(args):
    r = subprocess.run([S, "--cache-dir", cache] + args, capture_output=True, text=True)
    return (r.stdout + r.stderr).rstrip("\n").split("\n")

ms = lambda lines: int(re.search(r"elapsed=(\d+)ms", " ".join(lines)).group(1))
schemas = run(["schemas", "./examples/industries/insurance/data", "--format", "table"])
loss1 = run(["run", "examples/industries/insurance/loss_ratio_by_program.shql"])  # first read
loss2 = run(["run", "examples/industries/insurance/loss_ratio_by_program.shql"])  # warm
ob = run(["run", "examples/industries/logistics-3pl/rate_overbilling.shql"])
rows = [[m[1], float(m[2]), float(m[3])] for l in loss1
        if (m := re.match(r"\|\s*([A-Za-z ]+?)\s*\|\s*([\d.]+)\s*\|\s*([\d.]+)\s*\|", l))]
D = dict(schemas=schemas, lossShql=open("examples/industries/insurance/loss_ratio_by_program.shql").read().rstrip("\n"),
         lossOut1=loss1, lossOut2=loss2, obOut=ob, coldMs=ms(loss1), warmMs=ms(loss2), lossRows=rows)
open("media/exec-video/data.js", "w").write("const D=" + json.dumps(D, indent=1) + ";\n")
