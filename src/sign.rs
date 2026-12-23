//! Signatures of Hyperliquid, as in hyperV's sign.js.
//! L1 actions (orders, cancels, leverage): msgpack + nonce -> keccak -> a
//! "phantom agent", signed with the agent key. User actions (approveAgent,
//! withdraw3, usdClassTransfer): EIP-712, signed by the master wallet.

use k256::ecdsa::SigningKey;
use serde_json::{json, Value};
use sha3::{Digest, Keccak256};

use crate::net::Res;

pub type Key = [u8; 32];

pub fn keccak(b: &[u8]) -> [u8; 32] { Keccak256::digest(b).into() }
pub fn hex(b: &[u8]) -> String { b.iter().fold("0x".to_string(), |s, x| s + format!("{x:02x}").as_str()) }
pub fn unhex(h: &str) -> Res<Vec<u8>> {
    let h = h.strip_prefix("0x").unwrap_or(h);
    if h.len() % 2 != 0 || !h.bytes().all(|c| c.is_ascii_hexdigit()) { return Err("hexadecimal no válido".into()); }
    Ok((0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap()).collect())
}
pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("sin azar del sistema");
    b
}
pub fn new_key() -> Key {
    loop { let k = random(); if SigningKey::from_slice(&k).is_ok() { return k; } }
}
pub fn address(k: &Key) -> Res<String> {
    let sk = SigningKey::from_slice(k).map_err(|_| "clave no válida")?;
    let p = sk.verifying_key().to_encoded_point(false);
    Ok(hex(&keccak(&p.as_bytes()[1..])[12..]))
}
fn sign(k: &Key, h: &[u8; 32]) -> Res<Value> {
    let sk = SigningKey::from_slice(k).map_err(|_| "clave no válida")?;
    let (s, r) = sk.sign_prehash_recoverable(h).map_err(|e| e.to_string())?;
    let b = s.to_bytes();
    Ok(json!({ "r": hex(&b[..32]), "s": hex(&b[32..]), "v": 27 + r.to_byte() }))
}
/// The 65 bytes a wallet gives -> {r, s, v}, v 27 or 28
pub fn split(sig: &str) -> Res<Value> {
    let b = unhex(sig)?;
    if b.len() != 65 { return Err("firma con longitud inesperada".into()); }
    Ok(json!({ "r": hex(&b[..32]), "s": hex(&b[32..64]), "v": if b[64] < 27 { b[64] + 27 } else { b[64] } }))
}

/// msgpack, as @msgpack/msgpack writes it. Decimals never: amounts go as text.
fn pack(v: &Value, o: &mut Vec<u8>) -> Res<()> {
    fn head(o: &mut Vec<u8>, n: usize, small: u8, max: usize, big: [u8; 2]) {
        if n < max { o.push(small | n as u8) } else if n < 1 << 16 { o.push(big[0]); o.extend((n as u16).to_be_bytes()) } else { o.push(big[1]); o.extend((n as u32).to_be_bytes()) }
    }
    match v {
        Value::Null => o.push(0xc0),
        Value::Bool(b) => o.push(0xc2 + *b as u8),
        Value::Number(n) => match n.as_u64().ok_or("número no admitido en una acción")? {
            n if n < 128 => o.push(n as u8),
            n if n < 1 << 8 => o.extend([0xcc, n as u8]),
            n if n < 1 << 16 => { o.push(0xcd); o.extend((n as u16).to_be_bytes()) }
            n if n < 1 << 32 => { o.push(0xce); o.extend((n as u32).to_be_bytes()) }
            n => { o.push(0xcf); o.extend(n.to_be_bytes()) }
        },
        Value::String(s) => {
            if (32..256).contains(&s.len()) { o.extend([0xd9, s.len() as u8]) } else { head(o, s.len(), 0xa0, 32, [0xda, 0xdb]) }
            o.extend(s.as_bytes());
        }
        Value::Array(a) => { head(o, a.len(), 0x90, 16, [0xdc, 0xdd]); for x in a { pack(x, o)?; } }
        Value::Object(m) => { head(o, m.len(), 0x80, 16, [0xde, 0xdf]); for (k, x) in m { pack(&json!(k), o)?; pack(x, o)?; } }
    }
    Ok(())
}
fn word(kind: &str, v: &Value) -> Res<[u8; 32]> {
    let mut w = [0; 32];
    match kind {
        "string" => return Ok(keccak(v.as_str().ok_or("falta un texto")?.as_bytes())),
        "bytes32" => w.copy_from_slice(&unhex(v.as_str().unwrap_or(""))?),
        "address" => { let b = unhex(v.as_str().unwrap_or(""))?; if b.len() != 20 { return Err("dirección no válida".into()); } w[12..].copy_from_slice(&b) }
        "bool" => w[31] = v.as_bool().ok_or("falta sí o no")? as u8,
        _ => w[24..].copy_from_slice(&v.as_u64().ok_or("falta un número")?.to_be_bytes()),
    }
    Ok(w)
}
fn structure(name: &str, fields: &Value, data: &Value) -> Res<[u8; 32]> {
    let f: Vec<(&str, &str)> = fields.as_array().into_iter().flatten().map(|f| (f["type"].as_str().unwrap_or(""), f["name"].as_str().unwrap_or(""))).collect();
    let mut b = keccak(format!("{name}({})", f.iter().map(|(t, n)| format!("{t} {n}")).collect::<Vec<_>>().join(",")).as_bytes()).to_vec();
    for (t, n) in f { b.extend(word(t, &data[n])?); }
    Ok(keccak(&b))
}
pub fn typed_hash(td: &Value) -> Res<[u8; 32]> {
    let kind = td["primaryType"].as_str().unwrap_or("");
    let mut b = vec![0x19, 0x01];
    b.extend(structure("EIP712Domain", &td["types"]["EIP712Domain"], &td["domain"])?);
    b.extend(structure(kind, &td["types"][kind], &td["message"])?);
    Ok(keccak(&b))
}
fn fields(f: &[(&str, &str)]) -> Value { json!(f.iter().map(|(n, t)| json!({ "name": n, "type": t })).collect::<Vec<_>>()) }
fn typed(domain: &str, chain: u64, kind: &str, f: &[(&str, &str)], message: Value) -> Value {
    json!({
        "domain": { "name": domain, "version": "1", "chainId": chain, "verifyingContract": "0x0000000000000000000000000000000000000000" },
        "types": { "EIP712Domain": fields(&[("name", "string"), ("version", "string"), ("chainId", "uint256"), ("verifyingContract", "address")]), kind: fields(f) },
        "primaryType": kind, "message": message,
    })
}
pub fn sign_l1(k: &Key, action: &Value, nonce: u64, mainnet: bool) -> Res<Value> {
    let mut b = vec![];
    pack(action, &mut b)?;
    b.extend(nonce.to_be_bytes());
    b.push(0); // no vault
    let msg = json!({ "source": if mainnet { "a" } else { "b" }, "connectionId": hex(&keccak(&b)) });
    sign(k, &typed_hash(&typed("Exchange", 1337, "Agent", &[("source", "string"), ("connectionId", "bytes32")], msg))?)
}
/// What the master wallet is asked to sign (eth_signTypedData_v4) for a user action
pub fn user_typed(action: &Value) -> Res<Value> {
    let (kind, f): (&str, &[(&str, &str)]) = match action["type"].as_str().unwrap_or("") {
        "approveAgent" => ("HyperliquidTransaction:ApproveAgent", &[("hyperliquidChain", "string"), ("agentAddress", "address"), ("agentName", "string"), ("nonce", "uint64")]),
        "withdraw3" => ("HyperliquidTransaction:Withdraw", &[("hyperliquidChain", "string"), ("destination", "string"), ("amount", "string"), ("time", "uint64")]),
        "usdClassTransfer" => ("HyperliquidTransaction:UsdClassTransfer", &[("hyperliquidChain", "string"), ("amount", "string"), ("toPerp", "bool"), ("nonce", "uint64")]),
        t => return Err(format!("acción desconocida: {t}")),
    };
    let chain = u64::from_str_radix(action["signatureChainId"].as_str().unwrap_or("").trim_start_matches("0x"), 16).map_err(|_| "red no válida")?;
    let msg: serde_json::Map<_, _> = f.iter().map(|(n, _)| (n.to_string(), action[*n].clone())).collect();
    Ok(typed("HyperliquidSignTransaction", chain, kind, f, Value::Object(msg)))
}

/// 8 decimals at most, without spare zeros
pub fn wire(x: f64) -> Res<String> {
    let s = format!("{x:.8}");
    if !x.is_finite() || (s.parse::<f64>().unwrap() - x).abs() >= 1e-12_f64.max(x.abs() * 1e-15) { return Err(format!("redondeo no válido: {x}")); }
    let s = s.trim_end_matches('0').trim_end_matches('.');
    Ok(if s == "-0" { "0".into() } else { s.into() })
}
fn round(x: f64) -> f64 { (x + 0.5).floor() } // as JavaScript's
pub fn round_sz(sz: f64, dec: i32) -> f64 { let f = 10f64.powi(dec); round(sz * f) / f }
/// Perpetuals: 5 figures, and 6 − szDecimals decimals at most
pub fn round_px(px: f64, sz_dec: i32) -> f64 {
    if !(px > 0.0) { return 0.0; }
    let scale = 10f64.powi(4 - px.log10().floor() as i32);
    let r = round(px * scale) / scale;
    let f = 10f64.powi((6 - sz_dec).max(0));
    round(r * f) / f
}

/// With fixed data, to compare with hyperV's own code (tests/compare-sign.mjs)
pub fn dump() -> Value {
    let k: Key = std::array::from_fn(|i| i as u8 * 7 + 1);
    let acts = crate::funds::samples();
    let long = "x".repeat(40);
    let user = [
        json!({ "type": "approveAgent", "signatureChainId": "0xa4b1", "hyperliquidChain": "Mainnet", "agentAddress": address(&k).unwrap(), "agentName": "hyperv valid_until 1797878040000", "nonce": 1797878040000u64 }),
        json!({ "type": "withdraw3", "signatureChainId": "0xa4b1", "hyperliquidChain": "Mainnet", "destination": address(&k).unwrap(), "amount": "12.5", "time": 1797878040001u64 }),
        json!({ "type": "usdClassTransfer", "signatureChainId": "0x66eee", "hyperliquidChain": "Testnet", "amount": "3", "toPerp": true, "nonce": 1797878040002u64 }),
    ];
    let odd = json!({ "a": [1, 127, 128, 255, 256, 65535, 65536, 4294967295u64, 4294967296u64], "b": null, "c": (0..20).collect::<Vec<_>>(), "d": long, "e": { "f": false } });
    let mut all = acts;
    all.push(odd);
    let nums = [44851.37, 0.0026104, 65.123456, 1.0, 123456.789, 0.00001234, 999.995, 2.5];
    json!({
        "key": hex(&k), "address": address(&k).unwrap(),
        "l1": all.iter().flat_map(|a| [true, false].map(|m| json!({ "action": a, "nonce": 1797878040123u64, "main": m, "sig": sign_l1(&k, a, 1797878040123, m).unwrap() }))).collect::<Vec<_>>(),
        "user": user.iter().map(|a| { let t = user_typed(a).unwrap(); json!({ "action": a, "typed": t, "hash": hex(&typed_hash(&t).unwrap()) }) }).collect::<Vec<_>>(),
        "px": nums.iter().flat_map(|x| (0..6).map(move |d| json!([x, d, round_px(*x, d), round_sz(*x, d), wire(round_px(*x, d)).unwrap()]))).collect::<Vec<_>>(),
    })
}
