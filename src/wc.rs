//! WalletConnect v2, only what Fondos needs: pair with a wallet, and ask it
//! for a signature. Each thing opens the relay and closes it when done, so
//! nothing stays connected; what the wallet sent meanwhile waits there.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::Ordering;
use std::time::Duration;

use base64::prelude::*;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::ChaCha20Poly1305;
use ed25519_dalek::Signer;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tungstenite::Message;

use crate::net::{self, Res, Stop};
use crate::sign::{hex, random, unhex};

const PROJECT: &str = "35d44d49c2dee217a3eb24bb4410acc7"; // hyperV's, public
const RELAY: &str = "wss://relay.walletconnect.org";

fn bare(b: &[u8]) -> String { hex(b)[2..].into() }
fn base58(b: &[u8]) -> String {
    let mut d: Vec<u8> = vec![];
    for x in b {
        let mut c = *x as u32;
        for y in d.iter_mut() { c += (*y as u32) << 8; *y = (c % 58) as u8; c /= 58; }
        while c > 0 { d.push((c % 58) as u8); c /= 58; }
    }
    let zeros = b.iter().take_while(|x| **x == 0).count();
    "1".repeat(zeros) + d.iter().rev().map(|i| b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"[*i as usize] as char).collect::<String>().as_str()
}
/// `me`: who this app is for the relay. It has to be the same one that paired
fn token(me: &[u8; 32]) -> String {
    let k = ed25519_dalek::SigningKey::from_bytes(me);
    let id = [&[0xed, 0x01][..], &k.verifying_key().to_bytes()].concat();
    let now = net::now_ms() / 1000;
    let e = |v: Value| BASE64_URL_SAFE_NO_PAD.encode(v.to_string());
    let t = format!("{}.{}", e(json!({ "alg": "EdDSA", "typ": "JWT" })), e(json!({ "iss": format!("did:key:z{}", base58(&id)), "sub": bare(&random::<32>()), "aud": RELAY, "iat": now, "exp": now + 86400 })));
    let s = k.sign(t.as_bytes());
    format!("{t}.{}", BASE64_URL_SAFE_NO_PAD.encode(s.to_bytes()))
}
fn seal(key: &[u8; 32], v: &Value) -> String {
    let n = random::<12>();
    let c = ChaCha20Poly1305::new(key.into()).encrypt(&n.into(), v.to_string().as_bytes()).expect("cifrar");
    BASE64_STANDARD.encode([&[0][..], &n, &c].concat())
}
fn unseal(key: &[u8; 32], m: &str) -> Option<Value> {
    let b = BASE64_STANDARD.decode(m).or_else(|_| BASE64_URL_SAFE_NO_PAD.decode(m)).ok()?;
    if b.len() < 29 || b[0] != 0 { return None; }
    let n: [u8; 12] = b[1..13].try_into().ok()?;
    serde_json::from_slice(&ChaCha20Poly1305::new(key.into()).decrypt(&n.into(), &b[13..]).ok()?).ok()
}
fn topic(key: &[u8; 32]) -> String { bare(&Sha256::digest(key)) }
fn id() -> u64 { net::now_ms() as u64 * 1000 + u16::from_le_bytes(random()) as u64 % 1000 }

struct Relay { ws: tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>, waiting: Vec<(String, String)>, pinged: i64 }
impl Relay {
    fn open(me: &[u8; 32]) -> Res<Relay> {
        let s = |e: &dyn std::fmt::Display| format!("WalletConnect: {e}");
        let host = RELAY.trim_start_matches("wss://");
        let tcp = (host, 443).to_socket_addrs().map_err(|e| s(&e))?.find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).ok()).ok_or("WalletConnect: sin conexión")?;
        tcp.set_read_timeout(Some(Duration::from_secs(10))).map_err(|e| s(&e))?;
        tcp.set_write_timeout(Some(Duration::from_secs(10))).map_err(|e| s(&e))?;
        let ctl = tcp.try_clone().map_err(|e| s(&e))?;
        let (ws, _) = tungstenite::client_tls(format!("{RELAY}/?auth={}&projectId={PROJECT}", token(me)), tcp).map_err(|e| s(&e))?;
        ctl.set_read_timeout(Some(Duration::from_millis(300))).map_err(|e| s(&e))?;
        Ok(Relay { ws, waiting: vec![], pinged: net::now_ms() })
    }
    fn send(&mut self, v: Value) -> Res<()> { self.ws.send(Message::text(v.to_string())).map_err(|e| format!("WalletConnect: {e}")) }
    /// One message of the relay itself; those of topics are kept for `next`
    fn read(&mut self) -> Res<Option<Value>> {
        if net::now_ms() - self.pinged > 20_000 { self.pinged = net::now_ms(); let _ = self.ws.send(Message::Ping(Vec::new().into())); }
        let v: Value = match self.ws.read() {
            Ok(Message::Text(t)) => serde_json::from_str(t.as_str()).unwrap_or(Value::Null),
            Ok(_) => return Ok(None),
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(None),
            Err(e) => return Err(format!("WalletConnect: {e}")),
        };
        if v["method"] == "irn_subscription" {
            self.send(json!({ "id": v["id"], "jsonrpc": "2.0", "result": true }))?;
            let d = &v["params"]["data"];
            self.waiting.push((d["topic"].as_str().unwrap_or("").into(), d["message"].as_str().unwrap_or("").into()));
            return Ok(None);
        }
        Ok(Some(v))
    }
    fn call(&mut self, method: &str, params: Value) -> Res<Value> {
        let id = id();
        self.send(json!({ "id": id, "jsonrpc": "2.0", "method": method, "params": params }))?;
        let end = net::now_ms() + 15_000;
        while net::now_ms() < end {
            if let Some(v) = self.read()?.filter(|v| v["id"] == id) {
                return if v["error"].is_object() { Err(format!("WalletConnect: {}", v["error"]["message"].as_str().unwrap_or("error"))) } else { Ok(v["result"].clone()) };
            }
        }
        Err("WalletConnect no contesta".into())
    }
    fn subscribe(&mut self, topic: &str) -> Res<()> { self.call("irn_subscribe", json!({ "topic": topic })).map(|_| ()) }
    fn publish(&mut self, key: &[u8; 32], v: &Value, tag: u32, ttl: u32) -> Res<()> {
        self.call("irn_publish", json!({ "topic": topic(key), "message": seal(key, v), "ttl": ttl, "tag": tag, "prompt": matches!(tag, 1100 | 1108) })).map(|_| ())
    }
    fn answer(&mut self, key: &[u8; 32], id: &Value, tag: u32) -> Res<()> { self.publish(key, &json!({ "id": id, "jsonrpc": "2.0", "result": true }), tag, 300) }
    /// The next message that one of these keys opens: (which, what)
    fn next(&mut self, keys: &[[u8; 32]]) -> Res<Option<(usize, Value)>> {
        self.read()?;
        while !self.waiting.is_empty() {
            let (t, m) = self.waiting.remove(0);
            if let Some(i) = keys.iter().position(|k| topic(k) == t) {
                if let Some(v) = unseal(&keys[i], &m) { return Ok(Some((i, v))); }
            }
        }
        Ok(None)
    }
}

/// Pairs: `uri` gets what the wallet must scan. Gives the session (it holds the
/// channel's key: it can ask the wallet, never sign by itself)
pub fn pair(caip: &str, stop: &Stop, uri: impl FnOnce(String)) -> Res<Value> {
    let who = random::<32>();
    let mut r = Relay::open(&who)?;
    let key = random::<32>();
    let me = x25519_dalek::StaticSecret::from(random::<32>());
    let me_pub = bare(x25519_dalek::PublicKey::from(&me).as_bytes());
    let (t, end) = (topic(&key), net::now_ms() / 1000 + 300);
    r.subscribe(&t)?;
    r.publish(&key, &json!({ "id": id(), "jsonrpc": "2.0", "method": "wc_sessionPropose", "params": {
        "requiredNamespaces": {},
        "optionalNamespaces": { "eip155": { "chains": [caip], "methods": ["eth_signTypedData_v4", "eth_sendTransaction", "personal_sign", "wallet_switchEthereumChain"], "events": ["accountsChanged", "chainChanged"] } },
        "relays": [{ "protocol": "irn" }],
        "proposer": { "publicKey": me_pub, "metadata": { "name": "hyperV", "description": "Terminal de gráficos y trading para Hyperliquid", "url": "https://localhost/hyperv", "icons": [] } },
        "expiryTimestamp": end, "pairingTopic": t } }), 1100, 300)?;
    uri(format!("wc:{t}@2?expiryTimestamp={end}&relay-protocol=irn&symKey={}", bare(&key)));
    let mut keys = vec![key];
    while net::now_ms() / 1000 < end {
        if stop.load(Ordering::Relaxed) { return Err("cancelado".into()); }
        let Some((i, m)) = r.next(&keys)? else { continue };
        if i == 0 && m["error"].is_object() { return Err("la wallet lo ha rechazado".into()); }
        if let (0, Some(p), 1) = (i, m["result"]["responderPublicKey"].as_str(), keys.len()) {
            let p: [u8; 32] = unhex(p)?.try_into().map_err(|_| "respuesta rara de la wallet")?;
            let mut k = [0; 32];
            hkdf::Hkdf::<Sha256>::new(None, me.diffie_hellman(&p.into()).as_bytes()).expand(&[], &mut k).map_err(|e| e.to_string())?;
            keys.push(k);
            r.subscribe(&topic(&k))?;
        } else if m["method"] == "wc_sessionSettle" {
            r.answer(&keys[i], &m["id"], 1103)?;
            let p = &m["params"];
            let accounts = &p["namespaces"]["eip155"]["accounts"];
            let first = accounts[0].as_str().and_then(|a| a.split(':').nth(2)).ok_or("la wallet no ha dado ninguna cuenta")?;
            return Ok(json!({ "key": hex(&keys[i]), "client": hex(&who), "address": first.to_lowercase(), "accounts": accounts, "expiry": p["expiry"], "name": p["controller"]["metadata"]["name"] }));
        }
    }
    Err("nadie ha respondido en 5 minutos".into())
}
fn key_of(s: &Value, k: &str) -> Res<[u8; 32]> { unhex(s[k].as_str().unwrap_or(""))?.try_into().map_err(|_| "sesión dañada".into()) }

/// Asks the wallet something and waits until its owner answers
pub fn request(s: &Value, caip: &str, method: &str, params: Value, stop: &Stop) -> Res<Value> {
    if !s["accounts"].as_array().into_iter().flatten().any(|a| a.as_str().is_some_and(|a| a.starts_with(&format!("{caip}:")))) {
        return Err("la wallet se conectó en otra red: desconecta y conecta otra vez".into());
    }
    let key = key_of(s, "key")?;
    let mut r = Relay::open(&key_of(s, "client")?)?;
    r.subscribe(&topic(&key))?;
    let (id, end) = (id(), net::now_ms() + 300_000);
    r.publish(&key, &json!({ "id": id, "jsonrpc": "2.0", "method": "wc_sessionRequest", "params": { "request": { "method": method, "params": params, "expiryTimestamp": end / 1000 }, "chainId": caip } }), 1108, 300)?;
    while net::now_ms() < end {
        if stop.load(Ordering::Relaxed) { return Err("cancelado".into()); }
        let Some((_, m)) = r.next(&[key])? else { continue };
        if m["id"] == id {
            return if m["error"].is_object() { Err(format!("la wallet dice: {}", m["error"]["message"].as_str().unwrap_or("rechazado"))) } else { Ok(m["result"].clone()) };
        }
        match m["method"].as_str() {
            Some("wc_sessionDelete") => return Err("la wallet cerró la sesión: conecta otra vez".into()),
            Some("wc_sessionPing") => r.answer(&key, &m["id"], 1115)?,
            Some("wc_sessionEvent") => r.answer(&key, &m["id"], 1111)?,
            _ => {}
        }
    }
    Err("la wallet no ha respondido en 5 minutos".into())
}
pub fn bye(s: &Value) -> Res<()> {
    let key = key_of(s, "key")?;
    Relay::open(&key_of(s, "client")?)?.publish(&key, &json!({ "id": id(), "jsonrpc": "2.0", "method": "wc_sessionDelete", "params": { "code": 6000, "message": "Usuario desconectado" } }), 1112, 86400)
}

/// Pairs with a wallet of test (tests/wallet.mjs) and has it sign
pub fn test(caip: &str) {
    let caip = if caip.is_empty() { "eip155:421614" } else { caip };
    let stop = Stop::default();
    let go = || -> Res<()> {
        let s = pair(caip, &stop, |u| println!("URI {u}"))?;
        println!("SESION {}", json!({ "address": s["address"], "name": s["name"] }));
        // testnet answers whose signature it reads: it has to be the wallet's
        let me = s["address"].as_str().unwrap_or("").to_string();
        for mut a in [json!({ "type": "approveAgent", "agentAddress": crate::sign::address(&crate::sign::new_key())?, "agentName": "hyperv" }), json!({ "type": "withdraw3", "destination": me, "amount": "2" }), json!({ "type": "usdClassTransfer", "amount": "3", "toPerp": true })] {
            let (t, kind) = (net::now_ms() as u64, a["type"].clone());
            (a["signatureChainId"], a["hyperliquidChain"]) = (json!("0x66eee"), json!("Testnet"));
            a[if kind == "withdraw3" { "time" } else { "nonce" }] = json!(t);
            let e = crate::funds::master_action(&crate::funds::NETS[1], &s, a, t, &stop).err().unwrap_or("aceptada".into());
            println!("{kind} {} {e}", if e.to_lowercase().contains(&me) { "firma bien leída:" } else { "?" });
        }
        println!("NEGADA {:?}", request(&s, caip, "personal_sign", json!(["0x00", s["address"]]), &stop));
        bye(&s)?;
        println!("FIN");
        Ok(())
    };
    if let Err(e) = go() { println!("ERROR {e}"); }
}
