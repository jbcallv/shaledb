# Customer Case Study Template (Fill Immediately After POC #1 Succeeds)

> Target timing: Write the same week the first paid proof of concept finishes all 10 buyer questions.

---

## Header
- **Headline:** How [Company / Anonymous Industry Descriptor] Eliminated [N] Custom Ingestion Parsers and Cut [Workflow] Close from [X Days] to Milliseconds
- **Industry:** [Insurance / CRE / Private Equity / 3PL / Gov-Defense]
- **Buyer Role:** [CFO / COO / CTO]
- **Environment:** Self-hosted ShaleDB inside [AWS VPC / Azure / On-Prem Linux], pointed read-only at [S3 / SharePoint / Network Share]

---

## 1. The Mess Before ShaleDB
- **File volume & sources:** `[X]` files/month across `[Y]` external partners (`[loss runs / portco packs / carrier invoices]`), each arriving in a different layout.
- **Prior bottleneck:** Analysts spent `[H]` hours per cycle consolidating by hand, while engineering carried a `[M]`-month backlog of vendor-specific ETL scripts.

## 2. The 2–3 Week Proof of Concept
- **10 target questions answered:**
  1. `[Question 1]`
  2. `[Question 2]`
  ...
- **Deployment footprint:** Deployed read-only inside customer perimeter (`0` bytes uploaded externally; `$0` external LLM calls).

## 3. Verified Impact
| Metric | Before ShaleDB | After ShaleDB |
| :--- | :--- | :--- |
| Time to consolidated answer | `[e.g. 9 business days]` | `[e.g. < 150 ms warm]` |
| Bad/out-of-balance partner uploads caught | `[discovered post-close]` | `[100% quarantined at ingest with cell coordinates]` |
| New partner onboarding engineering time | `[e.g. 2–3 engineer weeks]` | `[0 custom parsers]` |

## 4. Customer Quote (Request Approval)
> *“[Quote from CFO / COO / CTO on eliminating parser backlog and proving numbers to auditors.]”* — **[Name, Title, Company]**
