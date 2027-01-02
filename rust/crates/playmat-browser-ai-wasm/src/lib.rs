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
    if key.trim().is_empty() {
        return Err("model key must not be empty".to_string());
    }
    if bytes.is_empty() {
        return Err(format!("model {key:?} payload is empty"));
    }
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

fn validate_obs(obs: &[Obs]) -> Result<(), String> {
    for (idx, o) in obs.iter().enumerate() {
        let ne = o.ent_ids.len();
        let na = o.act_ids.len();
        if ne > 1024 {
            return Err(format!("obs[{idx}] has too many entities ({ne})"));
        }
        if na > 4096 {
            return Err(format!("obs[{idx}] has too many actions ({na})"));
        }
        if ne > 0 && !o.ents.is_empty() && o.ents.len() % ne != 0 {
            return Err(format!("obs[{idx}] ents length {} is not divisible by ent_ids length {ne}", o.ents.len()));
        }
        if na > 0 && !o.acts.is_empty() && o.acts.len() % na != 0 {
            return Err(format!("obs[{idx}] acts length {} is not divisible by act_ids length {na}", o.acts.len()));
        }
        if o.ent_rel_idx.len() != o.ent_rel_type.len() {
            return Err(format!(
                "obs[{idx}] ent_rel_idx length {} != ent_rel_type length {}",
                o.ent_rel_idx.len(),
                o.ent_rel_type.len()
            ));
        }
        if !o.ent_rel_idx.is_empty() && ne > 0 && o.ent_rel_idx.len() % ne != 0 {
            return Err(format!(
                "obs[{idx}] ent_rel_idx length {} is not divisible by ent_ids length {ne}",
                o.ent_rel_idx.len()
            ));
        }
    }
    Ok(())
}

pub fn eval_batch(req: EvalBatchRequest) -> Result<EvalBatchReply, String> {
    validate_obs(&req.obs)?;
    let net = net::get_cached(&req.model_key)
        .or_else(|| if req.model_key == "builtin" { net::load("builtin").ok() } else { None })
        .ok_or_else(|| format!("model {:?} is not loaded in browser worker", req.model_key))?;
    if req.obs.is_empty() {
        return Ok(EvalBatchReply { ok: true, outputs: Vec::new() });
    }
    let mut outputs =
        if req.need_h { req.obs.iter().map(|o| net.forward(o)).collect() } else { net.forward_batch(&req.obs) };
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
    let buckets = net.buckets().max(1) as u32;
    let n_ent = 24usize;
    let n_act = 10usize;
    let sample = Obs {
        glob: vec![0.1; GLOB_F],
        ents: vec![0.05; n_ent * ENT_F],
        ent_ids: (0..n_ent as u32).map(|i| (i * 17 + 1) % buckets).collect(),
        ent_rel_idx: vec![NO_ENT; n_ent],
        ent_rel_type: vec![0; n_ent],
        acts: vec![0.05; n_act * ACT_F],
        act_ids: (0..n_act as u32).map(|i| (i * 31 + 3) % buckets).collect(),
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
    games().lock().unwrap_or_else(|e| e.into_inner()).insert(game_id.clone(), session);
    Ok(json!({
        "ok": true,
        "gameId": game_id,
        "chatId": chat_id,
    }))
}

pub fn local_game_call(req: LocalGameCallRequest) -> Result<Value, String> {
    let mut map = games().lock().unwrap_or_else(|e| e.into_inner());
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
    let removed = games().lock().unwrap_or_else(|e| e.into_inner()).remove(game_id).is_some();
    json!({ "ok": true, "removed": removed })
}

// ---------------------------------------------------------------------------
// Raw zero-glue WASM ABI (matches playmat-worker-wasm conventions)
// ---------------------------------------------------------------------------

/// Packs a UTF-8 string into an exact-capacity heap buffer so `wasm_free(ptr, len)` always frees
/// with the exact layout (`len`, align 1) that allocated it.
fn pack_string(s: String) -> u64 {
    let boxed: Box<[u8]> = s.into_bytes().into_boxed_slice();
    let len = boxed.len();
    if len == 0 {
        return 0;
    }
    let ptr = Box::into_raw(boxed) as *mut u8 as usize as u64;
    (ptr << 32) | ((len as u64) & 0xffff_ffff)
}

fn err_json_str(e: String) -> String {
    json!({ "ok": false, "error": e }).to_string()
}

fn panic_payload_msg(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "browser AI internal panic".to_string()
    }
}

fn run_wasm_json_str(f: impl FnOnce() -> Result<String, String>) -> String {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(json_str)) => json_str,
        Ok(Err(e)) => err_json_str(e),
        Err(payload) => err_json_str(format!("wasm panic: {}", panic_payload_msg(payload))),
    }
}

fn run_wasm_json(f: impl FnOnce() -> Result<String, String>) -> u64 {
    pack_string(run_wasm_json_str(f))
}

unsafe fn raw_bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(ptr, len)
    }
}

#[no_mangle]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let boxed: Box<[u8]> = vec![0u8; len].into_boxed_slice();
    Box::into_raw(boxed) as *mut u8
}

/// # Safety
/// `(ptr, len)` must have been returned by `wasm_alloc` or `pack_string`.
#[no_mangle]
pub unsafe extern "C" fn wasm_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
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
    run_wasm_json(|| {
        let key = std::str::from_utf8(raw_bytes(key_ptr, key_len)).map_err(|e| format!("bad model key utf8: {e}"))?;
        let bytes = raw_bytes(bytes_ptr, bytes_len);
        register_pmweb(key, bytes).map(|v| v.to_string())
    })
}

/// # Safety
/// `(key_ptr, key_len)` must point to valid UTF-8 in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_unregister_model(key_ptr: *const u8, key_len: usize) -> u64 {
    run_wasm_json(|| {
        let key = std::str::from_utf8(raw_bytes(key_ptr, key_len)).unwrap_or("");
        if !key.is_empty() {
            net::unregister(key);
        }
        Ok(json!({ "ok": true }).to_string())
    })
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_eval_batch_json(ptr: *const u8, len: usize) -> u64 {
    run_wasm_json(|| {
        let input = std::str::from_utf8(raw_bytes(ptr, len)).map_err(|e| format!("bad eval utf8: {e}"))?;
        let req = serde_json::from_str::<EvalBatchRequest>(input).map_err(|e| format!("bad eval request: {e}"))?;
        let reply = eval_batch(req)?;
        serde_json::to_string(&reply).map_err(|e| format!("failed to serialize eval reply: {e}"))
    })
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_benchmark_json(ptr: *const u8, len: usize) -> u64 {
    run_wasm_json(|| {
        let input = std::str::from_utf8(raw_bytes(ptr, len)).map_err(|e| format!("bad benchmark utf8: {e}"))?;
        let req = serde_json::from_str::<BenchmarkRequest>(input).map_err(|e| format!("bad benchmark request: {e}"))?;
        benchmark_model(req).map(|v| v.to_string())
    })
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_local_game_start_json(ptr: *const u8, len: usize) -> u64 {
    run_wasm_json(|| {
        let input = std::str::from_utf8(raw_bytes(ptr, len)).map_err(|e| format!("bad local start utf8: {e}"))?;
        let start = serde_json::from_str::<LocalSoloStart>(input).map_err(|e| format!("bad local start: {e}"))?;
        local_game_start(start).map(|v| v.to_string())
    })
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_local_game_call_json(ptr: *const u8, len: usize) -> u64 {
    run_wasm_json(|| {
        let input = std::str::from_utf8(raw_bytes(ptr, len)).map_err(|e| format!("bad local call utf8: {e}"))?;
        let req = serde_json::from_str::<LocalGameCallRequest>(input).map_err(|e| format!("bad local call: {e}"))?;
        local_game_call(req).map(|v| v.to_string())
    })
}

/// # Safety
/// `(ptr, len)` must point to valid UTF-8 JSON bytes in WASM linear memory.
#[no_mangle]
pub unsafe extern "C" fn wasm_local_game_close_json(ptr: *const u8, len: usize) -> u64 {
    run_wasm_json(|| {
        let input = std::str::from_utf8(raw_bytes(ptr, len)).map_err(|e| format!("bad close utf8: {e}"))?;
        let req =
            serde_json::from_str::<LocalGameCloseRequest>(input).map_err(|e| format!("bad close request: {e}"))?;
        Ok(local_game_close(&req.game_id).to_string())
    })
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

        let joined =
            local_game_call(LocalGameCallRequest { game_id: "offline-test-1".into(), call: LocalCall::Join }).unwrap();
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

    #[test]
    fn wasm_abi_alloc_free_and_error_paths_do_not_panic() {
        // Exact-size alloc/free including zero-length
        let zero_ptr = wasm_alloc(0);
        assert!(zero_ptr.is_null());
        unsafe {
            wasm_free(zero_ptr, 0);
        }

        let buf = wasm_alloc(37);
        assert!(!buf.is_null());
        unsafe {
            std::slice::from_raw_parts_mut(buf, 37).fill(0x5a);
            wasm_free(buf, 37);
        }

        // Exact-capacity Box<[u8]> roundtrip from an over-capacity String (matches pack_string / wasm_free layout)
        let mut over_cap = String::with_capacity(256);
        over_cap.push_str(r#"{"ok":true,"n":1}"#);
        assert!(over_cap.capacity() > over_cap.len());
        let boxed: Box<[u8]> = over_cap.into_bytes().into_boxed_slice();
        let len = boxed.len();
        let ptr = Box::into_raw(boxed) as *mut u8;
        unsafe {
            let s = std::str::from_utf8(raw_bytes(ptr, len)).unwrap();
            assert_eq!(s, r#"{"ok":true,"n":1}"#);
            wasm_free(ptr, len);
        }
        assert!(unsafe { raw_bytes(std::ptr::null(), 0) }.is_empty());

        // Panic catcher turns internal panics into structured error JSON
        let panicked: Value = serde_json::from_str(&run_wasm_json_str(|| -> Result<String, String> {
            panic!("simulated inference bug");
        }))
        .unwrap();
        assert_eq!(panicked["ok"], false);
        assert!(panicked["error"].as_str().unwrap().contains("simulated inference bug"));

        // Invalid / empty model registration returns error cleanly
        assert!(register_pmweb("", b"PMWB").is_err());
        assert!(register_pmweb("test-empty", &[]).is_err());
        assert!(register_pmweb("test-garbage", b"not-a-model").is_err());

        // Empty obs batch succeeds cleanly without calling neural net
        let empty = eval_batch(EvalBatchRequest { model_key: "builtin".into(), need_h: false, obs: vec![] }).unwrap();
        assert!(empty.ok && empty.outputs.is_empty());

        // Malformed obs arrays rejected before inference
        let err = eval_batch(EvalBatchRequest {
            model_key: "builtin".into(),
            need_h: false,
            obs: vec![Obs {
                glob: vec![0.0; GLOB_F],
                ents: vec![0.0; 2 * ENT_F],
                ent_ids: vec![1, 2],
                ent_rel_idx: vec![0],
                ent_rel_type: vec![1],
                acts: vec![],
                act_ids: vec![],
                act_ent_idx: vec![],
            }],
        })
        .err()
        .expect("mismatched ent_rel_idx length must error");
        assert!(err.contains("ent_rel_idx"));

        let err2 = eval_batch(EvalBatchRequest {
            model_key: "builtin".into(),
            need_h: false,
            obs: vec![Obs {
                glob: vec![0.0],
                ents: vec![0.1, 0.2, 0.3],
                ent_ids: vec![1, 2],
                ent_rel_idx: vec![],
                ent_rel_type: vec![],
                acts: vec![],
                act_ids: vec![],
                act_ent_idx: vec![],
            }],
        })
        .err()
        .expect("non-divisible ents length must error");
        assert!(err2.contains("ents length"));
    }
}
