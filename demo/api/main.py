"""ShaleDB no-ETL finance demo: FastAPI on top of spreadsheets.

There is no database and no import step. Every endpoint runs a ShaleQL query
(see ../queries/*.shql) against the files in ../data, then computes statistics
on the verified rows. Drop new files into ../data/inbox and explore them at
/api/files.
"""

from __future__ import annotations

import math
import os
import re
import time
from collections import defaultdict
from datetime import date
from pathlib import Path

from fastapi import FastAPI, HTTPException, Query, Request
from fastapi.responses import FileResponse, JSONResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel

from . import shale, stats

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
WEB = ROOT / "web"
SHEET_EXT = {".xlsx", ".xls", ".ods", ".csv", ".tsv", ".json", ".jsonl", ".pdf", ".docx", ".pptx", ".txt", ".png", ".jpg", ".jpeg"}

app = FastAPI(title="ShaleDB no-ETL finance demo", version="0.1.0")


@app.exception_handler(shale.ShaleError)
async def shale_error(_, exc: shale.ShaleError):
    return JSONResponse(status_code=502, content={"error": str(exc)})


def _num(v) -> float | None:
    return float(v) if isinstance(v, (int, float)) and not math.isnan(v) else None


def _r(x, nd=1):
    return None if x is None else round(x, nd)


# ---------------------------------------------------------------- health / overview
@app.get("/api/health")
def health():
    files = [p for p in DATA.rglob("*") if p.is_file() and p.suffix.lower() in SHEET_EXT]
    return {
        "engine": shale.health(),
        "files": len(files),
        "bytes": sum(p.stat().st_size for p in files),
        "public": PUBLIC,
    }


# ---------------------------------------------------------------- revenue
@app.get("/api/revenue")
def revenue():
    t0 = time.perf_counter()
    res = shale.run_named("revenue_by_firm")

    firms: dict[str, dict] = {}
    for r in res.rows:  # a fuzzy join can match a firm twice; keep the first
        firms.setdefault(r["firm"].strip(), r)
    rows = list(firms.values())

    def val(r, k):
        v = _num(r.get(k))
        return v if v and v > 0 else None  # 0 means "not reported" in these rankings

    totals = {y: sum(v for r in rows if (v := val(r, f"rev_{y}"))) for y in (2000, 2001, 2002)}
    reported = {y: sum(1 for r in rows if val(r, f"rev_{y}")) for y in (2000, 2001, 2002)}

    growth = []  # 2001 -> 2002, firms that reported both years
    for r in rows:
        a, b = val(r, "rev_2001"), val(r, "rev_2002")
        if a and b:
            growth.append({"firm": r["firm"], "rev_2001": a, "rev_2002": b, "growth_pct": (b / a - 1) * 100})
    g = [x["growth_pct"] for x in growth]

    cagr = []
    for r in rows:
        a, c = val(r, "rev_2000"), val(r, "rev_2002")
        if a and c and val(r, "rev_2001"):
            cagr.append(((c / a) ** 0.5 - 1) * 100)

    big = [x for x in growth if x["rev_2001"] >= 250_000]  # ignore tiny bases for leaderboards
    movers_up = sorted(big, key=lambda x: -x["growth_pct"])[:5]
    movers_down = sorted(big, key=lambda x: x["growth_pct"])[:5]

    size_vs_growth = stats.spearman([math.log10(x["rev_2001"]) for x in growth], g)
    conc = stats.concentration([v for r in rows if (v := val(r, "rev_2002"))], top=10)
    share_down = stats.pct(sum(1 for x in g if x < 0), len(g))
    s = stats.summary(g)

    insights = [
        f"{len(rows)} firms matched across both spreadsheets by fuzzy name, with no ID column in common.",
        (f"The median firm's revenue {'rose' if s['median'] >= 0 else 'fell'} {abs(s['median']):.1f}% from 2001 to 2002, "
         f"and {share_down:.0f}% of firms shrank.")
        if g else "Not enough firms reported both years.",
        f"The middle half of firms landed between {s['p25']:+.1f}% and {s['p75']:+.1f}% growth." if g else "",
        f"Top 10 firms hold {conc['top_share']:.0f}% of 2002 revenue (HHI {conc['hhi']:.0f})." if conc["top_share"] else "",
        (
            "Firm size says little about growth"
            if size_vs_growth is None or abs(size_vs_growth) < 0.3
            else ("Bigger firms grew slower than small ones" if size_vs_growth < 0 else "Bigger firms grew faster")
        )
        + (f" (Spearman ρ = {size_vs_growth:.2f})." if size_vs_growth is not None else "."),
        f"Firms with all three years compounded at a median {st_median(cagr):+.1f}% a year." if cagr else "",
    ]

    return {
        "meta": res.meta() | {"api_ms": _r((time.perf_counter() - t0) * 1000)},
        "insights": [i for i in insights if i],
        "kpis": {
            "firms": len(rows),
            "revenue_2002": totals[2002],
            "median_growth": _r(s.get("median")),
            "share_shrinking": _r(share_down),
        },
        "totals_by_year": [{"year": y, "revenue": totals[y], "firms_reporting": reported[y]} for y in totals],
        "growth_histogram": stats.histogram(g, [-100, -50, -25, -10, 0, 10, 25, 50, 100]),
        "growth_summary": s,
        "movers_up": movers_up,
        "movers_down": movers_down,
        "scatter": [{"x": x["rev_2001"], "y": x["growth_pct"], "firm": x["firm"]} for x in growth],
    }


def st_median(xs):
    return stats.summary(xs)["median"]


@app.get("/api/quality")
def quality():
    """The same 2001 file read strictly. Shows that bad cells are caught, not guessed."""
    res = shale.run_named("revenue_strict_check")
    return {"meta": res.meta(), "quarantined": res.quarantined, "rows": len(res.rows)}


# ---------------------------------------------------------------- disbursements
@app.get("/api/disbursements")
def disbursements():
    t0 = time.perf_counter()
    res = shale.run_named("disbursements")

    seen, checks = set(), []
    for r in res.rows:
        amt, d = _num(r.get("amount")), r.get("date")
        if not amt or amt <= 0 or not d:
            continue
        key = (d, round(amt, 2), r.get("check_no"))
        if key in seen:  # the same check copied onto two tabs
            continue
        seen.add(key)
        checks.append({**r, "amount": amt, "day": date.fromisoformat(d)})

    amounts = [c["amount"] for c in checks]
    s = stats.summary(amounts)

    monthly = defaultdict(lambda: {"total": 0.0, "count": 0})
    weekday = defaultdict(float)
    for c in checks:
        m = monthly[c["day"].strftime("%Y-%m")]
        m["total"] += c["amount"]
        m["count"] += 1
        weekday[c["day"].strftime("%a")] += c["amount"]

    fence = stats.iqr_outliers(amounts)
    outliers = sorted(
        ({"date": c["date"], "amount": c["amount"], "memo": c.get("explanation") or "", "source": c["_provenance"]}
         for c in checks if fence and c["amount"] > fence),
        key=lambda x: -x["amount"],
    )
    round_share = stats.pct(sum(1 for a in amounts if a >= 100 and a % 100 == 0), len(amounts))
    bf = stats.benford(amounts)

    # Possible duplicate payments: same payee and amount within 7 days
    dupes = 0
    by_key = defaultdict(list)
    for c in checks:
        by_key[((c.get("recipient") or "").strip().lower(), round(c["amount"], 2))].append(c["day"])
    for days in by_key.values():
        days.sort()
        dupes += sum(1 for a, b in zip(days, days[1:]) if (b - a).days <= 7)

    peak = max(monthly.items(), key=lambda kv: kv[1]["total"]) if monthly else None
    weekend = stats.pct(weekday.get("Sat", 0) + weekday.get("Sun", 0), sum(weekday.values()))
    insights = [
        f"{len(checks)} checks pulled from 4 tabs whose columns don't line up, de-duplicated across tabs.",
        f"Median check is ${s['median']:,.2f} but the mean is ${s['mean']:,.2f}: a few large payments skew spending."
        if amounts else "",
        f"{len(outliers)} checks sit above the outlier fence of ${fence:,.0f} (Q3 + 3×IQR)." if fence else "",
        f"Busiest month was {peak[0]} with ${peak[1]['total']:,.0f} across {peak[1]['count']} checks." if peak else "",
        f"First digits show {bf['verdict']} with Benford's law (MAD {bf['mad']:.3f})." if bf["mad"] is not None else "",
        f"{round_share:.0f}% of checks over $100 are exact round hundreds." if round_share is not None else "",
        f"{dupes} possible duplicate payments (same payee and amount within a week)." if dupes else "No likely duplicate payments found.",
        f"{weekend:.0f}% of dollars were paid out on weekends." if weekend is not None else "",
    ]

    return {
        "meta": res.meta() | {"api_ms": _r((time.perf_counter() - t0) * 1000)},
        "insights": [i for i in insights if i],
        "kpis": {
            "checks": len(checks),
            "total": s.get("total"),
            "median": s.get("median"),
            "outliers": len(outliers),
        },
        "monthly": [{"month": k, **v} for k, v in sorted(monthly.items())],
        "weekday": [{"day": d, "total": weekday.get(d, 0)} for d in ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")],
        "summary": s,
        "outliers": outliers[:10],
        "benford": bf,
        "duplicates": dupes,
    }


# ---------------------------------------------------------------- training program
@app.get("/api/training")
def training():
    t0 = time.perf_counter()
    res = shale.run_named("training_by_company")
    rows = [
        r for r in res.rows
        if r.get("company_name") and "total" not in r["company_name"].lower() and _num(r.get("total_public_cost"))
    ]
    for r in rows:
        r["savings_rate"] = (_num(r["total_rise_savings"]) or 0) / r["total_public_cost"] * 100
        r["cost_per_person"] = (_num(r["total_rise_cost"]) or 0) / max(r.get("class_participants") or 1, 1)

    public = sum(r["total_public_cost"] for r in rows)
    paid = sum(_num(r["total_rise_cost"]) or 0 for r in rows)
    saved = sum(_num(r["total_rise_savings"]) or 0 for r in rows)
    people = sum(r.get("class_participants") or 0 for r in rows)
    mismatches = [  # the report's own math: savings should equal public cost minus program cost
        r["company_name"] for r in rows
        if abs((r["total_public_cost"] - (_num(r["total_rise_cost"]) or 0)) - (_num(r["total_rise_savings"]) or 0)) > 0.5
    ]
    rates = [r["savings_rate"] for r in rows]
    s = stats.summary(rates)
    conc = stats.concentration([r.get("class_participants") or 0 for r in rows], top=5)
    vol_vs_rate = stats.spearman([r.get("class_participants") or 0 for r in rows], rates)
    top = sorted(rows, key=lambda r: -(_num(r["total_rise_savings"]) or 0))[:8]

    insights = [
        f"{len(rows)} employers sent {people:,} people to training in 2002.",
        f"They saved ${saved:,.0f} against public prices: {stats.pct(saved, public):.1f}% overall." if public else "",
        f"Savings rates range from {s['min']:.0f}% to {s['max']:.0f}% (median {s['median']:.0f}%)." if rates else "",
        f"The 5 largest employers account for {conc['top_share']:.0f}% of trainees (Gini {conc['gini']:.2f})." if conc["top_share"] else "",
        (
            "Employers sending more people did not get a better rate"
            if vol_vs_rate is None or abs(vol_vs_rate) < 0.3
            else ("Higher volume came with better rates" if vol_vs_rate > 0 else "Higher volume came with worse rates")
        )
        + (f" (Spearman ρ = {vol_vs_rate:.2f})." if vol_vs_rate is not None else "."),
        "Every row checks out: savings = public cost − program cost."
        if not mismatches else f"{len(mismatches)} rows don't add up: savings ≠ public cost − program cost.",
    ]

    return {
        "meta": res.meta() | {"api_ms": _r((time.perf_counter() - t0) * 1000)},
        "insights": [i for i in insights if i],
        "kpis": {"employers": len(rows), "trainees": people, "saved": saved, "savings_rate": _r(stats.pct(saved, public))},
        "top_savers": [
            {"company": r["company_name"], "saved": _num(r["total_rise_savings"]), "rate": _r(r["savings_rate"]),
             "participants": r.get("class_participants"), "source": r["_provenance"]}
            for r in top
        ],
        "rate_histogram": stats.histogram(rates, [0, 30, 40, 50, 60, 70]),
        "scatter": [{"x": r.get("class_participants") or 0, "y": r["savings_rate"], "company": r["company_name"]} for r in rows],
        "mismatches": mismatches,
    }


# ---------------------------------------------------------------- explore your own files
def _safe(rel: str) -> Path:
    p = (DATA / rel).resolve()
    if DATA.resolve() not in p.parents and p != DATA.resolve():
        raise HTTPException(400, "Path must be inside ./data")
    return p


@app.get("/api/files")
def list_files():
    out = []
    for p in sorted(DATA.rglob("*")):
        if p.is_file() and p.suffix.lower() in SHEET_EXT:
            out.append({"path": p.relative_to(DATA).as_posix(), "folder": p.parent.relative_to(DATA).as_posix(),
                        "bytes": p.stat().st_size})
    return out


@app.get("/api/files/preview")
def preview(path: str = Query(..., description="Path relative to ./data")):
    p = _safe(path)
    if not p.is_file():
        raise HTTPException(404, "File not found")
    uri = f"./data/{p.relative_to(DATA.resolve()).as_posix()}"
    t0 = time.perf_counter()
    raw = shale.inspect(uri)
    disc = shale.schemas(uri)
    discover_ms = (time.perf_counter() - t0) * 1000
    sheets = [
        {"name": sh["name"], "rows": sh["rows"], "cols": sh["cols"], "preview": sh["preview"][:12]}
        for f in raw.get("files", []) for sh in f.get("sheets", []) if sh.get("rows")
    ]
    # Best effort: let Shale infer a schema for the whole file. When a workbook mixes
    # very different sheets this can fail; the raw preview and layouts still show.
    extracted, extract_error, meta = None, None, None
    try:
        res = shale.run(f'FROM source("{uri}")\nMODE SEMANTIC\nEXTRACT *\nLIMIT 100\nWITH PROVENANCE')
        extracted = {"columns": res.columns, "rows": res.rows}
        meta = res.meta()
    except shale.ShaleError as e:
        extract_error = str(e)
    return {
        "discover_ms": round(discover_ms, 1),
        "sheets": sheets,
        "layouts": [
            {"sheet": c.get("sheet_name"), "columns": c.get("columns", []), "files": c.get("file_count")}
            for c in disc.get("clusters", [])
        ],
        "extracted": extracted,
        "extract_error": extract_error,
        "meta": meta,
    }


class QueryIn(BaseModel):
    query: str


# Hosted mode (PUBLIC_DEMO=1): the playground may only read the bundled sample
# files, may not write anywhere, and is rate limited per client.
PUBLIC = os.environ.get("PUBLIC_DEMO") == "1"
_SOURCE = re.compile(r"""source\s*\(\s*(["'])(.*?)\1""", re.I)
_hits: dict[str, list[float]] = defaultdict(list)


def _guard(query: str, request: Request) -> None:
    if len(query) > 4000:
        raise HTTPException(400, "Query too long for the hosted demo.")
    if re.search(r"\bINTO\b", query, re.I):
        raise HTTPException(400, "INTO is disabled on the hosted demo. Clone the repo to write output.")
    paths = [m.group(2) for m in _SOURCE.finditer(query)]
    if "source" in query.lower() and not paths:
        raise HTTPException(400, "Use source(\"./data/...\") with a quoted path.")
    for path in paths:
        if not path.startswith("./data/") or ".." in path or "~" in path:
            raise HTTPException(400, "The hosted demo can only read ./data/. Clone the repo to query your own files.")
    ip = (request.headers.get("x-forwarded-for") or (request.client.host if request.client else "?")).split(",")[0].strip()
    now = time.time()
    recent = [t for t in _hits[ip] if now - t < 60]
    if len(recent) >= 20:
        raise HTTPException(429, "Slow down: 20 playground queries per minute.")
    _hits[ip] = recent + [now]


@app.post("/api/query")
def run_query(body: QueryIn, request: Request):
    """Playground: run ShaleQL against ./data."""
    if PUBLIC:
        _guard(body.query, request)
    res = shale.run(body.query)
    return {"meta": res.meta(), "columns": res.columns, "rows": res.rows[:1000]}


# ---------------------------------------------------------------- web
app.mount("/static", StaticFiles(directory=WEB), name="static")


@app.get("/")
def index():
    return FileResponse(WEB / "index.html")
