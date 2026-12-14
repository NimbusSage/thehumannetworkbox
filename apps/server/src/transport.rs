use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use serde::Serialize;

const TRANSPORT_SAMPLE_WINDOW: usize = 512;

pub type FrameClock = Arc<AtomicU64>;
pub type SharedTransportStats = Arc<TransportStats>;

#[derive(Default)]
pub struct TransportWindow {
    samples: std::collections::VecDeque<u64>,
}

impl TransportWindow {
    pub(crate) fn push(&mut self, value: u64) {
        if self.samples.len() >= TRANSPORT_SAMPLE_WINDOW {
            self.samples.pop_front();
        }
        self.samples.push_back(value);
    }

    pub(crate) fn avg(&self) -> u64 {
        if self.samples.is_empty() {
            return 0;
        }
        self.samples.iter().copied().sum::<u64>() / self.samples.len() as u64
    }

    pub(crate) fn p95(&self) -> u64 {
        if self.samples.is_empty() {
            return 0;
        }
        let mut sorted = self.samples.iter().copied().collect::<Vec<_>>();
        sorted.sort_unstable();
        let idx = ((sorted.len() * 95).div_ceil(100)).saturating_sub(1);
        sorted[idx]
    }
}

#[derive(Default)]
pub struct TransportStats {
    generated_frames: AtomicU64,
    sent_frames: AtomicU64,
    lagged_frames: AtomicU64,
    dropped_frames: AtomicU64,
    resync_frames: AtomicU64,
    /// Frames the encoder refused. The broadcaster skips them instead of
    /// pushing a zero-byte message every client would fail to decode.
    encode_failures: AtomicU64,
    overrun_cycles: AtomicU64,
    sim_overrun_ticks: AtomicU64,
    // Rolling 24h egress accounting (bytes actually pushed to clients,
    // i.e. frame_len * receiver_count). Drives the budget-aware adaptive
    // broadcast cadence so a traffic spike can't run up the AWS bill.
    day_sent_bytes: AtomicU64,
    day_start_ms: AtomicU64,
    payload_bytes: std::sync::Mutex<TransportWindow>,
    full_bytes: std::sync::Mutex<TransportWindow>,
    delta_bytes: std::sync::Mutex<TransportWindow>,
    frame_gen_ms: std::sync::Mutex<TransportWindow>,
    sim_tick_ms: std::sync::Mutex<TransportWindow>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FrameKind {
    Full,
    Delta,
}

#[derive(Serialize)]
pub struct TransportStatsSnapshot {
    pub generated_frames: u64,
    pub sent_frames: u64,
    pub lagged_frames: u64,
    pub dropped_frames: u64,
    pub resync_frames: u64,
    pub encode_failures: u64,
    pub overrun_cycles: u64,
    pub sim_overrun_ticks: u64,
    pub avg_payload_bytes: u64,
    pub p95_payload_bytes: u64,
    pub avg_full_bytes: u64,
    pub p95_full_bytes: u64,
    pub avg_delta_bytes: u64,
    pub p95_delta_bytes: u64,
    pub avg_frame_generation_ms: u64,
    pub p95_frame_generation_ms: u64,
    pub avg_sim_tick_ms: u64,
    pub p95_sim_tick_ms: u64,
    pub day_sent_bytes: u64,
}

impl TransportStats {
    pub fn record_generated(&self, payload_bytes: usize, frame_gen_ms: u64) {
        self.record_generated_kind(payload_bytes, frame_gen_ms, None);
    }

    pub fn record_generated_kind(&self, payload_bytes: usize, frame_gen_ms: u64, kind: Option<FrameKind>) {
        self.generated_frames.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut w) = self.payload_bytes.lock() {
            w.push(payload_bytes as u64);
        }
        match kind {
            Some(FrameKind::Full) => {
                if let Ok(mut w) = self.full_bytes.lock() {
                    w.push(payload_bytes as u64);
                }
            }
            Some(FrameKind::Delta) => {
                if let Ok(mut w) = self.delta_bytes.lock() {
                    w.push(payload_bytes as u64);
                }
            }
            None => {}
        }
        if let Ok(mut w) = self.frame_gen_ms.lock() {
            w.push(frame_gen_ms);
        }
    }

    pub fn record_sent(&self) {
        self.sent_frames.fetch_add(1, Ordering::Relaxed);
    }

    /// Accumulate bytes pushed to clients this broadcast cycle into a
    /// rolling 24h window. Only the broadcaster task calls this, so the
    /// load/store sequence has no contention. Returns nothing; read the
    /// running total with `day_sent_bytes`.
    pub fn record_egress(&self, bytes: u64, now_ms: u64) {
        const DAY_MS: u64 = 24 * 60 * 60 * 1000;
        let start = self.day_start_ms.load(Ordering::Relaxed);
        if start == 0 || now_ms.saturating_sub(start) >= DAY_MS {
            self.day_start_ms.store(now_ms, Ordering::Relaxed);
            self.day_sent_bytes.store(bytes, Ordering::Relaxed);
        } else {
            self.day_sent_bytes.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    pub fn day_sent_bytes(&self) -> u64 {
        self.day_sent_bytes.load(Ordering::Relaxed)
    }

    pub fn record_lagged(&self, dropped: u64) {
        self.lagged_frames.fetch_add(1, Ordering::Relaxed);
        self.dropped_frames.fetch_add(dropped, Ordering::Relaxed);
    }

    pub fn record_resync(&self) {
        self.resync_frames.fetch_add(1, Ordering::Relaxed);
    }

    /// One frame the encoder could not produce. The frame is dropped, not
    /// broadcast: an empty binary message is not a frame every client can
    /// decode, and sending it looked like a successful broadcast.
    pub fn record_encode_failure(&self) {
        self.encode_failures.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_broadcaster_overrun(&self) {
        self.overrun_cycles.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_sim_tick(&self, sim_tick_ms: u64, budget_ms: u64) {
        if let Ok(mut w) = self.sim_tick_ms.lock() {
            w.push(sim_tick_ms);
        }
        if sim_tick_ms > budget_ms {
            self.sim_overrun_ticks.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn snapshot(&self) -> TransportStatsSnapshot {
        let (avg_bytes, p95_bytes) = self
            .payload_bytes
            .lock()
            .map(|w| (w.avg(), w.p95()))
            .unwrap_or((0, 0));
        let (avg_full, p95_full) = self
            .full_bytes
            .lock()
            .map(|w| (w.avg(), w.p95()))
            .unwrap_or((0, 0));
        let (avg_delta, p95_delta) = self
            .delta_bytes
            .lock()
            .map(|w| (w.avg(), w.p95()))
            .unwrap_or((0, 0));
        let (avg_ms, p95_ms) = self
            .frame_gen_ms
            .lock()
            .map(|w| (w.avg(), w.p95()))
            .unwrap_or((0, 0));
        let (avg_sim, p95_sim) = self
            .sim_tick_ms
            .lock()
            .map(|w| (w.avg(), w.p95()))
            .unwrap_or((0, 0));
        TransportStatsSnapshot {
            overrun_cycles: self.overrun_cycles.load(Ordering::Relaxed),
            sim_overrun_ticks: self.sim_overrun_ticks.load(Ordering::Relaxed),
            avg_sim_tick_ms: avg_sim,
            p95_sim_tick_ms: p95_sim,
            generated_frames: self.generated_frames.load(Ordering::Relaxed),
            sent_frames: self.sent_frames.load(Ordering::Relaxed),
            lagged_frames: self.lagged_frames.load(Ordering::Relaxed),
            dropped_frames: self.dropped_frames.load(Ordering::Relaxed),
            resync_frames: self.resync_frames.load(Ordering::Relaxed),
            encode_failures: self.encode_failures.load(Ordering::Relaxed),
            avg_payload_bytes: avg_bytes,
            p95_payload_bytes: p95_bytes,
            avg_full_bytes: avg_full,
            p95_full_bytes: p95_full,
            avg_delta_bytes: avg_delta,
            p95_delta_bytes: p95_delta,
            avg_frame_generation_ms: avg_ms,
            p95_frame_generation_ms: p95_ms,
            day_sent_bytes: self.day_sent_bytes.load(Ordering::Relaxed),
        }
    }
}

pub fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn next_frame_id(frame_clock: &AtomicU64) -> u64 {
    frame_clock.fetch_add(1, Ordering::Relaxed) + 1
}

/// Encode a frame for the wire: a leading codec tag byte, then either the raw
/// msgpack or its gzip. `None` only when the payload cannot be encoded at all
/// — the caller must drop that frame rather than broadcast an empty message
/// that every client fails to decode.
pub fn encode_frame(
    payload: impl Into<crate::sim::serialize::FramePayload>,
    frame_id: u64,
    server_sent_at_ms: u64,
    frame_kind: &str,
) -> Option<Vec<u8>> {
    let mut payload: crate::sim::serialize::FramePayload = payload.into();
    payload.insert("frame_id", serde_json::json!(frame_id));
    payload.insert("server_sent_at_ms", serde_json::json!(server_sent_at_ms));
    payload.insert("frame_kind", serde_json::json!(frame_kind));
    let raw = match crate::sim::serialize::frame_codec::encode(&payload) {
        Ok(v) => v,
        Err(error) => {
            // The counter alone says a frame vanished; the error says why.
            tracing::error!(target: "transport", "frame encode failed: {error}");
            return None;
        }
    };
    if raw.len() < 2048 {
        let mut out = Vec::with_capacity(raw.len() + 1);
        out.push(0u8);
        out.extend_from_slice(&raw);
        return Some(out);
    }
    use flate2::write::GzEncoder;
    use std::io::Write;
    let mut encoder = GzEncoder::new(Vec::with_capacity(raw.len() / 2), flate2::Compression::fast());
    if encoder.write_all(&raw).is_err() {
        let mut out = Vec::with_capacity(raw.len() + 1);
        out.push(0u8);
        out.extend_from_slice(&raw);
        return Some(out);
    }
    let gz = match encoder.finish() {
        Ok(v) => v,
        Err(_) => {
            let mut out = Vec::with_capacity(raw.len() + 1);
            out.push(0u8);
            out.extend_from_slice(&raw);
            return Some(out);
        }
    };
    if gz.len() + 1 >= raw.len() {
        let mut out = Vec::with_capacity(raw.len() + 1);
        out.push(0u8);
        out.extend_from_slice(&raw);
        return Some(out);
    }
    let mut out = Vec::with_capacity(gz.len() + 1);
    out.push(1u8);
    out.extend_from_slice(&gz);
    Some(out)
}

/// Filter one encoded room frame for one player.
/// Rooms off, host tokens, and undecodable bytes pass through
/// unchanged. For a member token the `seen` and `explored`
/// lists inside `network_companies` keep only circles whose
/// `company_id` belongs to that player. The frame is decoded as a
/// generic MessagePack value (not JSON): real frames carry byte
/// arrays, which a JSON value cannot hold, and the old JSON
/// round trip silently returned the full frame for every real
/// frame. The wire tag stays: raw (0) or gzip (1). Frame
/// metadata is kept as in the input. A missing player company
/// gives empty lists. The helper touches those two lists, and zeroes
/// the terrain outside the player's sight (see `redact_terrain`).
pub fn filter_frame_for_player(encoded: &[u8], player: &str, is_host: bool, rooms_on: bool) -> Vec<u8> {
    if !rooms_on || is_host || encoded.is_empty() {
        return encoded.to_vec();
    }
    let raw: Vec<u8> = match encoded[0] {
        0 => encoded[1..].to_vec(),
        1 => {
            use flate2::read::GzDecoder;
            use std::io::Read;
            let mut decoder = GzDecoder::new(&encoded[1..]);
            let mut buf = Vec::new();
            if decoder.read_to_end(&mut buf).is_err() {
                return encoded.to_vec();
            }
            buf
        }
        _ => return encoded.to_vec(),
    };
    let mut rd = &raw[..];
    let value = match rmpv::decode::read_value(&mut rd) {
        Ok(v) => v,
        Err(_) => return encoded.to_vec(),
    };
    let rmpv::Value::Map(mut top) = value else {
        return encoded.to_vec();
    };
    // What this player may know: the sight circles and lineages of their own
    // companies. Read them before the lists are cut down.
    let sight;
    {
        let Some(rmpv::Value::Map(net)) = map_get_mut(&mut top, "network_companies") else {
            return encoded.to_vec();
        };
        let mine: Vec<String> = map_get(net, "companies")
            .and_then(rmpv::Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|c| {
                        let m = c.as_map()?;
                        let owner = map_get(m, "owner")?.as_str()?;
                        if owner != player {
                            return None;
                        }
                        map_get(m, "id")?.as_str().map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        // Allies, trade partners and merged networks share one map: their
        // circles count as the player's for sight and terrain.
        let sight_ids = shared_sight_ids(net, &mine);
        let own = map_get(net, "companies")
            .and_then(rmpv::Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|c| {
                        let m = c.as_map()?;
                        let id = map_get(m, "id")?.as_str()?;
                        if !mine.iter().any(|x| x == id) {
                            return None;
                        }
                        map_get(m, "lineage")?.as_str().map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let read_circles = |key: &str| -> Vec<(f64, f64, f64)> {
            let mut out = Vec::new();
            if let Some(list) = map_get(net, key).and_then(rmpv::Value::as_array) {
                for c in list {
                    let Some(m) = c.as_map() else { continue };
                    let Some(id) = map_get(m, "company_id").and_then(rmpv::Value::as_str) else {
                        continue;
                    };
                    if !sight_ids.iter().any(|x| x == id) {
                        continue;
                    }
                    if let (Some(x), Some(y), Some(r)) =
                        (num(map_get(m, "x")), num(map_get(m, "y")), num(map_get(m, "r")))
                    {
                        out.push((x, y, r));
                    }
                }
            }
            out
        };
        let circles = read_circles("seen");
        let explored = read_circles("explored");
        sight = Sight {
            circles,
            explored,
            own,
        };
        for key in ["seen", "explored"] {
            let Some(rmpv::Value::Array(list)) = map_get_mut(net, key) else {
                continue;
            };
            list.retain(|c| {
                c.as_map()
                    .and_then(|m| map_get(m, "company_id"))
                    .and_then(rmpv::Value::as_str)
                    .is_some_and(|id| sight_ids.iter().any(|m| m == id))
            });
        }
    }
    // Entity fog: hide what this player cannot see.
    if !sight.circles.is_empty() {
        hide_unseen(&mut top, &sight);
    }
    // Terrain fog: ground outside their sight is sent empty, so a member
    // cannot read the whole map off the wire.
    redact_terrain(&mut top, &sight);
    let mut encoded_again = Vec::new();
    if rmpv::encode::write_value(&mut encoded_again, &rmpv::Value::Map(top)).is_err() {
        return encoded.to_vec();
    }
    if encoded_again.len() < 2048 {
        let mut out = Vec::with_capacity(encoded_again.len() + 1);
        out.push(0u8);
        out.extend_from_slice(&encoded_again);
        return out;
    }
    use flate2::write::GzEncoder;
    use std::io::Write;
    let mut encoder = GzEncoder::new(
        Vec::with_capacity(encoded_again.len() / 2),
        flate2::Compression::fast(),
    );
    if encoder.write_all(&encoded_again).is_err() {
        let mut out = Vec::with_capacity(encoded_again.len() + 1);
        out.push(0u8);
        out.extend_from_slice(&encoded_again);
        return out;
    }
    let gz = match encoder.finish() {
        Ok(v) => v,
        Err(_) => {
            let mut out = Vec::with_capacity(encoded_again.len() + 1);
            out.push(0u8);
            out.extend_from_slice(&encoded_again);
            return out;
        }
    };
    if gz.len() + 1 >= encoded_again.len() {
        let mut out = Vec::with_capacity(encoded_again.len() + 1);
        out.push(0u8);
        out.extend_from_slice(&encoded_again);
        return out;
    }
    let mut out = Vec::with_capacity(gz.len() + 1);
    out.push(1u8);
    out.extend_from_slice(&gz);
    out
}

/// One player's knowledge for entity fog: where their network reaches, and
/// which lineages are theirs.
struct Sight {
    /// Where their network reaches right now (the `seen` circles).
    circles: Vec<(f64, f64, f64)>,
    /// Ground they have ever seen (the `explored` circles): remembered map.
    explored: Vec<(f64, f64, f64)>,
    own: Vec<String>,
}

impl Sight {
    fn sees(&self, x: f64, y: f64) -> bool {
        self.circles.iter().any(|(cx, cy, r)| {
            let dx = x - cx;
            let dy = y - cy;
            dx * dx + dy * dy <= r * r
        })
    }

    fn owns(&self, lineage: &str) -> bool {
        self.own.iter().any(|l| l == lineage)
    }
}

/// Relations that share one map: allies, trade partners and merged networks
/// help each other see. Keep in step with the web `sharedSightCompanyIds`.
const SHARED_SIGHT: &[&str] = &["ally", "trade_pact", "merge"];

/// The player's companies plus every company tied to one of them by a
/// friendly relation. Read from the frame's `relations` list.
fn shared_sight_ids(net: &[(rmpv::Value, rmpv::Value)], mine: &[String]) -> Vec<String> {
    let mut ids = mine.to_vec();
    let Some(relations) = map_get(net, "relations").and_then(rmpv::Value::as_array) else {
        return ids;
    };
    let mut add = |id: &str| {
        if !ids.iter().any(|x| x == id) {
            ids.push(id.to_string());
        }
    };
    for rel in relations {
        let Some(m) = rel.as_map() else { continue };
        let Some(kind) = map_get(m, "relation").and_then(rmpv::Value::as_str) else {
            continue;
        };
        if !SHARED_SIGHT.contains(&kind) {
            continue;
        }
        let a = map_get(m, "a").and_then(rmpv::Value::as_str);
        let b = map_get(m, "b").and_then(rmpv::Value::as_str);
        for (one, other) in [(a, b), (b, a)] {
            if let (Some(one), Some(other)) = (one, other) {
                if mine.iter().any(|x| x == one) {
                    add(other);
                }
            }
        }
    }
    ids
}

fn num(v: Option<&rmpv::Value>) -> Option<f64> {
    let v = v?;
    v.as_f64()
        .or_else(|| v.as_i64().map(|n| n as f64))
        .or_else(|| v.as_u64().map(|n| n as f64))
}

/// Hides entities outside a player's sight. A player always knows their own
/// lineage, wherever it walks. Entries with no readable position stay: better
/// to show an odd record than to silently drop world state.
fn hide_unseen(top: &mut Vec<(rmpv::Value, rmpv::Value)>, sight: &Sight) {
    const XY: &[&str] = &[
        "organisms",
        "animals",
        "farms",
        "vehicles",
        "carcasses",
        "prayers",
        "festivals",
        "buildings",
    ];
    for key in XY {
        let Some(rmpv::Value::Array(list)) = map_get_mut(top, key) else {
            continue;
        };
        list.retain(|e| {
            let Some(m) = e.as_map() else { return true };
            if owned(m, sight) {
                return true;
            }
            match (num(map_get(m, "x")), num(map_get(m, "y"))) {
                (Some(x), Some(y)) => sight.sees(x, y),
                _ => true,
            }
        });
    }
    for key in ["towns", "settlements", "ruins"] {
        let Some(rmpv::Value::Array(list)) = map_get_mut(top, key) else {
            continue;
        };
        list.retain(|e| {
            let Some(m) = e.as_map() else { return true };
            if owned(m, sight) {
                return true;
            }
            let Some(center) = map_get(m, "center").and_then(rmpv::Value::as_array) else {
                return true;
            };
            match (num(center.first()), num(center.get(1))) {
                (Some(x), Some(y)) => sight.sees(x, y),
                _ => true,
            }
        });
    }
    // The hot organism delta: parallel arrays plus sparse (index, value) pairs.
    if let Some(rmpv::Value::Map(soa)) = map_get_mut(top, "organisms_hot") {
        filter_hot(soa, sight);
    }
}

/// Terrain fog: zeroes the map's tile, biome and depth bytes outside
/// everything the player has seen or explored. The grid keeps its size, so
/// the client still lays its fog over the whole map; it just has nothing
/// to reveal under it. Ground the player has seen stays, which is why this
/// uses the explored circles as well as the current sight.
fn redact_terrain(top: &mut Vec<(rmpv::Value, rmpv::Value)>, sight: &Sight) {
    if sight.circles.is_empty() && sight.explored.is_empty() {
        return;
    }
    let Some(rmpv::Value::Map(grid)) = map_get_mut(top, "grid") else {
        return;
    };
    let width = num(map_get(grid.as_slice(), "width")).unwrap_or(0.0) as i64;
    let height = num(map_get(grid.as_slice(), "height")).unwrap_or(0.0) as i64;
    if width <= 0 || height <= 0 {
        return;
    }
    let ox = num(map_get(grid.as_slice(), "origin_x")).unwrap_or(0.0);
    let oy = num(map_get(grid.as_slice(), "origin_y")).unwrap_or(0.0);
    let (w, h) = (width as usize, height as usize);
    let mut keep = vec![false; w * h];
    for (cx, cy, r) in sight.circles.iter().chain(&sight.explored) {
        let lx = cx - ox;
        let ly = cy - oy;
        let x0 = ((lx - r).floor() as i64).max(0);
        let x1 = ((lx + r).ceil() as i64).min(width - 1);
        let y0 = ((ly - r).floor() as i64).max(0);
        let y1 = ((ly + r).ceil() as i64).min(height - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f64 - lx;
                let dy = y as f64 - ly;
                if dx * dx + dy * dy <= r * r {
                    keep[y as usize * w + x as usize] = true;
                }
            }
        }
    }
    // The flat byte layers of the map's identity. A layer of the wrong size
    // is left alone rather than half-redacted.
    for key in ["tiles", "biomes", "depth_map"] {
        let Some(rmpv::Value::Binary(bytes)) = map_get_mut(grid, key) else {
            continue;
        };
        if bytes.len() != w * h {
            continue;
        }
        for (i, b) in bytes.iter_mut().enumerate() {
            if !keep[i] {
                *b = 0;
            }
        }
    }
}

fn owned(entity: &[(rmpv::Value, rmpv::Value)], sight: &Sight) -> bool {    ["lineage_id", "owner"]
        .iter()
        .filter_map(|key| map_get(entity, key))
        .filter_map(rmpv::Value::as_str)
        .any(|lineage| sight.owns(lineage))
}

fn filter_hot(soa: &mut Vec<(rmpv::Value, rmpv::Value)>, sight: &Sight) {
    const PARALLEL: &[&str] = &[
        "ids",
        "xs",
        "ys",
        "vxs",
        "vys",
        "energies",
        "healths",
        "hydrations",
        "fear_levels",
        "infections",
        "pregnants",
        "carryings",
        "carrying_types",
        "target_xs",
        "target_ys",
    ];
    const SPARSE: &[&str] = &["attracted_tos", "partner_ids", "thoughts"];
    let n = map_get(soa, "ids")
        .and_then(rmpv::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    if n == 0 {
        return;
    }
    let xs = map_get(soa, "xs").and_then(rmpv::Value::as_array).cloned().unwrap_or_default();
    let ys = map_get(soa, "ys").and_then(rmpv::Value::as_array).cloned().unwrap_or_default();
    // xs and ys are quantised to tenths of a tile (q_pos).
    let keep: Vec<bool> = (0..n)
        .map(|i| match (num(xs.get(i)), num(ys.get(i))) {
            (Some(x), Some(y)) => sight.sees(x / 10.0, y / 10.0),
            _ => true,
        })
        .collect();
    if keep.iter().all(|k| *k) {
        return;
    }
    let mut remap = vec![usize::MAX; n];
    let mut next = 0usize;
    for (i, kept) in keep.iter().enumerate() {
        if *kept {
            remap[i] = next;
            next += 1;
        }
    }
    for key in PARALLEL {
        let Some(rmpv::Value::Array(a)) = map_get_mut(soa, key) else {
            continue;
        };
        if a.len() != n {
            continue;
        }
        let kept: Vec<rmpv::Value> = a
            .iter()
            .enumerate()
            .filter(|(i, _)| keep[*i])
            .map(|(_, v)| v.clone())
            .collect();
        *a = kept;
    }
    for key in SPARSE {
        let Some(rmpv::Value::Array(a)) = map_get_mut(soa, key) else {
            continue;
        };
        a.retain_mut(|pair| {
            let rmpv::Value::Array(p) = pair else { return true };
            let Some(idx) = p.first().and_then(rmpv::Value::as_u64).map(|i| i as usize) else {
                return true;
            };
            if idx >= n || !keep[idx] {
                return false;
            }
            p[0] = rmpv::Value::from(remap[idx] as u64);
            true
        });
    }
}

fn map_get<'a>(map: &'a [(rmpv::Value, rmpv::Value)], key: &str) -> Option<&'a rmpv::Value> {
    map.iter().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v)
}

fn map_get_mut<'a>(map: &'a mut Vec<(rmpv::Value, rmpv::Value)>, key: &str) -> Option<&'a mut rmpv::Value> {
    map.iter_mut()
        .find(|(k, _)| k.as_str() == Some(key))
        .map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_for_test(encoded: &[u8]) -> serde_json::Value {
        assert!(!encoded.is_empty(), "encoded payload was empty");
        match encoded[0] {
            0 => rmp_serde::from_slice(&encoded[1..]).expect("msgpack decode"),
            1 => {
                use flate2::read::GzDecoder;
                use std::io::Read;
                let mut decoder = GzDecoder::new(&encoded[1..]);
                let mut buf = Vec::new();
                decoder.read_to_end(&mut buf).expect("gunzip decode");
                rmp_serde::from_slice(&buf).expect("msgpack after gunzip")
            }
            other => panic!("unknown wire codec tag {}", other),
        }
    }

    #[test]
    fn encode_frame_adds_transport_metadata() {
        let payload = serde_json::json!({ "tick": 12, "organisms": [], "animals": [] });
        let encoded = encode_frame(payload, 77, 123_456, "delta").expect("delta frame encodes");
        let decoded = decode_for_test(&encoded);

        assert_eq!(decoded["frame_id"], 77);
        assert_eq!(decoded["server_sent_at_ms"], 123_456);
        assert_eq!(decoded["frame_kind"], "delta");
    }

    fn net_frame() -> Vec<u8> {
        let payload = serde_json::json!({
            "tick": 1200,
            "network_companies": {
                "companies": [
                    { "id": "c1", "owner": "p1" },
                    { "id": "c2", "owner": "p2" }
                ],
                "seen": [
                    { "company_id": "c1", "x": 1, "y": 2, "r": 60 },
                    { "company_id": "c2", "x": 3, "y": 4, "r": 30 }
                ],
                "explored": [
                    { "company_id": "c1", "x": 5, "y": 6, "r": 60 },
                    { "company_id": "c2", "x": 7, "y": 8, "r": 30 }
                ]
            }
        });
        encode_frame(payload, 9, 111, "full").expect("frame encodes")
    }

    #[test]
    fn filter_keeps_only_own_circles_for_a_member() {
        let frame = net_frame();
        let out = filter_frame_for_player(&frame, "p2", false, true);
        let decoded = decode_for_test(&out);
        let seen = decoded["network_companies"]["seen"].as_array().unwrap();
        let explored = decoded["network_companies"]["explored"].as_array().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0]["company_id"], "c2");
        assert_eq!(explored.len(), 1);
        assert_eq!(explored[0]["company_id"], "c2");
        assert_eq!(decoded["tick"], 1200);
        assert_eq!(decoded["frame_kind"], "full");
    }

    /// The regression that made the room filter a no-op: a real frame
    /// carries byte arrays, so a decode through serde_json::Value fails
    /// and the old code returned the frame unchanged. This frame has a
    /// binary field and must still be filtered.
    #[test]
    fn filter_works_on_a_frame_with_byte_arrays() {
        use rmpv::Value;
        let company = |id: &str, owner: &str| {
            Value::Map(vec![
                (Value::from("id"), Value::from(id)),
                (Value::from("owner"), Value::from(owner)),
            ])
        };
        let circle = |company: &str, x: u64| {
            Value::Map(vec![
                (Value::from("company_id"), Value::from(company)),
                (Value::from("x"), Value::from(x)),
            ])
        };
        let payload = Value::Map(vec![
            (Value::from("tick"), Value::from(1200)),
            (
                Value::from("grid"),
                Value::Map(vec![(Value::from("tiles"), Value::Binary(vec![1, 2, 3, 4]))]),
            ),
            (
                Value::from("network_companies"),
                Value::Map(vec![
                    (
                        Value::from("companies"),
                        Value::Array(vec![company("c1", "p1"), company("c2", "p2")]),
                    ),
                    (
                        Value::from("seen"),
                        Value::Array(vec![circle("c1", 1), circle("c2", 2)]),
                    ),
                    (Value::from("explored"), Value::Array(vec![circle("c1", 3)])),
                ]),
            ),
        ]);
        let mut raw = Vec::new();
        rmpv::encode::write_value(&mut raw, &payload).unwrap();
        let mut frame = vec![0u8];
        frame.extend_from_slice(&raw);

        let out = filter_frame_for_player(&frame, "p2", false, true);
        let decoded = rmpv::decode::read_value(&mut &out[1..]).expect("filtered frame decodes");
        let rmpv::Value::Map(top) = decoded else {
            panic!("frame map")
        };
        let Some(rmpv::Value::Map(net)) = map_get(&top, "network_companies") else {
            panic!("network_companies")
        };
        let seen = map_get(net, "seen").and_then(rmpv::Value::as_array).unwrap();
        let explored = map_get(net, "explored").and_then(rmpv::Value::as_array).unwrap();
        assert_eq!(seen.len(), 1, "only p2's circle survives");
        assert_eq!(explored.len(), 0, "p2 has no remembered ground here");
        let grid = map_get(&top, "grid").unwrap();
        assert!(
            grid.as_map().unwrap().iter().any(|(k, v)| {
                k.as_str() == Some("tiles") && matches!(v, rmpv::Value::Binary(b) if b == &[1, 2, 3, 4])
            }),
            "binary fields are preserved"
        );
    }


    /// Entity fog: what a player cannot see is not sent. Own lineage is
    /// always known; terrain and world-wide records stay.
    #[test]
    fn filter_hides_entities_outside_the_players_sight() {
        use rmpv::Value;
        let site = |id: &str, owner: &str, lineage: &str, x: u64, y: u64| {
            Value::Map(vec![
                (Value::from("id"), Value::from(id)),
                (Value::from("owner"), Value::from(owner)),
                (Value::from("lineage"), Value::from(lineage)),
                (Value::from("x"), Value::from(x)),
                (Value::from("y"), Value::from(y)),
            ])
        };
        let circle = |company: &str, x: u64, y: u64, r: u64| {
            Value::Map(vec![
                (Value::from("company_id"), Value::from(company)),
                (Value::from("x"), Value::from(x)),
                (Value::from("y"), Value::from(y)),
                (Value::from("r"), Value::from(r)),
            ])
        };
        let org = |id: &str, lineage: &str, x: u64, y: u64| {
            Value::Map(vec![
                (Value::from("id"), Value::from(id)),
                (Value::from("lineage_id"), Value::from(lineage)),
                (Value::from("x"), Value::from(x)),
                (Value::from("y"), Value::from(y)),
            ])
        };
        let town = |id: u64, lineage: &str, x: u64, y: u64| {
            Value::Map(vec![
                (Value::from("id"), Value::from(id)),
                (Value::from("lineage_id"), Value::from(lineage)),
                (Value::from("center"), Value::Array(vec![Value::from(x), Value::from(y)])),
            ])
        };
        let point = |x: u64, y: u64| {
            Value::Map(vec![(Value::from("x"), Value::from(x)), (Value::from("y"), Value::from(y))])
        };
        let building = |owner: &str, x: u64, y: u64| {
            Value::Map(vec![
                (Value::from("owner"), Value::from(owner)),
                (Value::from("x"), Value::from(x)),
                (Value::from("y"), Value::from(y)),
            ])
        };
        let payload = Value::Map(vec![
            (Value::from("tick"), Value::from(10)),
            (
                Value::from("network_companies"),
                Value::Map(vec![
                    (
                        Value::from("companies"),
                        Value::Array(vec![
                            site("c1", "p1", "L1", 10, 10),
                            site("c2", "p2", "L2", 100, 100),
                        ]),
                    ),
                    (
                        Value::from("seen"),
                        Value::Array(vec![circle("c1", 10, 10, 5), circle("c2", 100, 100, 5)]),
                    ),
                    (Value::from("explored"), Value::Array(vec![])),
                ]),
            ),
            (
                Value::from("organisms"),
                Value::Array(vec![
                    org("o1", "L1", 12, 12),
                    org("o2", "L2", 102, 102),
                    org("o3", "L2", 300, 300),
                    org("o4", "L9", 300, 301),
                ]),
            ),
            (
                Value::from("towns"),
                Value::Array(vec![town(1, "L1", 12, 12), town(2, "L2", 102, 102), town(3, "L9", 500, 500)]),
            ),
            (
                Value::from("animals"),
                Value::Array(vec![point(11, 11), point(101, 101), point(900, 900)]),
            ),
            (
                Value::from("buildings"),
                Value::Array(vec![building("L1", 12, 12), building("L9", 800, 800)]),
            ),
            (
                Value::from("organisms_hot"),
                Value::Map(vec![
                    (Value::from("ids"), Value::Array(vec![Value::from("o1"), Value::from("o2"), Value::from("o3")])),
                    (Value::from("xs"), Value::Array(vec![Value::from(120), Value::from(1020), Value::from(3000)])),
                    (Value::from("ys"), Value::Array(vec![Value::from(120), Value::from(1020), Value::from(3000)])),
                    (Value::from("energies"), Value::Array(vec![Value::from(1), Value::from(2), Value::from(3)])),
                    (
                        Value::from("thoughts"),
                        Value::Array(vec![
                            Value::Array(vec![Value::from(1), Value::from("near")]),
                            Value::Array(vec![Value::from(2), Value::from("far")]),
                        ]),
                    ),
                ]),
            ),
        ]);
        let mut raw = Vec::new();
        rmpv::encode::write_value(&mut raw, &payload).unwrap();
        let mut frame = vec![0u8];
        frame.extend_from_slice(&raw);

        let out = filter_frame_for_player(&frame, "p2", false, true);
        let decoded = rmpv::decode::read_value(&mut &out[1..]).expect("filtered frame decodes");
        let rmpv::Value::Map(top) = decoded else { panic!("frame map") };
        let ids = |key: &str| -> Vec<String> {
            map_get(&top, key)
                .and_then(rmpv::Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(|e| e.as_map().and_then(|m| map_get(m, "id")).and_then(rmpv::Value::as_str).map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        // Sight lists: only the player's own company.
        let net = map_get(&top, "network_companies").unwrap().as_map().unwrap();
        let seen = map_get(net, "seen").unwrap().as_array().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].as_map().unwrap().first().unwrap().1.as_str(), Some("c2"));
        // Entities: in sight or your own lineage; never a stranger outside.
        assert_eq!(ids("organisms"), vec!["o2", "o3"]);
        let towns = map_get(&top, "towns").and_then(rmpv::Value::as_array).unwrap();
        assert_eq!(towns.len(), 1, "only the town in sight or of your lineage");
        assert_eq!(
            towns[0].as_map().and_then(|m| map_get(m, "id")).and_then(rmpv::Value::as_u64),
            Some(2)
        );
        let animals = map_get(&top, "animals").and_then(rmpv::Value::as_array).unwrap();
        assert_eq!(animals.len(), 1, "only the animal at 101,101 is seen");
        assert_eq!(
            animals[0].as_map().and_then(|m| map_get(m, "x")).and_then(rmpv::Value::as_u64),
            Some(101)
        );
        assert_eq!(
            map_get(&top, "buildings").and_then(rmpv::Value::as_array).map(Vec::len),
            Some(0),
            "no building of p2, none in sight"
        );
        // The hot delta keeps only the in-sight organism, remapping sparse rows.
        let soa = map_get(&top, "organisms_hot").unwrap().as_map().unwrap();
        assert_eq!(map_get(soa, "ids").unwrap().as_array().unwrap().len(), 1);
        assert_eq!(map_get(soa, "xs").unwrap().as_array().unwrap()[0].as_u64(), Some(1020));
        assert_eq!(map_get(soa, "energies").unwrap().as_array().unwrap()[0].as_u64(), Some(2));
        let thoughts = map_get(soa, "thoughts").unwrap().as_array().unwrap();
        assert_eq!(thoughts.len(), 1, "the far thought is dropped");
        assert_eq!(thoughts[0].as_array().unwrap()[0].as_u64(), Some(0), "index remapped");
    }

    /// Terrain fog: ground outside the player's sight is sent empty, and
    /// the grid keeps its size so the client still lays out the map.
    #[test]
    fn filter_zeroes_terrain_outside_the_players_sight() {
        use rmpv::Value;
        let circle = |company: &str, x: u64, y: u64, r: u64| {
            Value::Map(vec![
                (Value::from("company_id"), Value::from(company)),
                (Value::from("x"), Value::from(x)),
                (Value::from("y"), Value::from(y)),
                (Value::from("r"), Value::from(r)),
            ])
        };
        let tiles: Vec<u8> = (1..=16).collect();
        let biomes: Vec<u8> = (0..16).map(|i| i as u8 % 10).collect();
        let frame = |seen: Vec<Value>, explored: Vec<Value>| {
            let payload = Value::Map(vec![
                (Value::from("tick"), Value::from(5)),
                (
                    Value::from("network_companies"),
                    Value::Map(vec![
                        (
                            Value::from("companies"),
                            Value::Array(vec![Value::Map(vec![
                                (Value::from("id"), Value::from("c1")),
                                (Value::from("owner"), Value::from("p1")),
                            ])]),
                        ),
                        (Value::from("seen"), Value::Array(seen)),
                        (Value::from("explored"), Value::Array(explored)),
                    ]),
                ),
                (
                    Value::from("grid"),
                    Value::Map(vec![
                        (Value::from("width"), Value::from(4)),
                        (Value::from("height"), Value::from(4)),
                        (Value::from("origin_x"), Value::from(0)),
                        (Value::from("origin_y"), Value::from(0)),
                        (Value::from("tiles"), Value::Binary(tiles.clone())),
                        (Value::from("biomes"), Value::Binary(biomes.clone())),
                    ]),
                ),
            ]);
            let mut raw = Vec::new();
            rmpv::encode::write_value(&mut raw, &payload).unwrap();
            let mut frame = vec![0u8];
            frame.extend_from_slice(&raw);
            let out = filter_frame_for_player(&frame, "p1", false, true);
            let Value::Map(top) = rmpv::decode::read_value(&mut &out[1..]).unwrap() else {
                panic!("frame map")
            };
            let grid = map_get(&top, "grid").unwrap().as_map().unwrap().to_vec();
            let layer = |key: &str| match map_get(&grid, key) {
                Some(Value::Binary(b)) => b.clone(),
                _ => panic!("{key}"),
            };
            (layer("tiles"), layer("biomes"))
        };

        // A small sight circle at (1,1): the centre and its four neighbours.
        let (sent, sent_biomes) = frame(vec![circle("c1", 1, 1, 1)], vec![]);
        for y in 0..4i64 {
            for x in 0..4i64 {
                let i = (y * 4 + x) as usize;
                let inside = (x - 1).pow(2) + (y - 1).pow(2) <= 1;
                assert_eq!(sent[i], if inside { tiles[i] } else { 0 }, "tile {x},{y}");
                assert_eq!(
                    sent_biomes[i],
                    if inside { biomes[i] } else { 0 },
                    "biome {x},{y}"
                );
            }
        }
        // The map still has its size.
        assert_eq!(sent.len(), 16);

        // Remembered ground stays after the sight has gone: only `explored` here.
        let (sent, _) = frame(vec![], vec![circle("c1", 3, 3, 1)]);
        assert_eq!(sent[(3 * 4 + 3) as usize], tiles[(3 * 4 + 3) as usize]);
        assert_eq!(sent[0], 0);
    }

    /// Shared sight: an ally's circles count as yours, a rival's do not.
    #[test]
    fn filter_shares_sight_with_allies_not_rivals() {
        use rmpv::Value;
        let company = |id: &str, owner: &str| {
            Value::Map(vec![
                (Value::from("id"), Value::from(id)),
                (Value::from("owner"), Value::from(owner)),
            ])
        };
        let circle = |company: &str, x: u64| {
            Value::Map(vec![
                (Value::from("company_id"), Value::from(company)),
                (Value::from("x"), Value::from(x)),
                (Value::from("y"), Value::from(0)),
                (Value::from("r"), Value::from(10)),
            ])
        };
        let relation = |a: &str, b: &str, kind: &str| {
            Value::Map(vec![
                (Value::from("a"), Value::from(a)),
                (Value::from("b"), Value::from(b)),
                (Value::from("relation"), Value::from(kind)),
            ])
        };
        let payload = Value::Map(vec![
            (Value::from("tick"), Value::from(1)),
            (
                Value::from("network_companies"),
                Value::Map(vec![
                    (
                        Value::from("companies"),
                        Value::Array(vec![
                            company("c1", "p1"),
                            company("c2", "p2"),
                            company("c3", "p3"),
                            company("c4", "p4"),
                        ]),
                    ),
                    (
                        Value::from("seen"),
                        Value::Array(vec![circle("c1", 1), circle("c2", 2), circle("c3", 3), circle("c4", 4)]),
                    ),
                    (Value::from("explored"), Value::Array(vec![])),
                    (
                        Value::from("relations"),
                        Value::Array(vec![
                            relation("c1", "c3", "ally"),
                            relation("c1", "c2", "war"),
                            relation("c1", "c4", "trade_pact"),
                        ]),
                    ),
                ]),
            ),
        ]);
        let mut raw = Vec::new();
        rmpv::encode::write_value(&mut raw, &payload).unwrap();
        let mut frame = vec![0u8];
        frame.extend_from_slice(&raw);
        let out = filter_frame_for_player(&frame, "p1", false, true);
        let decoded = rmpv::decode::read_value(&mut &out[1..]).unwrap();
        let rmpv::Value::Map(top) = decoded else { panic!("frame map") };
        let net = map_get(&top, "network_companies").unwrap().as_map().unwrap();
        let seen: Vec<String> = map_get(net, "seen")
            .and_then(rmpv::Value::as_array)
            .unwrap()
            .iter()
            .filter_map(|c| {
                c.as_map()
                    .and_then(|m| map_get(m, "company_id"))
                    .and_then(rmpv::Value::as_str)
                    .map(str::to_string)
            })
            .collect();
        // Own, ally and trade partner; never the rival.
        assert_eq!(seen, vec!["c1", "c3", "c4"]);
    }

    #[test]
    fn filter_passes_through_for_host_and_rooms_off_and_unknown_player_gets_empty() {
        let frame = net_frame();
        assert_eq!(filter_frame_for_player(&frame, "p2", true, true), frame);
        assert_eq!(filter_frame_for_player(&frame, "p2", false, false), frame);
        let out = filter_frame_for_player(&frame, "nobody", false, true);
        let decoded = decode_for_test(&out);
        assert_eq!(decoded["network_companies"]["seen"].as_array().unwrap().len(), 0);
        assert_eq!(
            decoded["network_companies"]["explored"].as_array().unwrap().len(),
            0
        );
    }

    #[test]
    fn encode_frame_no_larger_than_equivalent_json() {
        let payload = serde_json::json!({
            "tick": 12345,
            "organisms": (0..50).map(|i| serde_json::json!({
                "id": format!("o{:04}", i),
                "x": 100.5 + i as f64,
                "y": 50.25 - i as f64 * 0.3,
                "energy": 0.42,
                "hydration": 0.7,
                "health": 0.95,
                "alive": true,
                "thought": "looking for food",
                "carrying": 0,
                "carrying_type": 0,
                "pregnant": false,
                "fear_level": 0.1,
                "infection": 0.0,
                "age": 1234,
            })).collect::<Vec<_>>(),
        });
        let encoded = encode_frame(payload.clone(), 1, 1, "delta").expect("delta frame encodes");
        let json = serde_json::to_vec(&payload).unwrap_or_default();
        assert!(
            encoded.len() <= json.len(),
            "encoded {} should not exceed json {}",
            encoded.len(),
            json.len()
        );
        let _ = decode_for_test(&encoded);
    }

    /// A frame that encodes always carries its codec tag. An empty return was
    /// the old failure signal, and the broadcaster pushed it as a zero-byte
    /// binary message every client failed to decode.
    #[test]
    fn an_encoded_frame_always_carries_its_codec_tag() {
        for (kind, payload) in [
            ("full", serde_json::json!({ "tick": 1, "organisms": [] })),
            ("delta", serde_json::json!({ "tick": 2, "organisms_hot": {} })),
        ] {
            let frame = encode_frame(payload, 1, 1, kind).expect("frame encodes");
            assert!(
                matches!(frame.first(), Some(0 | 1)),
                "{kind} frame has no codec tag"
            );
            let _ = decode_for_test(&frame);
        }
    }

    #[test]
    fn transport_stats_roll_up_payload_and_lag_metrics() {
        let stats = TransportStats::default();
        stats.record_generated(1200, 4);
        stats.record_generated(800, 8);
        stats.record_sent();
        stats.record_sent();
        stats.record_lagged(3);
        stats.record_resync();

        let snapshot = stats.snapshot();
        assert_eq!(snapshot.generated_frames, 2);
        assert_eq!(snapshot.sent_frames, 2);
        assert_eq!(snapshot.lagged_frames, 1);
        assert_eq!(snapshot.dropped_frames, 3);
        assert_eq!(snapshot.resync_frames, 1);
        assert!(snapshot.avg_payload_bytes >= 1000);
        assert_eq!(snapshot.p95_frame_generation_ms, 8);
    }
}
