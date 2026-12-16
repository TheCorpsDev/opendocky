//! Le password salvate nel profilo: cifrate da Windows (DPAPI), leggibili solo da questo utente su
//! questo computer. Non protegge da un programma che gira con lo stesso utente, ma il file dei profili,
//! le copie di sicurezza e un profilo portato su un altro computer non le rivelano.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
};

use crate::base64;

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr().cast_mut() }
}

/// Copia il risultato di Windows e libera il suo blocco.
fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let bytes = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe { LocalFree(Some(HLOCAL(out.pbData.cast()))) };
    bytes
}

/// Cifra il testo e lo restituisce in base64.
pub fn seal(plain: &str) -> Result<String, String> {
    let input = blob(plain.as_bytes());
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }
        .map_err(|e| tf!("non riesco a cifrare la password: {e}", "I cannot encrypt the password: {e}"))?;
    Ok(base64::encode(&take(out)))
}

/// Il testo di prima. Fallisce se il profilo viene da un altro utente o da un altro computer.
pub fn open(secret: &str) -> Result<String, String> {
    let bytes = base64::decode(secret)?;
    let input = blob(&bytes);
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }
        .map_err(|_| tr("non riesco a leggere la password: è stata salvata da un altro utente o su un altro computer", "I cannot read the password: it was saved by another user or on another computer").to_string())?;
    String::from_utf8(take(out)).map_err(|_| tr("password non valida", "invalid password").into())
}
