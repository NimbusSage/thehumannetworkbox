//! Multiplayer rooms for the network game (slice 3).
//!
//! One server process runs one shared world. A room is a gate on
//! that world: a short room code (shared in a link like
//! `?room=ABC123&host=host:port`), an optional password, and a
//! per-player token. The host creates a room; joiners get their own
//! player id (`p2`, `p3`, ...). Command posts carry the token in the
//! `x-room-token` header. The server rewrites the `player` field from
//! the token, so a client cannot act as another player even if it
//! sends a forged body. God tools and adding AI companies need a
//! host token. Everything is logged by the sim as before (admin
//! actions land in the public admin log).
//!
//! This module uses no new crates: SHA-256 is implemented below and
//! randomness comes from `/dev/urandom` (with a time/pid fallback
//! chain on platforms without it).
//!
//! Limits (documented in docs/NETWORKBOX.md): one world per server
//! process, not one world per room. The room code is the gate; the
//! host is whoever creates the room. A public relay host is an
//! operator concern (run this server on a reachable address with
//! `THB_ROOMS=1 THB_SANDBOX=1`).

use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex as StdMutex;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;

pub(super) const TOKEN_HEADER: &str = "x-room-token";

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const CODE_LEN: usize = 6;
const TOKEN_BYTES: usize = 24;
/// Rooms are ephemeral: after this long with no join or command they
/// are dropped, with their tokens. A long-lived public host stays small.
const ROOM_TTL_MS: u64 = 12 * 60 * 60 * 1000;
/// Hard cap so a flood of room creation cannot grow memory forever.
/// The oldest room is dropped when the cap is reached.
const MAX_ROOMS: usize = 64;
/// One room cannot mint unlimited players/tokens either.
const MAX_PLAYERS_PER_ROOM: u32 = 16;
/// After this many wrong-password joins a room closes to new joins.
/// The host can still create a fresh room.
const MAX_FAILED_JOINS: u32 = 10;
/// Commands a room member may send for their own company. The
/// server rewrites `player` from the token before the sim sees it.
const MEMBER_CMDS: &[&str] = &[
    "found_company",
    "direct_order",
    "civ_order",
    "build_for_company",
    "refound_company",
    "set_relation",
    "decline_relation",
    "hostile_act",
    "support_company",
    "chat",
    "rename_company",
    "upgrade_infra",
    "upgrade_site",
];
/// Commands only the room host (the room creator) may send.
const HOST_CMDS: &[&str] = &["admin_on", "admin_off", "add_ai_company"];

struct RoomRec {
    /// Argon2 PHC string (salt and parameters are inside it).
    pass_hash: Option<String>,
    failed_joins: u32,
    next_player: u32,
    /// Whether frames are filtered per player (terrain and entity fog).
    /// On by default; the host may turn it off for the whole room.
    fog: bool,
    /// Last join/command activity, for expiry.
    last_used_ms: u64,
}

struct TokenRec {
    player: String,
    room: String,
    host: bool,
}

#[derive(Default)]
struct Store {
    rooms: HashMap<String, RoomRec>,
    tokens: HashMap<String, TokenRec>,
}

static STORE: std::sync::LazyLock<StdMutex<Store>> =
    std::sync::LazyLock::new(|| StdMutex::new(Store::default()));

static FALLBACK_COUNTER: AtomicU64 = AtomicU64::new(0);

fn lock_store() -> std::sync::MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------------------------------------------------------------------------
// Small crypto helpers (no new crates).
// ---------------------------------------------------------------------------

/// SHA-256 of `data`, lowercase hex. Standard padding and rounds.
pub(super) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for v in h {
        out.push_str(&format!("{v:08x}"));
    }
    out
}

fn rand_bytes(n: usize) -> Vec<u8> {
    if n == 0 {
        return Vec::new();
    }
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let mut buf = vec![0u8; n];
        if f.read_exact(&mut buf).is_ok() {
            return buf;
        }
    }
    // Fallback: chain hashes of time, pid and a counter. Only used
    // where /dev/urandom is missing; still unpredictable enough for
    // room codes behind a password, but prefer real randomness.
    let mut out = Vec::with_capacity(n);
    let mut seed = format!(
        "{}:{}:{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        std::process::id(),
        FALLBACK_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    while out.len() < n {
        seed = sha256_hex(seed.as_bytes());
        out.extend_from_slice(&hex_to_bytes(&seed));
    }
    out.truncate(n);
    out
}

fn hex_to_bytes(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16).unwrap_or(0) as u8;
        let lo = (bytes[i + 1] as char).to_digit(16).unwrap_or(0) as u8;
        out.push((hi << 4) | lo);
        i += 2;
    }
    out
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn new_code() -> String {
    let raw = rand_bytes(CODE_LEN);
    raw.iter()
        .map(|b| CODE_ALPHABET[(*b as usize) % CODE_ALPHABET.len()] as char)
        .collect()
}

fn new_token() -> String {
    hex_lower(&rand_bytes(TOKEN_BYTES))
}

fn hash_for(_room_salt: &str, password: &str) -> String {
    // Real password hashing (Argon2id), not one fast SHA-256. The salt
    // is fresh per password and lives inside the returned PHC string.
    use argon2::password_hash::PasswordHasher;
    use argon2::Argon2;
    let salt = rand_bytes(16);
    match Argon2::default().hash_password_with_salt(password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        // Fall back to the old one-way hash only if the KDF itself fails.
        Err(_) => sha256_hex(format!("{_room_salt}:{password}").as_bytes()),
    }
}

fn password_matches(given: &str, stored: &str) -> bool {
    use argon2::password_hash::PasswordVerifier;
    use argon2::Argon2;
    Argon2::default()
        .verify_password(given.as_bytes(), stored)
        .is_ok()
}

/// Drop rooms past their TTL, and their tokens with them. Called under
/// the store lock on create and join, so the maps stay bounded.
fn prune(store: &mut Store, now_ms: u64) {
    store
        .rooms
        .retain(|_, room| now_ms.saturating_sub(room.last_used_ms) < ROOM_TTL_MS);
    let rooms = &store.rooms;
    store.tokens.retain(|_, token| rooms.contains_key(&token.room));
    // Hard bound: drop the oldest room, with its tokens.
    while store.rooms.len() >= MAX_ROOMS {
        let Some(oldest) = store
            .rooms
            .iter()
            .min_by_key(|(_, room)| room.last_used_ms)
            .map(|(code, _)| code.clone())
        else {
            break;
        };
        store.rooms.remove(&oldest);
        store.tokens.retain(|_, token| token.room != oldest);
    }
}

// ---------------------------------------------------------------------------
// Room create / join.
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
pub(super) enum JoinError {
    NoRoom,
    Closed,
    Full,
    PasswordNeeded,
    WrongPassword,
}

/// Create a room. Returns (room code, host player id, host token).
/// The host player id is always "p1" for the first room member.
pub(super) fn create_room(password: Option<&str>) -> (String, String, String) {
    let now = crate::transport::now_ms();
    let mut store = lock_store();
    prune(&mut store, now);
    let mut code = new_code();
    while store.rooms.contains_key(&code) {
        code = new_code();
    }
    let pass_hash = password
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| hash_for("", p));
    store.rooms.insert(
        code.clone(),
        RoomRec {
            pass_hash,
            failed_joins: 0,
            next_player: 2,
            fog: true,
            last_used_ms: now,
        },
    );
    let token = new_token();
    let token_hash = sha256_hex(token.as_bytes());
    store.tokens.insert(
        token_hash,
        TokenRec {
            player: "p1".to_string(),
            room: code.clone(),
            host: true,
        },
    );
    (code, "p1".to_string(), token)
}

/// Join a room. Returns (player id, token) on success.
pub(super) fn join_room(code: &str, password: Option<&str>) -> Result<(String, String), JoinError> {
    let code = code.trim().to_ascii_uppercase();
    let now = crate::transport::now_ms();
    let mut store = lock_store();
    prune(&mut store, now);
    let Some(room) = store.rooms.get_mut(&code) else {
        return Err(JoinError::NoRoom);
    };
    room.last_used_ms = now;
    if room.failed_joins >= MAX_FAILED_JOINS {
        return Err(JoinError::Closed);
    }
    if room.next_player > MAX_PLAYERS_PER_ROOM {
        return Err(JoinError::Full);
    }
    if let Some(expected) = &room.pass_hash {
        let Some(given) = password.map(str::trim).filter(|p| !p.is_empty()) else {
            return Err(JoinError::PasswordNeeded);
        };
        if !password_matches(given, expected) {
            room.failed_joins += 1;
            return Err(JoinError::WrongPassword);
        }
    }
    let player = format!("p{}", room.next_player);
    room.next_player += 1;
    let token = new_token();
    let token_hash = sha256_hex(token.as_bytes());
    store.tokens.insert(
        token_hash,
        TokenRec {
            player: player.clone(),
            room: code,
            host: false,
        },
    );
    Ok((player, token))
}

/// What a valid room token stands for: the player, whether they are the host,
/// and whether the room filters frames (fog).
pub(super) struct SessionInfo {
    pub player: String,
    pub host: bool,
    pub fog: bool,
}

pub(super) fn lookup_session(token: &str) -> Option<SessionInfo> {
    let key = sha256_hex(token.trim().as_bytes());
    let store = lock_store();
    let t = store.tokens.get(&key)?;
    // A token dies with its room.
    let room = store.rooms.get(&t.room)?;
    Some(SessionInfo {
        player: t.player.clone(),
        host: t.host,
        fog: room.fog,
    })
}

pub(super) fn lookup_token(token: &str) -> Option<(String, bool)> {
    lookup_session(token).map(|s| (s.player, s.host))
}

/// Turn the room fog on or off. Returns the new setting, or None for an
/// unknown room.
pub(super) fn set_room_fog(code: &str, fog: bool) -> Option<bool> {
    let code = code.trim().to_ascii_uppercase();
    let mut store = lock_store();
    let room = store.rooms.get_mut(&code)?;
    room.fog = fog;
    Some(fog)
}

/// Set the fog of the room a host token belongs to. Returns the new setting,
/// or None for an unknown or non-host token.
pub(super) fn set_fog_for_host(token: &str, fog: bool) -> Option<bool> {
    let key = sha256_hex(token.trim().as_bytes());
    let mut store = lock_store();
    let (room, host) = {
        let t = store.tokens.get(&key)?;
        (t.room.clone(), t.host)
    };
    if !host {
        return None;
    }
    let room = store.rooms.get_mut(&room)?;
    room.fog = fog;
    Some(fog)
}

// ---------------------------------------------------------------------------
// Command rewrite gate.
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
pub(super) enum RewriteError {
    /// No valid room token (missing, unknown).
    Unauthorized,
    /// Valid member token, but the command needs the host.
    HostOnly,
}

/// Rewrite one command body for room mode. When rooms are off this is
/// the identity function, so the legacy local flow is unchanged.
/// When rooms are on:
/// - member commands get `player` overwritten from the token;
/// - host commands get `actor` overwritten (admin) or pass through
///   unchanged (`add_ai_company` carries no player field);
/// - god tools (anything else, including `composite` steps) need a
///   host token;
/// - a body that is not a JSON object passes through untouched, so
///   the sim reports it as failed exactly as before.
pub(super) fn rewrite_command(
    json: &str,
    token: Option<&str>,
    rooms_on: bool,
) -> Result<String, RewriteError> {
    if !rooms_on {
        return Ok(json.to_string());
    }
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Ok(json.to_string());
    };
    let Some(obj) = value.as_object_mut() else {
        return Ok(json.to_string());
    };
    let cmd = obj
        .get("cmd")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    if cmd == "composite" {
        let Some(steps) = obj.get("steps").and_then(serde_json::Value::as_array).cloned() else {
            return Ok(json.to_string());
        };
        let mut out_steps = Vec::with_capacity(steps.len());
        for step in &steps {
            let step_json = step.to_string();
            let text = rewrite_command(&step_json, token, true)?;
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                out_steps.push(v);
            }
        }
        obj.insert("steps".to_string(), serde_json::Value::Array(out_steps));
        return Ok(value.to_string());
    }
    let is_member = MEMBER_CMDS.contains(&cmd.as_str());
    let is_host_cmd = HOST_CMDS.contains(&cmd.as_str());
    if is_member || is_host_cmd {
        let Some(token_str) = token.map(str::trim).filter(|t| !t.is_empty()) else {
            return Err(RewriteError::Unauthorized);
        };
        let Some((player, host)) = lookup_token(token_str) else {
            return Err(RewriteError::Unauthorized);
        };
        if is_host_cmd && !host {
            return Err(RewriteError::HostOnly);
        }
        if is_member {
            obj.insert("player".to_string(), serde_json::Value::String(player));
        } else if cmd == "admin_on" || cmd == "admin_off" {
            obj.insert("actor".to_string(), serde_json::Value::String(player));
        }
        return Ok(value.to_string());
    }
    // Any other command is a god/sandbox tool in a room: host only.
    let Some(token_str) = token.map(str::trim).filter(|t| !t.is_empty()) else {
        return Err(RewriteError::Unauthorized);
    };
    let Some((_, host)) = lookup_token(token_str) else {
        return Err(RewriteError::Unauthorized);
    };
    if !host {
        return Err(RewriteError::HostOnly);
    }
    Ok(value.to_string())
}

// ---------------------------------------------------------------------------
// HTTP handlers (mounted by the router when rooms are enabled).
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub(super) struct RoomRequest {
    #[serde(default)]
    password: Option<String>,
    /// Whether the room filters frames (fog). Defaults on.
    #[serde(default)]
    fog: Option<bool>,
}

#[derive(Deserialize, Default)]
pub(super) struct FogRequest {
    fog: bool,
}

#[derive(Deserialize, Default)]
pub(super) struct JoinRequest {
    #[serde(default)]
    code: String,
    #[serde(default)]
    password: Option<String>,
}

pub(super) async fn create_handler(Json(req): Json<RoomRequest>) -> impl IntoResponse {
    let password = req.password.as_deref().map(str::trim).filter(|p| !p.is_empty());
    if password.is_none() && !crate::config::open_rooms() {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "ok": false,
                "error": "this host only allows rooms with a password (THB_OPEN_ROOMS=0)"
            })),
        );
    }
    let (code, player, token) = create_room(password);
    if let Some(fog) = req.fog {
        set_room_fog(&code, fog);
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "ok": true,
            "room": code,
            "player": player,
            "token": token,
            "host": true,
        })),
    )
}

/// Turn fog on or off for the whole room. Host token only.
pub(super) async fn fog_handler(headers: HeaderMap, Json(req): Json<FogRequest>) -> impl IntoResponse {
    let token = headers.get(TOKEN_HEADER).and_then(|v| v.to_str().ok());
    match token.and_then(|t| set_fog_for_host(t, req.fog)) {
        Some(fog) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "fog": fog })),
        )
            .into_response(),
        None => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "ok": false, "error": "host token needed" })),
        )
            .into_response(),
    }
}

pub(super) async fn join_handler(Json(req): Json<JoinRequest>) -> impl IntoResponse {
    match join_room(&req.code, req.password.as_deref()) {
        Ok((player, token)) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "ok": true,
                "room": req.code.trim().to_ascii_uppercase(),
                "player": player,
                "token": token,
                "host": false,
            })),
        )
            .into_response(),
        Err(JoinError::NoRoom) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"ok": false, "error": "no such room"})),
        )
            .into_response(),
        Err(JoinError::Closed) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"ok": false, "error": "room closed after too many wrong passwords"})),
        )
            .into_response(),
        Err(JoinError::Full) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"ok": false, "error": "room is full"})),
        )
            .into_response(),
        Err(JoinError::PasswordNeeded) => (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"ok": false, "error": "password needed", "needs_password": true})),
        )
            .into_response(),
        Err(JoinError::WrongPassword) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"ok": false, "error": "wrong password"})),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn the_host_can_turn_fog_off_for_the_room() {
        let (code, _host, host_token) = create_room(None);
        let (_p2, member_token) = join_room(&code, None).expect("open room joins");
        // On by default, for everyone.
        let host = lookup_session(&host_token).expect("host session");
        assert!(host.host && host.fog);
        assert!(lookup_session(&member_token).expect("member session").fog);
        // Only a host token may change it.
        assert_eq!(set_fog_for_host(&member_token, false), None);
        assert_eq!(set_fog_for_host(&host_token, false), Some(false));
        assert!(!lookup_session(&host_token).expect("host session").fog);
        assert!(!lookup_session(&member_token).expect("member session").fog);
        assert_eq!(set_fog_for_host(&host_token, true), Some(true));
        assert!(lookup_session(&member_token).expect("member session").fog);
        // An unknown room has no setting.
        assert_eq!(set_room_fog("ZZZZZZ", false), None);
    }

    #[test]
    fn create_and_join_round_trip() {
        let (code, host_player, host_token) = create_room(None);
        assert_eq!(code.len(), CODE_LEN);
        assert_eq!(host_player, "p1");
        assert!(!host_token.is_empty());
        let (p2, _t2) = join_room(&code, None).expect("open room joins");
        assert_eq!(p2, "p2");
        let (p3, _t3) = join_room(&code.to_lowercase(), None).expect("code is case-insensitive");
        assert_eq!(p3, "p3");
        assert_eq!(join_room("ZZZZZZ", None), Err(JoinError::NoRoom));
    }

    #[test]
    fn password_gate_and_lockout() {
        let (code, _, _) = create_room(Some("silly-sausage"));
        assert_eq!(join_room(&code, None), Err(JoinError::PasswordNeeded));
        assert_eq!(join_room(&code, Some("wrong")), Err(JoinError::WrongPassword));
        let (_p, _t) = join_room(&code, Some("silly-sausage")).expect("right password joins");
        // Lockout after MAX_FAILED_JOINS wrong tries on a fresh room.
        let (code2, _, _) = create_room(Some("pw"));
        for _ in 0..MAX_FAILED_JOINS {
            assert_eq!(join_room(&code2, Some("nope")), Err(JoinError::WrongPassword));
        }
        assert_eq!(
            join_room(&code2, Some("pw")),
            Err(JoinError::Closed),
            "room stays closed even with the right password"
        );
    }

    #[test]
    fn rewrite_overwrites_player_from_token() {
        let (_code, _host, host_token) = create_room(None);
        let forged = r#"{"cmd":"found_company","x":10,"y":10,"kind":"isp","name":"Evil","player":"local"}"#;
        // Rooms off: untouched (legacy local flow).
        assert_eq!(rewrite_command(forged, None, false).unwrap(), forged.to_string());
        // Rooms on, no token: refused.
        assert_eq!(
            rewrite_command(forged, None, true),
            Err(RewriteError::Unauthorized)
        );
        // Host token: player forced to p1.
        let out = rewrite_command(forged, Some(&host_token), true).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["player"], "p1");
        assert_eq!(v["kind"], "isp");
        // Unknown token: refused.
        assert_eq!(
            rewrite_command(forged, Some("deadbeef"), true),
            Err(RewriteError::Unauthorized)
        );
    }

    #[test]
    fn rewrite_gates_host_commands_and_god_tools() {
        let (code, _, host_token) = create_room(None);
        let (_p2, member_token) = join_room(&code, None).unwrap();
        // Member cannot turn admin tools on or add an AI company.
        assert_eq!(
            rewrite_command(r#"{"cmd":"admin_on","actor":"x"}"#, Some(&member_token), true),
            Err(RewriteError::HostOnly)
        );
        assert_eq!(
            rewrite_command(
                r#"{"cmd":"add_ai_company","x":1,"y":2,"kind":"isp","name":"A"}"#,
                Some(&member_token),
                true
            ),
            Err(RewriteError::HostOnly)
        );
        // Member cannot use a god tool (nuke) either.
        assert_eq!(
            rewrite_command(r#"{"cmd":"nuke","x":1,"y":2}"#, Some(&member_token), true),
            Err(RewriteError::HostOnly)
        );
        // Host can: actor forced to the host player id, body otherwise kept.
        let out = rewrite_command(r#"{"cmd":"admin_on","actor":"forged"}"#, Some(&host_token), true).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["actor"], "p1");
        let host_nuke = rewrite_command(r#"{"cmd":"nuke","x":1,"y":2}"#, Some(&host_token), true)
            .expect("host keeps god tools");
        assert!(host_nuke.contains("\"nuke\""));
    }

    #[test]
    fn rewrite_handles_composite_steps() {
        let (_code, _, host_token) = create_room(None);
        let body = r#"{"cmd":"composite","steps":[{"cmd":"civ_order","company":"c1","player":"evil","order":"expand"},{"cmd":"found_company","x":1,"y":2,"kind":"vendor","name":"V","player":"evil"}]}"#;
        let out = rewrite_command(body, Some(&host_token), true).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["steps"][0]["player"], "p1");
        assert_eq!(v["steps"][1]["player"], "p1");
        // A composite with a god step fails for a member.
        let (code, _, host_token2) = create_room(None);
        let (_p, member_token) = join_room(&code, None).unwrap();
        let _ = host_token2;
        let mixed = r#"{"cmd":"composite","steps":[{"cmd":"nuke","x":1,"y":2}]}"#;
        assert_eq!(
            rewrite_command(mixed, Some(&member_token), true),
            Err(RewriteError::HostOnly)
        );
    }
}
