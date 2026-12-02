//! In-browser Mana@Home neural AI runtime (WASM SIMD128) and pure-local offline solo game host.
//!
//! Exports a minimal zero-glue raw WASM ABI (`wasm_alloc`, `wasm_free`, `wasm_register_pmweb`, `wasm_eval_batch_json`,
//! `wasm_benchmark_json`, `wasm_local_game_start_json`, `wasm_local_game_call_json`, `wasm_local_game_close_json`)
//! consumed by `Mage.Web.Client/src/core/ai/browserAiWorker.ts`.

use playmat_ai::net::{self, Output};
use playmat_ai::obs::{Obs, ACT_F, ENT_F, GLOB_F, NO_ENT};
use playmat_engine::card::CardDb;
use playmat_host::{LocalCall, LocalSoloSession, LocalSoloStart};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static CARD_DB: OnceLock<CardDb> = OnceLock::new();
static LOCAL_GAMES: OnceLock<Mutex<HashMap<String, LocalSoloSession>>> = OnceLock::new();

fn db() -> &'static CardDb {
    CARD_DB.get_or_init(playmat_engine::cards)
}

fn games() -> &'static Mutex<HashMap<String, LocalSoloSession>> {
    LOCAL_GAMES.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalBatchRequest {
    pub model_key: String,
    #[serde(default)]
    pub need_h: bool,
    pub obs: Vec<Obs>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalBatchReply {
    pub ok: bool,
    pub outputs: Vec<Output>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkRequest {
    pub model_key: String,
    #[serde(default = "default_bench_iters")]
    pub iters: usize,
}

fn default_bench_iters() -> usize {
    8
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalGameCallRequest {
    pub game_id: String,
    pub call: LocalCall,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalGameCloseRequest {
    pub game_id: String,
}

pub fn register_pmweb(key: &str, bytes: &[u8]) -> Result<Value, String> {
    let net = net::register_bytes(key, bytes)?;
    let arch = match &*net {
        net::Net::PmWeb(p) => p.model.arch_name(),
        net::Net::Tx(_) => "tx",
        net::Net::Mlp(_) => "mlp",
        _ => "custom",
    };
    Ok(json!({
        "ok": true,
        "modelKey": key,
        "arch": arch,
        "buckets": net.buckets(),
        "hasBelief": net.has_belief(),
        "hasThreat": net.has_threat(),
    }))
}

pub fn eval_batch(req: EvalBatchRequest) -> Result<EvalBatchReply, String> {
    let net = net::get_cached(&req.model_key)
        .or_else(|| if req.model_key == "builtin" { net::load("builtin").ok() } else { None })
        .ok_or_else(|| format!("model {:?} is not loaded in browser worker", req.model_key))?;
    let mut outputs = if req.need_h {
        req.obs.iter().map(|o| net.forward(o)).collect()
    } else {
        net.forward_batch(&req.obs)
    };
    if !req.need_h {
        for out in &mut outputs {
            out.h.clear();
        }
    }
    Ok(EvalBatchReply { ok: true, outputs })
}

pub fn benchmark_model(req: BenchmarkRequest) -> Result<Value, String> {
    let net = net::get_cached(&req.model_key)
        .or_else(|| if req.model_key == "builtin" { net::load("builtin").ok() } else { None })
        .ok_or_else(|| format!("model {:?} is not loaded in browser worker", req.model_key))?;
    let n_ent = 24usize;
    let n_act = 10usize;
    let sample = Obs {
        glob: vec![0.1; GLOB_F],
        ents: vec![0.05; n_ent * ENT_F],
        ent_ids: (0..n_ent as u32).map(|i| (i * 17 + 1) % (net.buckets() as u32)).collect(),
        ent_rel_idx: vec![NO_ENT; n_ent],
        ent_rel_type: vec![0; n_ent],
        acts: vec![0.05; n_act * ACT_F],
        act_ids: (0..n_act as u32).map(|i| (i * 31 + 3) % (net.buckets() as u32)).collect(),
        act_ent_idx: vec![NO_ENT; n_act],
    };
    let iters = req.iters.clamp(1, 64);
    let mut checksum = 0.0f32;
    for _ in 0..iters {
        let out = net.forward(&sample);
        checksum += out.value;
    }
    Ok(json!({
        "ok": true,
        "modelKey": req.model_key,
        "iters": iters,
        "buckets": net.buckets(),
        "checksum": checksum,
    }))
}

pub fn local_game_start(start: LocalSoloStart) -> Result<Value, String> {
    let session = LocalSoloSession::new(start, db())?;
    let game_id = session.game_id().to_string();
    let chat_id = session.chat_id().to_string();
    games().lock().unwrap().insert(game_id.clone(), session);
    Ok(json!({
        "ok": true,
        "gameId": game_id,
        "chatId": chat_id,
    }))
}

pub fn local_game_call(req: LocalGameCallRequest) -> Result<Value, String> {
    let mut map = games().lock().unwrap();
    let session = map.get_mut(&req.game_id).ok_or_else(|| format!("unknown local game {:?}", req.game_id))?;
    session.call(req.call, db());
    let events = session.drain_events();
    let over = session.is_over();
    Ok(json!({
        "ok": true,
        "over": over,
        "events": events,
    }))
}

pub fn local_game_close(game_id: &str) -> Value {
    let removed = games().lock().unwrap().remove(game_id).is_some();
    json!({ "ok": true, "removed": removed })
}

// ---------------------------------------------------------------------------
// Raw zero-glue WASM ABI (matches playmat-worker-wasm conventions)
// ---------------------------------------------------------------------------

fn pack_string(s: String) -> u64 {
    let mut bytes = s.into_bytes();
    let ptr = bytes.as_mut_ptr() as usize as u64;
    let len = bytes.len() as u64;
    std::mem::forget(bytes);
    (ptr << 32) | (len & 0xffff_ffff)
}

fn err_json(e: String) -> u64 {
    pack_string(json!({ "ok": false, "error": e }).to_string())
}

#[no_mangle]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `(ptr, len)` must have been returned by `wasm_alloc` or `pack_string`.
#[no_mangle]
pub unsafe extern "C" fn wasm_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, len, len));
    }
}

/// # Safety
/// Pointer/length pairs must point to valid bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_register_pmweb(
    key_ptr: *const u8,
    key_len: usize,
    bytes_ptr: *const u8,
    bytes_len: usize,
) -> u64 {
    let key = std::str::from_utf8(std::slice::from_raw_parts(key_ptr, key_len)).unwrap_or("");
    let bytes = std::slice::from_raw_parts(bytes_ptr, bytes_len);
    match register_pmweb(key, bytes) {
        Ok(v) => pack_string(v.to_string()),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `(key_ptr, key_len)` must point to valid UTF-8 in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_unregister_model(key_ptr: *const u8, key_len: usize) -> u64 {
    let key = std::str::from_utf8(std::slice::from_raw_parts(key_ptr, key_len)).unwrap_or("");
    net::unregister(key);
    pack_string(json!({ "ok": true }).to_string())
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_eval_batch_json(ptr: *const u8, len: usize) -> u64 {
    let input = std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("");
    match serde_json::from_str::<EvalBatchRequest>(input)
        .map_err(|e| format!("bad eval request: {e}"))
        .and_then(eval_batch)
    {
        Ok(reply) => pack_string(serde_json::to_string(&reply).unwrap()),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_benchmark_json(ptr: *const u8, len: usize) -> u64 {
    let input = std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("");
    match serde_json::from_str::<BenchmarkRequest>(input)
        .map_err(|e| format!("bad benchmark request: {e}"))
        .and_then(benchmark_model)
    {
        Ok(v) => pack_string(v.to_string()),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_local_game_start_json(ptr: *const u8, len: usize) -> u64 {
    let input = std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("");
    match serde_json::from_str::<LocalSoloStart>(input)
        .map_err(|e| format!("bad local start: {e}"))
        .and_then(local_game_start)
    {
        Ok(v) => pack_string(v.to_string()),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_local_game_call_json(ptr: *const u8, len: usize) -> u64 {
    let input = std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("");
    match serde_json::from_str::<LocalGameCallRequest>(input)
        .map_err(|e| format!("bad local call: {e}"))
        .and_then(local_game_call)
    {
        Ok(v) => pack_string(v.to_string()),
        Err(e) => err_json(e),
    }
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_local_game_close_json(ptr: *const u8, len: usize) -> u64 {
    let input = std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("");
    match serde_json::from_str::<LocalGameCloseRequest>(input) {
        Ok(req) => pack_string(local_game_close(&req.game_id).to_string()),
        Err(e) => err_json(format!("bad close request: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_solo_session_starts_joins_and_steps() {
        let mut deck = Vec::new();
        for _ in 0..24 {
            deck.push("Mountain".to_string());
        }
        for _ in 0..18 {
            deck.push("Lightning Bolt".to_string());
        }
        for _ in 0..18 {
            deck.push("Shock".to_string());
        }
        let started = local_game_start(LocalSoloStart {
            game_id: "offline-test-1".into(),
            seed: 42,
            starting_life: 20,
            free_mulligans: 0,
            human_id: "human-1".into(),
            human_name: "Player".into(),
            human_deck: deck.clone(),
            human_printings: vec![],
            ai_id: "ai-1".into(),
            ai_name: "Sparkthopter".into(),
            ai_deck: deck,
            ai_printings: vec![],
            model_key: "builtin".into(),
            iters: 16,
            user_data: None,
        })
        .unwrap();
        assert_eq!(started["ok"], true);

        let joined = local_game_call(LocalGameCallRequest {
            game_id: "offline-test-1".into(),
            call: LocalCall::Join,
        })
        .unwrap();
        let events = joined["events"].as_array().unwrap();
        assert!(events.len() >= 2, "expected GAME_INIT + first prompt, got {events:?}");
        assert_eq!(events[0]["method"], "GAME_INIT");

        let closed = local_game_close("offline-test-1");
        assert_eq!(closed["removed"], true);
    }

    #[test]
    fn eval_batch_works_on_builtin_model() {
        let res = benchmark_model(BenchmarkRequest { model_key: "builtin".into(), iters: 2 }).unwrap();
        assert_eq!(res["ok"], true);
        assert_eq!(res["iters"], 2);
    }
}
