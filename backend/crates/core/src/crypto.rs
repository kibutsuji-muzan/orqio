use crate::error::{AppError, AppResult};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

pub fn hash_password(password: &str) -> AppResult<String> {
    if password.len() < 8 {
        return Err(AppError::Validation(
            "Password must be at least 8 characters long".into(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Crypto(format!("Failed to hash password: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> AppResult<bool> {
    let parsed = PasswordHash::new(hash)
        .map_err(|e| AppError::Crypto(format!("Invalid stored password hash: {e}")))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

pub fn encrypt_secret(key: &[u8; 32], plaintext: &str) -> AppResult<(Vec<u8>, Vec<u8>)> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::Crypto(format!("Invalid cipher key: {e}")))?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| AppError::Crypto(format!("Encryption failed: {e}")))?;
    Ok((ciphertext, nonce_bytes.to_vec()))
}

pub fn decrypt_secret(key: &[u8; 32], ciphertext: &[u8], nonce_bytes: &[u8]) -> AppResult<String> {
    if nonce_bytes.len() != 12 {
        return Err(AppError::Crypto("Invalid nonce length".into()));
    }
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::Crypto(format!("Invalid cipher key: {e}")))?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| AppError::Crypto("Decryption failed".into()))?;
    String::from_utf8(plaintext)
        .map_err(|_| AppError::Crypto("Decrypted credential is not valid UTF-8".into()))
}

pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn generate_random_token(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len];
    rand::thread_rng().fill_bytes(&mut buf);
    hex::encode(buf)
}

pub fn sign_meta_webhook_payload(app_secret: &str, raw_body: &[u8]) -> String {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(app_secret.as_bytes())
        .expect("HMAC accepts any key size");
    mac.update(raw_body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

/// Verifies Meta `X-Hub-Signature-256: sha256=<hex>` against the raw body and app_secret.
pub fn verify_meta_webhook_signature(app_secret: &str, raw_body: &[u8], header_value: &str) -> bool {
    let Some(provided_hex) = header_value.strip_prefix("sha256=") else {
        return false;
    };
    let Ok(provided_bytes) = hex::decode(provided_hex.trim()) else {
        return false;
    };
    let Ok(mut mac) = <HmacSha256 as Mac>::new_from_slice(app_secret.as_bytes()) else {
        return false;
    };
    mac.update(raw_body);
    let expected = mac.finalize().into_bytes();
    if expected.len() != provided_bytes.len() {
        return false;
    }
    expected.ct_eq(&provided_bytes).into()
}

pub fn sign_csrf_token(secret: &str, session_id: &str) -> String {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key size");
    mac.update(session_id.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn verify_csrf_token(secret: &str, session_id: &str, token: &str) -> bool {
    let expected = sign_csrf_token(secret, session_id);
    if expected.len() != token.len() {
        return false;
    }
    expected.as_bytes().ct_eq(token.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key = [7u8; 32];
        let secret = "ya29.super-secret-oauth-token";
        let (ct, nonce) = encrypt_secret(&key, secret).unwrap();
        assert_ne!(ct, secret.as_bytes());
        let plain = decrypt_secret(&key, &ct, &nonce).unwrap();
        assert_eq!(plain, secret);
    }

    #[test]
    fn test_password_hash_and_verify() {
        let hash = hash_password("StrongPass123!").unwrap();
        assert!(verify_password("StrongPass123!", &hash).unwrap());
        assert!(!verify_password("WrongPass123!", &hash).unwrap());
    }

    #[test]
    fn test_meta_webhook_signature() {
        let secret = "my_meta_app_secret";
        let payload = br#"{"object":"whatsapp_business_account"}"#;
        let mut mac = <HmacSha256 as Mac>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(payload);
        let sig = format!("sha256={}", hex::encode(mac.finalize().into_bytes()));
        assert!(verify_meta_webhook_signature(secret, payload, &sig));
        assert!(!verify_meta_webhook_signature(secret, payload, "sha256=deadbeef"));
    }
}
