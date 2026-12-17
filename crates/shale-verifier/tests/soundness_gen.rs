use shale_connectors::{RawCell, RawSheet};
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{ColumnSpec, DataType, ExecutionMode, Schema, Value};
use shale_verifier::verify_and_extract;

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn usize_range(&mut self, lo: usize, hi_excl: usize) -> usize {
        lo + (self.next_u64() as usize % (hi_excl - lo))
    }
}

fn format_cents(cents: i64, style: usize) -> String {
    let abs = cents.abs();
    let sign = if cents < 0 { "-" } else { "" };
    let dollars = abs / 100;
    let rem = abs % 100;
    match style {
        0 => format!("{sign}${dollars}.{rem:02}"),
        1 => format!("{sign}€{dollars},{rem:02}"),
        _ => {
            if dollars >= 1000 {
                format!("{sign}${},{:03}.{rem:02}", dollars / 1000, dollars % 1000)
            } else {
                format!("{sign}${dollars}.{rem:02}")
            }
        }
    }
}

fn gen_invoice(seed: u64) -> (RawSheet, i128, bool) {
    let mut rng = Rng(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let top_pad = rng.usize_range(0, 4);
    let left_pad = rng.usize_range(0, 3);
    let n_items = rng.usize_range(2, 10);
    let style = rng.usize_range(0, 3);
    let swap_cols = rng.usize_range(0, 2) == 1;
    let add_interleaved_sub = rng.usize_range(0, 3) == 0;
    let footer_kind = rng.usize_range(0, 10); // 0..=4: Total, 5..=8: Subtotal+Tax+Total, 9: None
    let bad_total_mode = rng.usize_range(0, 10); // 0: +1c, 1: -1c, 2: +$50, 3..=9: accurate
    let bad_total = footer_kind != 9 && bad_total_mode <= 2;

    let mut rows: Vec<Vec<RawCell>> = Vec::new();
    for r in 0..top_pad {
        let mut pad_row = vec![RawCell::Empty; left_pad];
        if r == 0 {
            pad_row.push(RawCell::Str("Period: Jan - Mar".into()));
        }
        rows.push(pad_row);
    }

    let desc_headers = ["Description", "Item", "Line Details"];
    let amt_headers = ["Amount", "Line Amount ($)", "Total Charge"];
    let h_desc = desc_headers[rng.usize_range(0, desc_headers.len())];
    let h_amt = amt_headers[rng.usize_range(0, amt_headers.len())];

    let mut hdr = vec![RawCell::Empty; left_pad];
    if swap_cols {
        hdr.push(RawCell::Str(h_amt.into()));
        hdr.push(RawCell::Str("Line #".into()));
        hdr.push(RawCell::Str(h_desc.into()));
    } else {
        hdr.push(RawCell::Str(h_desc.into()));
        hdr.push(RawCell::Str("Qty".into()));
        hdr.push(RawCell::Str(h_amt.into()));
    }
    rows.push(hdr);

    let amt_col = left_pad + if swap_cols { 0 } else { 2 };
    let desc_col = left_pad + if swap_cols { 2 } else { 0 };
    let mid_col = left_pad + 1;

    let mut truth_cents: i64 = 0;
    for i in 0..n_items {
        let cents = rng.usize_range(1, 50_000) as i64;
        truth_cents += cents;
        let mut row = vec![RawCell::Empty; left_pad + 3];
        row[desc_col] = RawCell::Str(format!("Service #{i}"));
        row[mid_col] = RawCell::Int((i + 1) as i64);
        row[amt_col] = if rng.usize_range(0, 4) == 0 && style != 1 {
            RawCell::Float(cents as f64 / 100.0)
        } else {
            RawCell::Str(format_cents(cents, style))
        };
        rows.push(row);

        if add_interleaved_sub && i + 1 == n_items / 2 {
            let mut sub = vec![RawCell::Empty; left_pad + 3];
            sub[desc_col] = RawCell::Str(if style == 1 { "Zwischensumme" } else { "Sub-total" }.into());
            sub[amt_col] = RawCell::Str(format_cents(truth_cents, style));
            rows.push(sub);
        }
    }

    let delta_cents: i64 = match bad_total_mode {
        0 => 1,
        1 => -1,
        2 => 5_000,
        _ => 0,
    };

    if footer_kind <= 4 {
        let label = match rng.usize_range(0, 3) {
            0 => "Grand Total",
            1 => "Summe",
            _ => "TOTAL",
        };
        let mut tot = vec![RawCell::Empty; left_pad + 3];
        tot[desc_col] = RawCell::Str(label.into());
        tot[amt_col] = RawCell::Str(format_cents(truth_cents + delta_cents, style));
        rows.push(tot);
    } else if footer_kind <= 8 {
        let tax_cents = rng.usize_range(50, 5_000) as i64;
        let perturb_sub = rng.usize_range(0, 2) == 0;
        let sub_val = if bad_total && perturb_sub {
            truth_cents + delta_cents
        } else {
            truth_cents
        };
        let tot_val = if bad_total && !perturb_sub {
            truth_cents + tax_cents + delta_cents
        } else {
            sub_val + tax_cents
        };

        let mut sub_row = vec![RawCell::Empty; left_pad + 3];
        sub_row[desc_col] = RawCell::Str("Subtotal".into());
        sub_row[amt_col] = RawCell::Str(format_cents(sub_val, style));
        rows.push(sub_row);

        let mut tax_row = vec![RawCell::Empty; left_pad + 3];
        tax_row[desc_col] = RawCell::Str("Sales Tax".into());
        tax_row[amt_col] = RawCell::Str(format_cents(tax_cents, style));
        rows.push(tax_row);

        let mut grand_row = vec![RawCell::Empty; left_pad + 3];
        grand_row[desc_col] = RawCell::Str("Grand Total".into());
        grand_row[amt_col] = RawCell::Str(format_cents(tot_val, style));
        rows.push(grand_row);
    }

    // Add occasional trailing note row after GrandTotal to confirm notes never break totals or leak into rows.
    if footer_kind != 9 && rng.usize_range(0, 3) == 0 {
        let mut note = vec![RawCell::Empty; left_pad + 1];
        note[left_pad] = RawCell::Str("Thank you for your business".into());
        rows.push(note);
    }

    let sheet = RawSheet {
        source_uri: format!("gen_{seed}.xlsx"),
        content_hash: format!("h{seed}"),
        sheet_name: "Invoice".into(),
        rows,
    };
    (sheet, i128::from(truth_cents) * 100, bad_total)
}

#[test]
fn strict_never_silently_wrong_across_5000_generated_invoices() {
    let schema = Schema::new(vec![
        ColumnSpec::required("description", DataType::String),
        ColumnSpec::required("amount", DataType::Currency),
    ]);
    let mut silent = Vec::new();
    let mut verified_ok = 0usize;
    let mut rejected_bad = 0usize;

    for seed in 0..5_000u64 {
        let (sheet, truth_scaled, bad_total) = gen_invoice(seed);
        let plan = match StructuralSynthesizer.synthesize(&sheet, &schema) {
            Ok(p) => p,
            Err(e) => panic!("seed {seed} unexpectedly failed synthesis: {e} (rows={:?})", &sheet.rows[..sheet.rows.len().min(6)]),
        };
        match verify_and_extract(&sheet, &plan, ExecutionMode::Strict) {
            Ok(out) => {
                if bad_total {
                    silent.push((seed, "accepted_bad_total".to_string()));
                    continue;
                }
                let got_scaled: i128 = out
                    .rows
                    .iter()
                    .filter_map(|r| r.get(1).and_then(Value::as_money_scaled))
                    .sum();
                if got_scaled != truth_scaled {
                    silent.push((seed, format!("sum_mismatch got={got_scaled} want={truth_scaled}")));
                } else {
                    verified_ok += 1;
                }
            }
            Err(_) if bad_total => {
                rejected_bad += 1;
            }
            Err(e) => {
                panic!("good seed {seed} falsely failed strict check: {e} rows={:?}", sheet.rows);
            }
        }
    }

    assert!(silent.is_empty(), "{} silent-wrong seeds: {:?}", silent.len(), &silent[..silent.len().min(10)]);
    assert!(verified_ok > 3000 && rejected_bad > 1000, "unexpected distribution ok={verified_ok} bad={rejected_bad}");
}
