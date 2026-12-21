//! Secrets of Fondos, in ~/.local/share/hyperv-nativa (files only the user
//! reads): the agent key under a password (scrypt + ChaCha20-Poly1305; the
//! phone has no keyring), and the open WalletConnect session.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::ChaCha20Poly1305;
use serde_json::{json, Value};

use crate::net::Res;
use crate::sign::{self, Key};

fn path(name: &str) -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    base.join("hyperv-nativa").join(name)
}
pub fn load(name: &str) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(path(name)).ok()?).ok() }
pub fn save(name: &str, v: &Value) -> Res<()> {
    let p = path(name);
    let tmp = p.with_extension("tmp");
    let go = || -> std::io::Result<()> {
        std::fs::create_dir_all(p.parent().unwrap())?;
        let _ = std::fs::remove_file(&tmp);
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(v.to_string().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &p)
    };
    go().map_err(|e| format!("no se pudo guardar: {e}"))
}
pub fn forget(name: &str) { let _ = std::fs::remove_file(path(name)); }

const LOG_N: u8 = 16; // 64 MB, a few tenths of a second
fn cipher(pass: &str, salt: &[u8], log_n: u8) -> Res<ChaCha20Poly1305> {
    let mut k = [0; 32];
    let p = scrypt::Params::new(log_n, 8, 1, 32).map_err(|e| e.to_string())?;
    scrypt::scrypt(pass.as_bytes(), salt, &p, &mut k).map_err(|e| e.to_string())?;
    Ok(ChaCha20Poly1305::new(&k.into()))
}
pub fn lock(key: &Key, pass: &str) -> Res<Value> {
    if pass.chars().count() < 6 { return Err("la contraseña necesita 6 caracteres o más".into()); }
    let (salt, nonce) = (sign::random::<16>(), sign::random::<12>());
    let box_ = cipher(pass, &salt, LOG_N)?.encrypt(&nonce.into(), &key[..]).map_err(|_| "no se pudo cifrar")?;
    Ok(json!({ "salt": sign::hex(&salt), "nonce": sign::hex(&nonce), "box": sign::hex(&box_), "n": LOG_N }))
}
pub fn unlock(v: &Value, pass: &str) -> Res<Key> {
    let part = |k: &str| sign::unhex(v[k].as_str().unwrap_or(""));
    let nonce: [u8; 12] = part("nonce")?.try_into().map_err(|_| "fichero dañado")?;
    let k = cipher(pass, &part("salt")?, (v["n"].as_u64().unwrap_or(16) as u8).min(20))?.decrypt(&nonce.into(), &part("box")?[..]).map_err(|_| "contraseña incorrecta")?;
    k.try_into().map_err(|_| "fichero dañado".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let k = sign::new_key();
        let v = lock(&k, "una clave").unwrap();
        assert_eq!(unlock(&v, "una clave").unwrap(), k);
        assert_eq!(unlock(&v, "otra clave").unwrap_err(), "contraseña incorrecta");
        assert!(lock(&k, "corta").is_err());
        assert!(!v.to_string().contains(&sign::hex(&k)[2..]));
    }
}
