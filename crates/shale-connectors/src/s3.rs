use chrono::Utc;
use quick_xml::events::Event;
use quick_xml::Reader;
use ring::digest::{digest, SHA256};
use ring::hmac;
use serde::{Deserialize, Serialize};
use shale_types::{Result, ShaleError};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

fn s3_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .into()
    })
}

fn validate_s3_label(val: &str, kind: &str, max_len: usize) -> Result<()> {
    let ok = !val.is_empty()
        && val.len() <= max_len
        && val.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || (kind == "bucket" && b == b'.'))
        && !val.contains("..");
    if !ok {
        return Err(ShaleError::Connector(format!("invalid S3 {kind}: '{val}'")));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3Auth {
    pub access_key: String,
    pub secret_key: String,
    pub session_token: Option<String>,
    pub region: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3Object {
    pub key: String,
    pub etag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3BrowseEntry {
    pub id: String,
    pub name: String,
    pub uri: String,
    pub has_children: bool,
}

pub fn sts_assume_role(
    access_key: &str,
    secret_key: &str,
    region: &str,
    role_arn: &str,
    external_id: &str,
) -> Result<S3Auth> {
    if !region.is_empty() {
        validate_s3_label(region, "region", 32)?;
    }
    let host = if region.is_empty() {
        "sts.amazonaws.com".to_string()
    } else {
        format!("sts.{region}.amazonaws.com")
    };
    let query = format!(
        "Action=AssumeRole&DurationSeconds=3600&ExternalId={}&RoleArn={}&RoleSessionName=shaledb&Version=2011-06-15",
        pct_encode(external_id),
        pct_encode(role_arn)
    );
    let url = format!("https://{host}/?{query}");
    let auth_stub = S3Auth {
        access_key: access_key.into(),
        secret_key: secret_key.into(),
        session_token: None,
        region: if region.is_empty() { "us-east-1".into() } else { region.into() },
    };
    let headers = sign_aws_request(&auth_stub, "sts", "GET", &host, "/", &query);
    let mut req = s3_agent().get(&url);
    for (k, v) in &headers {
        req = req.header(k, v);
    }
    let body = req
        .call()
        .map_err(|e| ShaleError::Connector(format!("AWS STS AssumeRole failed: {e}")))?
        .body_mut()
        .read_to_string()
        .map_err(|e| ShaleError::Connector(e.to_string()))?;

    parse_sts_xml(&body, &auth_stub.region)
}

pub fn parse_sts_xml(xml: &str, region: &str) -> Result<S3Auth> {
    let mut reader = Reader::from_str(xml);
    let mut cur = String::new();
    let (mut ak, mut sk, mut tok) = (None, None, None);

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                cur = e.name().as_ref().to_string();
            }
            Ok(Event::Text(t)) => {
                let txt = t.as_ref().trim().to_string();
                match cur.as_str() {
                    "AccessKeyId" if !txt.is_empty() => ak = Some(txt),
                    "SecretAccessKey" if !txt.is_empty() => sk = Some(txt),
                    "SessionToken" if !txt.is_empty() => tok = Some(txt),
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ShaleError::Connector(format!("STS XML error: {e}"))),
            _ => {}
        }
    }

    Ok(S3Auth {
        access_key: ak.ok_or_else(|| ShaleError::Connector("missing AccessKeyId in STS response".into()))?,
        secret_key: sk.ok_or_else(|| ShaleError::Connector("missing SecretAccessKey in STS response".into()))?,
        session_token: tok,
        region: region.into(),
    })
}

pub fn list_s3_objects(s3: &S3Auth, bucket: &str, prefix: &str) -> Result<Vec<S3Object>> {
    validate_s3_label(bucket, "bucket", 63)?;
    validate_s3_label(&s3.region, "region", 32)?;
    let host = format!("{bucket}.s3.{}.amazonaws.com", s3.region);
    let mut out = Vec::new();
    let mut token: Option<String> = None;

    loop {
        let mut params = vec![
            ("list-type", "2".to_string()),
            ("max-keys", "1000".to_string()),
        ];
        if !prefix.is_empty() {
            params.push(("prefix", pct_encode(prefix)));
        }
        if let Some(t) = &token {
            params.push(("continuation-token", pct_encode(t)));
        }
        params.sort_by(|a, b| a.0.cmp(b.0));
        let query = params.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&");
        let xml = s3_get_string(s3, &host, "/", &query)?;
        let (objs, next) = parse_list_objects_xml(&xml)?;
        out.extend(objs);
        token = next;
        if token.is_none() {
            break;
        }
    }
    Ok(out)
}

pub fn browse_s3(s3: &S3Auth, parent: Option<&str>) -> Result<Vec<S3BrowseEntry>> {
    validate_s3_label(&s3.region, "region", 32)?;
    let Some(p) = parent.filter(|s| !s.is_empty()) else {
        let host = format!("s3.{}.amazonaws.com", s3.region);
        let xml = s3_get_string(s3, &host, "/", "")?;
        return parse_list_buckets_xml(&xml);
    };

    let (bucket, prefix) = match p.split_once('/') {
        Some((b, pre)) => (b, pre),
        None => (p, ""),
    };
    validate_s3_label(bucket, "bucket", 63)?;
    let host = format!("{bucket}.s3.{}.amazonaws.com", s3.region);
    let mut params = vec![
        ("delimiter", pct_encode("/")),
        ("list-type", "2".into()),
        ("max-keys", "200".into()),
    ];
    if !prefix.is_empty() {
        params.push(("prefix", pct_encode(prefix)));
    }
    params.sort_by(|a, b| a.0.cmp(b.0));
    let query = params.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&");
    let xml = s3_get_string(s3, &host, "/", &query)?;
    parse_common_prefixes_xml(bucket, &xml)
}

pub fn download_s3_object(s3: &S3Auth, bucket: &str, key: &str, etag: &str, out_dir: &Path) -> Result<PathBuf> {
    validate_s3_label(bucket, "bucket", 63)?;
    validate_s3_label(&s3.region, "region", 32)?;
    let rel = sanitize_rel_path(key);
    let dest = out_dir.join(rel);
    if dest.exists() && is_etag_fresh(&dest, Some(etag)) {
        return Ok(dest);
    }
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p)?;
    }
    let host = format!("{bucket}.s3.{}.amazonaws.com", s3.region);
    let path = encode_uri_path(key);
    let headers = sign_aws_request(s3, "s3", "GET", &host, &path, "");
    let url = format!("https://{host}{path}");
    let mut req = s3_agent().get(&url);
    for (k, v) in &headers {
        req = req.header(k, v);
    }
    let mut resp = req
        .call()
        .map_err(|e| ShaleError::Connector(format!("s3 get '{key}': {e}")))?;

    let tmp = PathBuf::from(format!("{}.tmp", dest.display()));
    {
        let mut f = File::create(&tmp)?;
        io::copy(&mut resp.body_mut().as_reader(), &mut f)?;
    }
    fs::rename(tmp, &dest)?;
    if !etag.is_empty() {
        let _ = fs::write(etag_path(&dest), etag);
    }
    Ok(dest)
}

fn s3_get_string(s3: &S3Auth, host: &str, path: &str, query: &str) -> Result<String> {
    let headers = sign_aws_request(s3, "s3", "GET", host, path, query);
    let url = if query.is_empty() {
        format!("https://{host}{path}")
    } else {
        format!("https://{host}{path}?{query}")
    };
    let mut req = s3_agent().get(&url);
    for (k, v) in &headers {
        req = req.header(k, v);
    }
    req.call()
        .map_err(|e| ShaleError::Connector(format!("s3 request: {e}")))?
        .body_mut()
        .read_to_string()
        .map_err(|e| ShaleError::Connector(e.to_string()))
}

pub fn sign_aws_request(
    s3: &S3Auth,
    service: &str,
    method: &str,
    host: &str,
    canonical_uri: &str,
    canonical_query: &str,
) -> Vec<(String, String)> {
    let now = Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let payload_hash = hex_bytes(digest(&SHA256, b"").as_ref());

    let mut hdrs = vec![
        ("host", host.to_string()),
        ("x-amz-content-sha256", payload_hash.clone()),
        ("x-amz-date", amz_date.clone()),
    ];
    if let Some(tok) = &s3.session_token {
        hdrs.push(("x-amz-security-token", tok.clone()));
    }
    hdrs.sort_by(|a, b| a.0.cmp(b.0));

    let canonical_headers: String = hdrs.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    let signed_headers: String = hdrs.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(";");
    let canonical_req =
        format!("{method}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}");

    let req_hash = hex_bytes(digest(&SHA256, canonical_req.as_bytes()).as_ref());
    let scope = format!("{date_stamp}/{}/{service}/aws4_request", s3.region);
    let string_to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{req_hash}");

    let k_date = hmac_sha256(format!("AWS4{}", s3.secret_key).as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, s3.region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let sig = hex_bytes(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let auth = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={sig}",
        s3.access_key
    );

    let mut out = vec![
        ("Authorization".into(), auth),
        ("x-amz-date".into(), amz_date),
        ("x-amz-content-sha256".into(), payload_hash),
    ];
    if let Some(tok) = &s3.session_token {
        out.push(("x-amz-security-token".into(), tok.clone()));
    }
    out
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let k = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&k, data).as_ref().to_vec()
}

pub fn parse_list_objects_xml(xml: &str) -> Result<(Vec<S3Object>, Option<String>)> {
    let mut reader = Reader::from_str(xml);
    let mut objs = Vec::new();
    let mut cur_tag = String::new();
    let mut in_contents = false;
    let mut cur_key = String::new();
    let mut cur_etag = String::new();
    let mut next_token = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                cur_tag = e.name().as_ref().to_string();
                if cur_tag == "Contents" {
                    in_contents = true;
                    cur_key.clear();
                    cur_etag.clear();
                }
            }
            Ok(Event::End(e)) => {
                if e.name().as_ref() == "Contents" {
                    in_contents = false;
                    if !cur_key.is_empty() && !cur_key.ends_with('/') {
                        objs.push(S3Object { key: cur_key.clone(), etag: cur_etag.clone() });
                    }
                }
            }
            Ok(Event::Text(t)) => {
                let txt = t.as_ref().trim().to_string();
                if in_contents {
                    match cur_tag.as_str() {
                        "Key" => cur_key.push_str(&txt),
                        "ETag" => cur_etag.push_str(txt.trim_matches('"')),
                        _ => {}
                    }
                } else if cur_tag == "NextContinuationToken" && !txt.is_empty() {
                    next_token = Some(txt);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ShaleError::Connector(format!("S3 XML error: {e}"))),
            _ => {}
        }
    }
    Ok((objs, next_token))
}

fn parse_list_buckets_xml(xml: &str) -> Result<Vec<S3BrowseEntry>> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_bucket = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                cur = e.name().as_ref().to_string();
                if cur == "Bucket" {
                    in_bucket = true;
                }
            }
            Ok(Event::End(e)) if e.name().as_ref() == "Bucket" => in_bucket = false,
            Ok(Event::Text(t)) if in_bucket && cur == "Name" => {
                let name = t.as_ref().trim().to_string();
                if !name.is_empty() {
                    out.push(S3BrowseEntry {
                        id: name.clone(),
                        uri: format!("s3://{name}/"),
                        name,
                        has_children: true,
                    });
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ShaleError::Connector(format!("S3 bucket XML: {e}"))),
            _ => {}
        }
    }
    Ok(out)
}

fn parse_common_prefixes_xml(bucket: &str, xml: &str) -> Result<Vec<S3BrowseEntry>> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_prefix = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                cur = e.name().as_ref().to_string();
                if cur == "CommonPrefixes" {
                    in_prefix = true;
                }
            }
            Ok(Event::End(e)) if e.name().as_ref() == "CommonPrefixes" => in_prefix = false,
            Ok(Event::Text(t)) if in_prefix && cur == "Prefix" => {
                let full = t.as_ref().trim().to_string();
                if !full.is_empty() {
                    let label = full.trim_end_matches('/').rsplit('/').next().unwrap_or(&full).to_string();
                    out.push(S3BrowseEntry {
                        id: format!("{bucket}/{full}"),
                        name: label,
                        uri: format!("s3://{bucket}/{full}"),
                        has_children: true,
                    });
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ShaleError::Connector(format!("S3 prefix XML: {e}"))),
            _ => {}
        }
    }
    Ok(out)
}

fn sanitize_rel_path(key: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for seg in key.split('/').filter(|s| !s.is_empty() && *s != "." && *s != "..") {
        let clean: String = seg
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
            .collect();
        out.push(clean);
    }
    out
}

fn encode_uri_path(key: &str) -> String {
    let mut out = String::from("/");
    for (i, seg) in key.split('/').enumerate() {
        if i > 0 {
            out.push('/');
        }
        out.push_str(&pct_encode(seg));
    }
    out
}

pub fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn etag_path(dest: &Path) -> PathBuf {
    PathBuf::from(format!("{}.etag", dest.display()))
}

fn is_etag_fresh(dest: &Path, tag: Option<&str>) -> bool {
    let Some(expected) = tag.filter(|t| !t.is_empty()) else { return false };
    fs::read_to_string(etag_path(dest)).is_ok_and(|saved| saved.trim() == expected)
}
