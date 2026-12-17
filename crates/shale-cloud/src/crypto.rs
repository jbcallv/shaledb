use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::digest::{digest, SHA256};
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use shale_types::{Result, ShaleError};
use std::fs;
use std::path::Path;

pub struct Crypto {
    aead_key: LessSafeKey,
    hmac_key: hmac::Key,
    rng: SystemRandom,
}

impl Crypto {
    pub fn from_config(enc_key_raw: &str, session_secret: &str, cache_dir: &Path, local: bool) -> Result<Self> {
        let key_bytes = if !enc_key_raw.is_empty() {
            decode_32(enc_key_raw)?
        } else if local {
            load_or_init_local_key(&cache_dir.join("local.key"))?
        } else {
            return Err(ShaleError::Engine("TOKEN_ENC_KEY (32 bytes hex/base64) is required in hosted mode".into()));
        };

        let sec_bytes = if !session_secret.is_empty() {
            session_secret.as_bytes().to_vec()
        } else if local {
            key_bytes.to_vec()
        } else {
            return Err(ShaleError::Engine("SESSION_SECRET is required in hosted mode".into()));
        };

        let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
            .map_err(|_| ShaleError::Engine("invalid AES-256-GCM key".into()))?;
        Ok(Self {
            aead_key: LessSafeKey::new(unbound),
            hmac_key: hmac::Key::new(hmac::HMAC_SHA256, &sec_bytes),
            rng: SystemRandom::new(),
        })
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<String> {
        let mut nonce_bytes = [0u8; 12];
        self.rng
            .fill(&mut nonce_bytes)
            .map_err(|_| ShaleError::Engine("rng failure".into()))?;
        let mut in_out = plaintext.as_bytes().to_vec();
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        self.aead_key
            .seal_in_place_append_tag(nonce, Aad::empty(), &mut in_out)
            .map_err(|_| ShaleError::Engine("aes-gcm seal failed".into()))?;

        let mut combined = Vec::with_capacity(12 + in_out.len());
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&in_out);
        Ok(URL_SAFE_NO_PAD.encode(combined))
    }

    pub fn decrypt(&self, encoded: &str) -> Result<String> {
        let raw = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| ShaleError::Engine("corrupt encrypted payload".into()))?;
        if raw.len() < 12 + 16 {
            return Err(ShaleError::Engine("truncated encrypted payload".into()));
        }
        let (nonce_bytes, ct) = raw.split_at(12);
        let nonce = Nonce::try_assume_unique_for_key(nonce_bytes)
            .map_err(|_| ShaleError::Engine("invalid nonce".into()))?;
        let mut buf = ct.to_vec();
        let plain = self
            .aead_key
            .open_in_place(nonce, Aad::empty(), &mut buf)
            .map_err(|_| ShaleError::Engine("secret decryption failed".into()))?;
        String::from_utf8(plain.to_vec()).map_err(|_| ShaleError::Engine("invalid utf8 secret".into()))
    }

    pub fn hash_token(&self, token: &str) -> String {
        let tag = hmac::sign(&self.hmac_key, token.as_bytes());
        hex_bytes(tag.as_ref())
    }

    pub fn random_token(&self, num_bytes: usize) -> Result<String> {
        let mut buf = vec![0u8; num_bytes];
        self.rng
            .fill(&mut buf)
            .map_err(|_| ShaleError::Engine("rng failure".into()))?;
        Ok(URL_SAFE_NO_PAD.encode(buf))
    }

    pub fn random_id(&self, prefix: &str) -> Result<String> {
        let mut buf = [0u8; 8];
        self.rng
            .fill(&mut buf)
            .map_err(|_| ShaleError::Engine("rng failure".into()))?;
        Ok(format!("{prefix}_{}", hex_bytes(&buf)))
    }
}

pub fn pkce_s256(verifier: &str) -> String {
    let d = digest(&SHA256, verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(d.as_ref())
}

pub fn verify_stripe_signature(secret: &str, sig_header: &str, body: &[u8], tolerance_secs: i64) -> bool {
    let mut timestamp = None;
    let mut signatures = Vec::new();
    for part in sig_header.split(',') {
        let Some((k, v)) = part.split_once('=') else { continue };
        match k.trim() {
            "t" => timestamp = v.trim().parse::<i64>().ok(),
            "v1" => signatures.push(v.trim().to_string()),
            _ => {}
        }
    }
    let Some(ts) = timestamp else { return false };
    let now = chrono::Utc::now().timestamp();
    if (now - ts).abs() > tolerance_secs {
        return false;
    }

    let mut signed_payload = format!("{ts}.").into_bytes();
    signed_payload.extend_from_slice(body);
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    let expected = hex_bytes(hmac::sign(&key, &signed_payload).as_ref());
    signatures.iter().any(|s| const_eq(s.as_bytes(), expected.as_bytes()))
}

fn const_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn decode_32(raw: &str) -> Result<[u8; 32]> {
    let trimmed = raw.trim();
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let mut out = [0u8; 32];
        for (i, chunk) in trimmed.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            let hi = (chunk[0] as char).to_digit(16).unwrap_or(0) as u8;
            let lo = (chunk[1] as char).to_digit(16).unwrap_or(0) as u8;
            out[i] = (hi << 4) | lo;
        }
        return Ok(out);
    }
    if let Ok(b) = STANDARD.decode(trimmed).or_else(|_| URL_SAFE_NO_PAD.decode(trimmed))
        && b.len() == 32
    {
        return b.try_into().map_err(|_| ShaleError::Engine("key len".into()));
    }
    if trimmed.len() == 32 {
        return trimmed.as_bytes().try_into().map_err(|_| ShaleError::Engine("key len".into()));
    }
    Err(ShaleError::Engine("TOKEN_ENC_KEY must decode to exactly 32 bytes".into()))
}

fn load_or_init_local_key(path: &Path) -> Result<[u8; 32]> {
    if let Ok(raw) = fs::read_to_string(path)
        && let Ok(k) = decode_32(&raw)
    {
        ensure_key_perms(path);
        return Ok(k);
    }
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    let mut k = [0u8; 32];
    SystemRandom::new()
        .fill(&mut k)
        .map_err(|_| ShaleError::Engine("rng failure".into()))?;
    write_secret_file(path, &hex_bytes(&k))?;
    Ok(k)
}

#[cfg(unix)]
fn write_secret_file(path: &Path, content: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(content.as_bytes())?;
    Ok(())
}

#[cfg(not(unix))]
fn write_secret_file(path: &Path, content: &str) -> Result<()> {
    fs::write(path, content)?;
    Ok(())
}

#[cfg(unix)]
fn ensure_key_perms(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn ensure_key_perms(_path: &Path) {}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
