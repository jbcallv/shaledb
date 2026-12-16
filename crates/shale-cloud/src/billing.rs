use crate::config::CloudConfig;
use crate::crypto::verify_stripe_signature;
use crate::models::{Billing, BillingCard, BillingInvoice, Me};
use crate::store::CloudStore;
use chrono::{TimeZone, Utc};
use serde_json::Value as JsonVal;
use shale_types::{Result, ShaleError};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const STRIPE_API: &str = "https://api.stripe.com/v1";
const SYNC_TTL: Duration = Duration::from_secs(60);

type CachedStripeEntry = (Instant, Option<BillingCard>, Vec<BillingInvoice>);

#[derive(Default)]
pub struct BillingCache {
    entries: Mutex<HashMap<String, CachedStripeEntry>>,
    sync_checked: Mutex<HashMap<String, Instant>>,
}

impl BillingCache {
    pub fn invalidate(&self, cust_id: &str) {
        self.entries.lock().unwrap().remove(cust_id);
        self.sync_checked.lock().unwrap().remove(cust_id);
    }

    fn recently_synced(&self, cust_id: &str) -> bool {
        let g = self.sync_checked.lock().unwrap();
        g.get(cust_id).is_some_and(|at| at.elapsed() < SYNC_TTL)
    }

    fn mark_synced(&self, cust_id: &str) {
        self.sync_checked.lock().unwrap().insert(cust_id.to_string(), Instant::now());
    }
}

pub fn extract_period_end(sub: &JsonVal) -> Option<String> {
    let ts = sub
        .get("current_period_end")
        .and_then(|v| v.as_i64())
        .or_else(|| {
            sub.get("items")
                .and_then(|i| i.get("data"))
                .and_then(|d| d.as_array())
                .and_then(|a| a.first())
                .and_then(|item| item.get("current_period_end"))
                .and_then(|v| v.as_i64())
        })?;
    Utc.timestamp_opt(ts, 0).single().map(|dt| dt.to_rfc3339())
}

pub async fn sync_plan_from_stripe(cfg: &CloudConfig, store: &CloudStore, cache: &BillingCache, me: &mut Me) {
    if me.workspace.plan != "none" {
        return;
    }
    let (Some(sk), Some(cid)) = (cfg.stripe_secret_key.clone(), me.workspace.stripe_customer_id.clone()) else {
        return;
    };
    if cache.recently_synced(&cid) {
        return;
    }
    cache.mark_synced(&cid);

    let cid_c = cid.clone();
    let sub = tokio::task::spawn_blocking(move || fetch_active_subscription(&sk, &cid_c))
        .await
        .ok()
        .and_then(|r| r.ok())
        .flatten();
    let Some((sub_id, period_end, cancel)) = sub else {
        return;
    };
    if store
        .update_workspace_billing(&me.workspace.id, "cloud", Some(&sub_id), period_end.as_deref(), cancel)
        .await
        .is_ok()
    {
        me.workspace.plan = "cloud".into();
        me.workspace.stripe_subscription_id = Some(sub_id);
        me.workspace.current_period_end = period_end;
        me.workspace.cancel_at_period_end = cancel;
        cache.invalidate(&cid);
    }
}

fn fetch_active_subscription(sk: &str, cust_id: &str) -> Result<Option<(String, Option<String>, bool)>> {
    let subs = stripe_get(sk, &format!("/subscriptions?customer={cust_id}&status=all&limit=10"))?;
    let arr = subs.get("data").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    for s in arr {
        let status = s.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if matches!(status, "active" | "trialing" | "past_due") {
            let id = s.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let cancel = s.get("cancel_at_period_end").and_then(|v| v.as_bool()).unwrap_or(false);
            let period_end = extract_period_end(&s);
            return Ok(Some((id, period_end, cancel)));
        }
    }
    Ok(None)
}

pub async fn get_billing(
    cfg: &CloudConfig,
    store: &CloudStore,
    cache: &BillingCache,
    me: &Me,
) -> Result<Billing> {
    let usage = store.get_billing_usage(&me.workspace.id).await?;
    let price_cents = match me.workspace.plan.as_str() {
        "cloud" => 9900,
        "enterprise" => 49900,
        _ => 9900,
    };
    let (card, invoices) = match (&cfg.stripe_secret_key, &me.workspace.stripe_customer_id) {
        (Some(sk), Some(cid)) => fetch_cached_stripe(cache, sk, cid).await,
        _ => (None, Vec::new()),
    };
    Ok(Billing {
        plan: me.workspace.plan.clone(),
        price_cents,
        interval: "month".into(),
        renews_at: me.workspace.current_period_end.clone(),
        cancel_at_period_end: me.workspace.cancel_at_period_end,
        card,
        usage,
        invoices,
    })
}

async fn fetch_cached_stripe(
    cache: &BillingCache,
    sk: &str,
    cust_id: &str,
) -> (Option<BillingCard>, Vec<BillingInvoice>) {
    {
        let g = cache.entries.lock().unwrap();
        if let Some((at, card, inv)) = g.get(cust_id)
            && at.elapsed() < Duration::from_secs(60)
        {
            return (card.clone(), inv.clone());
        }
    }
    let sk_s = sk.to_string();
    let cid = cust_id.to_string();
    let fetched = tokio::task::spawn_blocking(move || fetch_customer_billing(&sk_s, &cid))
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or((None, Vec::new()));
    cache
        .entries
        .lock()
        .unwrap()
        .insert(cust_id.into(), (Instant::now(), fetched.0.clone(), fetched.1.clone()));
    fetched
}

fn fetch_customer_billing(sk: &str, cust_id: &str) -> Result<(Option<BillingCard>, Vec<BillingInvoice>)> {
    let pm = stripe_get(sk, &format!("/customers/{cust_id}/payment_methods?type=card&limit=1"))?;
    let card = pm
        .get("data")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|m| m.get("card"))
        .and_then(|c| {
            Some(BillingCard {
                brand: c.get("brand")?.as_str()?.to_string(),
                last4: c.get("last4")?.as_str()?.to_string(),
            })
        });
    let inv_json = stripe_get(sk, &format!("/invoices?customer={cust_id}&limit=12"))?;
    let invoices = inv_json
        .get("data")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|inv| {
            let id = inv.get("id")?.as_str()?.to_string();
            let ts = inv.get("created")?.as_i64()?;
            let date = Utc.timestamp_opt(ts, 0).single()?.to_rfc3339();
            let amount_cents = inv.get("amount_paid").or_else(|| inv.get("amount_due"))?.as_i64()?;
            let status = inv.get("status")?.as_str()?.to_string();
            let pdf_url = inv
                .get("invoice_pdf")
                .or_else(|| inv.get("hosted_invoice_url"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            Some(BillingInvoice { id, date, amount_cents, status, pdf_url })
        })
        .collect();
    Ok((card, invoices))
}

pub async fn create_checkout_session(
    cfg: &CloudConfig,
    store: &CloudStore,
    cache: &BillingCache,
    me: &Me,
) -> Result<String> {
    if me.workspace.plan != "none" {
        return Err(ShaleError::Engine("Workspace already has an active plan".into()));
    }
    let sk = cfg.stripe_secret_key.clone().ok_or_else(|| not_configured("Stripe"))?;
    let price = cfg.stripe_cloud_price_id.clone().ok_or_else(|| not_configured("Stripe price ID"))?;
    let cust_id = ensure_stripe_customer(&sk, store, me).await?;

    let sk_chk = sk.clone();
    let cid_chk = cust_id.clone();
    if let Ok(Some((sub_id, period_end, cancel))) =
        tokio::task::spawn_blocking(move || fetch_active_subscription(&sk_chk, &cid_chk))
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))?
    {
        let _ = store
            .update_workspace_billing(&me.workspace.id, "cloud", Some(&sub_id), period_end.as_deref(), cancel)
            .await;
        cache.invalidate(&cust_id);
        return Err(ShaleError::Engine("Workspace already has an active subscription — refresh to continue".into()));
    }

    cache.invalidate(&cust_id);
    let dash = cfg.public_dashboard_url.trim_end_matches('/');
    let success = format!("{dash}/");
    let cancel = format!("{dash}/billing");
    let ws_id = me.workspace.id.clone();

    let url = tokio::task::spawn_blocking(move || {
        let sess = stripe_post(
            &sk,
            "/checkout/sessions",
            &[
                ("mode", "subscription"),
                ("customer", &cust_id),
                ("line_items[0][price]", &price),
                ("line_items[0][quantity]", "1"),
                ("success_url", &success),
                ("cancel_url", &cancel),
                ("client_reference_id", &ws_id),
                ("metadata[workspace_id]", &ws_id),
                ("subscription_data[metadata][workspace_id]", &ws_id),
            ],
        )?;
        sess.get("url")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| ShaleError::Engine("Stripe checkout missing URL".into()))
    })
    .await
    .map_err(|e| ShaleError::Engine(e.to_string()))??;
    Ok(url)
}

pub async fn create_portal_session(cfg: &CloudConfig, store: &CloudStore, me: &Me) -> Result<String> {
    let sk = cfg.stripe_secret_key.clone().ok_or_else(|| not_configured("Stripe"))?;
    let cust_id = ensure_stripe_customer(&sk, store, me).await?;
    let ret = format!("{}/billing", cfg.public_dashboard_url.trim_end_matches('/'));
    tokio::task::spawn_blocking(move || {
        let sess = stripe_post(&sk, "/billing_portal/sessions", &[("customer", &cust_id), ("return_url", &ret)])?;
        sess.get("url")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| ShaleError::Engine("Stripe portal missing URL".into()))
    })
    .await
    .map_err(|e| ShaleError::Engine(e.to_string()))?
}

async fn ensure_stripe_customer(sk: &str, store: &CloudStore, me: &Me) -> Result<String> {
    if let Some(cid) = &me.workspace.stripe_customer_id {
        return Ok(cid.clone());
    }
    let sk_s = sk.to_string();
    let email = me.user.email.clone();
    let ws_name = me.workspace.name.clone();
    let ws_id = me.workspace.id.clone();
    let cid = tokio::task::spawn_blocking(move || {
        let cust = stripe_post(
            &sk_s,
            "/customers",
            &[("email", &email), ("name", &ws_name), ("metadata[workspace_id]", &ws_id)],
        )?;
        cust.get("id")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| ShaleError::Engine("Stripe customer missing id".into()))
    })
    .await
    .map_err(|e| ShaleError::Engine(e.to_string()))??;
    store.set_workspace_stripe_customer(&me.workspace.id, &cid).await?;
    Ok(cid)
}

pub async fn handle_stripe_webhook(
    cfg: &CloudConfig,
    store: &CloudStore,
    cache: &BillingCache,
    sig_header: &str,
    body: &[u8],
) -> Result<()> {
    let secret = cfg.stripe_webhook_secret.as_deref().ok_or_else(|| not_configured("Stripe webhook"))?;
    if !verify_stripe_signature(secret, sig_header, body, 300) {
        return Err(ShaleError::Engine("Invalid Stripe signature".into()));
    }
    let ev: JsonVal = serde_json::from_slice(body).map_err(|e| ShaleError::Engine(e.to_string()))?;
    let kind = ev.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let obj = ev.get("data").and_then(|d| d.get("object")).cloned().unwrap_or(JsonVal::Null);
    let cust_id = obj.get("customer").and_then(|v| v.as_str());
    if let Some(cid) = cust_id {
        cache.invalidate(cid);
    }

    match kind {
        "checkout.session.completed" => {
            if let Some(wid) = resolve_ws_id(store, &obj).await? {
                if let (Some(sk), Some(cid)) = (cfg.stripe_secret_key.clone(), cust_id.map(str::to_string)) {
                    let sub = tokio::task::spawn_blocking(move || fetch_active_subscription(&sk, &cid))
                        .await
                        .ok()
                        .and_then(|r| r.ok())
                        .flatten();
                    if let Some((sub_id, period_end, cancel)) = sub {
                        store
                            .update_workspace_billing(&wid, "cloud", Some(&sub_id), period_end.as_deref(), cancel)
                            .await?;
                        return Ok(());
                    }
                }
                let sub_id = obj.get("subscription").and_then(|v| v.as_str());
                store.update_workspace_billing(&wid, "cloud", sub_id, None, false).await?;
            }
        }
        "customer.subscription.created" | "customer.subscription.updated" | "customer.subscription.deleted" => {
            let Some(wid) = resolve_ws_id(store, &obj).await? else { return Ok(()) };
            if let (Some(sk), Some(cid)) = (cfg.stripe_secret_key.clone(), cust_id.map(str::to_string)) {
                let sub = tokio::task::spawn_blocking(move || fetch_active_subscription(&sk, &cid))
                    .await
                    .ok()
                    .and_then(|r| r.ok());
                if let Some(active) = sub {
                    match active {
                        Some((sub_id, period_end, cancel)) => {
                            store
                                .update_workspace_billing(&wid, "cloud", Some(&sub_id), period_end.as_deref(), cancel)
                                .await?;
                        }
                        None => {
                            store.update_workspace_billing(&wid, "none", None, None, false).await?;
                        }
                    }
                    return Ok(());
                }
            }
            // Fallback when Stripe API lookup isn't available: guard against stale subscription IDs.
            let ev_sub = obj.get("id").and_then(|v| v.as_str());
            if kind == "customer.subscription.deleted" {
                let stored_sub = store.get_workspace_subscription_id(&wid).await?;
                if stored_sub.as_deref().is_some_and(|s| Some(s) != ev_sub) {
                    return Ok(());
                }
                store.update_workspace_billing(&wid, "none", ev_sub, None, false).await?;
            } else {
                let status = obj.get("status").and_then(|v| v.as_str()).unwrap_or("");
                let plan = if matches!(status, "active" | "trialing" | "past_due") { "cloud" } else { "none" };
                let cancel = obj.get("cancel_at_period_end").and_then(|v| v.as_bool()).unwrap_or(false);
                let period_end = extract_period_end(&obj);
                if plan == "none" {
                    let stored_sub = store.get_workspace_subscription_id(&wid).await?;
                    if stored_sub.as_deref().is_some_and(|s| Some(s) != ev_sub) {
                        return Ok(());
                    }
                }
                store
                    .update_workspace_billing(&wid, plan, ev_sub, period_end.as_deref(), cancel)
                    .await?;
            }
        }
        _ => {}
    }
    Ok(())
}

async fn resolve_ws_id(store: &CloudStore, obj: &JsonVal) -> Result<Option<String>> {
    if let Some(w) = obj
        .get("metadata")
        .and_then(|m| m.get("workspace_id"))
        .and_then(|v| v.as_str())
        .or_else(|| obj.get("client_reference_id").and_then(|v| v.as_str()))
    {
        return Ok(Some(w.into()));
    }
    if let Some(cid) = obj.get("customer").and_then(|v| v.as_str()) {
        return store.find_workspace_id_by_customer(cid).await;
    }
    Ok(None)
}

fn stripe_get(sk: &str, path: &str) -> Result<JsonVal> {
    let mut resp = ureq::get(&format!("{STRIPE_API}{path}"))
        .header("Authorization", &format!("Bearer {sk}"))
        .call()
        .map_err(|e| ShaleError::Engine(format!("Stripe API error: {e}")))?;
    resp.body_mut().read_json().map_err(|e| ShaleError::Engine(e.to_string()))
}

fn stripe_post(sk: &str, path: &str, form: &[(&str, &str)]) -> Result<JsonVal> {
    let mut resp = ureq::post(&format!("{STRIPE_API}{path}"))
        .header("Authorization", &format!("Bearer {sk}"))
        .send_form(form.iter().copied())
        .map_err(|e| ShaleError::Engine(format!("Stripe API error: {e}")))?;
    resp.body_mut().read_json().map_err(|e| ShaleError::Engine(e.to_string()))
}

fn not_configured(what: &str) -> ShaleError {
    ShaleError::Engine(format!("{what} is not configured on this server"))
}
