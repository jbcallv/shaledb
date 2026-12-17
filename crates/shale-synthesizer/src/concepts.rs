use std::collections::HashSet;

const AXES: usize = 12;

pub fn semantic_header_score(raw_header: &str, target: &str) -> i32 {
    let h_tokens = tokenize_stemmed(raw_header);
    let t_tokens = tokenize_stemmed(target);
    if h_tokens.is_empty() || t_tokens.is_empty() {
        return 0;
    }

    let h_vec = embed_tokens(&h_tokens);
    let t_vec = embed_tokens(&t_tokens);
    let concept_sim = cosine(&h_vec, &t_vec);
    let char_sim = trigram_sim(&h_tokens.join("_"), &t_tokens.join("_"));

    let blended = if concept_sim > 0.0 {
        concept_sim * 0.8 + char_sim * 0.2
    } else {
        char_sim * 0.55
    };

    if blended >= 0.35 {
        (30.0 + blended * 45.0).round() as i32
    } else {
        0
    }
}

pub fn is_monetary_field(name: &str) -> bool {
    let toks = tokenize_stemmed(name);
    toks.iter().any(|t| {
        matches!(
            t.as_str(),
            "amount" | "amt" | "total" | "sum" | "revenue" | "spend" | "balance" | "price" | "fee" | "cost" | "pay" | "bill" | "val" | "value"
        )
    })
}

fn tokenize_stemmed(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| stem_word(&w.to_ascii_lowercase()))
        .collect()
}

fn stem_word(w: &str) -> String {
    for suffix in ["ing", "tion", "ment", "ed", "es", "s"] {
        if w.len() > suffix.len() + 2 && w.ends_with(suffix) {
            return w[..w.len() - suffix.len()].to_string();
        }
    }
    w.to_string()
}

fn embed_tokens(tokens: &[String]) -> [f32; AXES] {
    let mut vec = [0.0f32; AXES];
    for tok in tokens {
        for &(axis, weight) in token_axes(tok) {
            vec[axis] += weight;
        }
    }
    vec
}

fn token_axes(tok: &str) -> &'static [(usize, f32)] {
    match tok {
        "party" | "entity" | "compan" | "company" | "org" | "firm" | "corp" | "busi" | "business" | "account" => {
            &[(0, 1.0)]
        }
        "vendor" | "supplier" | "merchant" | "seller" | "payee" | "provider" | "carrier" => &[(1, 1.0), (0, 0.6)],
        "client" | "customer" | "buyer" | "subscriber" | "recipient" | "payer" | "bill" => &[(2, 1.0), (0, 0.6)],
        "to" => &[(2, 0.35)],
        "consult" | "consultant" | "employ" | "employe" | "employee" | "worker" | "engine" | "engineer" | "staff" | "person" | "manag" | "manager" | "contractor" => {
            &[(3, 1.0)]
        }
        "name" => &[(0, 0.45), (1, 0.4), (2, 0.4), (3, 0.45)],
        "amount" | "amt" | "total" | "sum" | "grand" | "balanc" | "revenu" | "sale" | "spend" | "gross" | "net" | "payment" | "pay" | "valu" | "value" => {
            &[(4, 1.0)]
        }
        "rate" | "pric" | "price" | "fee" | "cost" | "charg" | "charge" | "hourli" | "hourly" | "salari" | "salary" => {
            &[(5, 1.0), (4, 0.5)]
        }
        "qty" | "quantit" | "quantity" | "count" | "unit" | "hour" | "hr" | "durat" | "day" | "week" => {
            &[(6, 1.0)]
        }
        "date" | "dt" | "month" | "year" | "period" | "issu" | "creat" | "post" | "due" | "timestamp" => {
            &[(7, 1.0)]
        }
        "start" | "begin" | "from" | "open" | "effect" => &[(8, 1.0), (7, 0.3)],
        "end" | "thru" | "through" | "until" | "expir" | "clos" => &[(9, 1.0), (7, 0.3)],
        "not" | "note" | "detail" | "desc" | "descrip" | "descript" | "description" | "memo" | "comment" | "summari" | "summary" | "item" | "servic" | "service" | "work" | "lin" | "line" | "reason" => {
            &[(10, 1.0)]
        }
        "id" | "num" | "number" | "no" | "cod" | "code" | "ref" | "key" | "invoic" | "invoice" | "inv" | "order" | "po" | "sku" => {
            &[(11, 1.0)]
        }
        _ => &[],
    }
}

fn cosine(a: &[f32; AXES], b: &[f32; AXES]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

fn trigram_sim(a: &str, b: &str) -> f32 {
    let ga = trigrams(a);
    let gb = trigrams(b);
    if ga.is_empty() || gb.is_empty() {
        return 0.0;
    }
    let inter = ga.intersection(&gb).count() as f32;
    let union = ga.union(&gb).count() as f32;
    if union == 0.0 { 0.0 } else { inter / union }
}

fn trigrams(s: &str) -> HashSet<[u8; 3]> {
    let padded = format!("_{s}_");
    padded
        .as_bytes()
        .windows(3)
        .map(|w| [w[0], w[1], w[2]])
        .collect()
}
