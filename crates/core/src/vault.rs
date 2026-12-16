//! Un testo chiuso con la password scelta esportando: Argon2id ne fa la chiave, XChaCha20-Poly1305
//! cifra e fa accorgere se la password è sbagliata o il file è stato toccato.

use crate::lang::tr;
use crate::tf;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::Aead};
use serde::{Deserialize, Serialize};

pub const MIN_PASSWORD: usize = 8;
pub fn wrong_password() -> &'static str {
    tr("password del file sbagliata", "wrong file password")
}

/* Quanto costa provare una password: i valori consigliati da OWASP per Argon2id. */
const MEMORY_KIB: u32 = 19 * 1024;
const PASSES: u32 = 2;
/// Un file non può chiedere più di così (memoria e tempo).
const MAX_MEMORY_KIB: u32 = 256 * 1024;
const MAX_PASSES: u32 = 10;

#[derive(Debug, Serialize, Deserialize)]
pub struct Sealed {
    memory_kib: u32,
    passes: u32,
    salt: String,
    nonce: String,
    data: String,
}

fn cipher(password: &str, salt: &[u8], memory_kib: u32, passes: u32) -> Result<XChaCha20Poly1305, String> {
    let broken = || tr("il file è rovinato", "the file is damaged").to_string();
    if memory_kib > MAX_MEMORY_KIB || passes > MAX_PASSES {
        return Err(broken());
    }
    let params = Params::new(memory_kib, passes, 1, Some(32)).map_err(|_| broken())?;
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|_| broken())?;
    XChaCha20Poly1305::new_from_slice(&key).map_err(|_| broken())
}

pub fn seal(text: &str, password: &str) -> Result<Sealed, String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(tf!("la password del file deve avere almeno {MIN_PASSWORD} caratteri", "the file password needs at least {MIN_PASSWORD} characters"));
    }
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut salt).and_then(|()| getrandom::fill(&mut nonce)).map_err(|e| e.to_string())?;
    let data = cipher(password, &salt, MEMORY_KIB, PASSES)?
        .encrypt(&XNonce::from(nonce), text.as_bytes())
        .map_err(|_| tr("non riesco a cifrare il file", "I cannot encrypt the file").to_string())?;
    Ok(Sealed {
        memory_kib: MEMORY_KIB,
        passes: PASSES,
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce),
        data: STANDARD.encode(data),
    })
}

pub fn open(sealed: &Sealed, password: &str) -> Result<String, String> {
    let broken = || tr("il file è rovinato", "the file is damaged").to_string();
    let decode = |text: &str| STANDARD.decode(text).map_err(|_| broken());
    let nonce: [u8; 24] = decode(&sealed.nonce)?.try_into().map_err(|_| broken())?;
    let plain = cipher(password, &decode(&sealed.salt)?, sealed.memory_kib, sealed.passes)?
        .decrypt(&XNonce::from(nonce), decode(&sealed.data)?.as_slice())
        .map_err(|_| wrong_password().to_string())?;
    String::from_utf8(plain).map_err(|_| broken())
}
