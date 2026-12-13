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
/// gives empty lists. The helper only touches those two lists.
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
    for key in ["seen", "explored"] {
        let Some(rmpv::Value::Array(list)) = map_get_mut(net, key) else {
            continue;
        };
        list.retain(|c| {
            c.as_map()
                .and_then(|m| map_get(m, "company_id"))
                .and_then(rmpv::Value::as_str)
                .is_some_and(|id| mine.iter().any(|m| m == id))
        });
    }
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
