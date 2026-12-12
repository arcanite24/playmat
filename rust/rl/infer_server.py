"""Batched GPU inference server for Rust `selfplay`/`archbench` (`net=tcp://127.0.0.1:PORT` or `net=unix:///path.sock`).

Protocol v2 (negotiated via handshake flag `0x80`):
- Full-duplex pipelining (`req_id` multiplexing with independent per-connection reader & writer loops).
- IEEE-754 float16 feature wire encoding (`glob`, `ents`, `acts`) + `uint16`/`uint8` index encoding.
- Versioned wire negotiation:
  * `0x10`: `Obs-v6` (`129/81/93`, `REL_K=3`, `MAX_ENT=96`, `BELIEF_META_F=12` threat head)
  * `0x08`: `Obs-v5` (`113/65/77`, `REL_K=3`, `MAX_ENT=96`, `BELIEF_META_F=8` threat head)
  * neither: `Obs-v4` (`97/49/65`, `REL_K=1`, `MAX_ENT_V4=80`, `BELIEF_META_F=8` threat head)
- `need_h` flag per batch (`0` on MCTS leaf waves / mulligans so `B * trunk * 4` state bytes skip GPU->CPU DMA and socket write).
- `raw_a == 0` state-only fast-path: skips `_decode_actions` & `act_q_head` on leaf quiescence / mulligan waves.
- Native `bfloat16` (`amp_dtype`) frozen inference weights + direct `amp_dtype` H2D staging casts + 16-byte aligned
  `(1 + E) % 8 == 0` Cutlass/cuDNN Fused Bias SDPA (`0s` startup overhead in default eager mode).
- Opt-in `--compile`: pure `dynamic=False` static `(B, E, A)` buckets (`B in {64, 512}`, `T = 1 + E in {32, 64, 112}`,
  `A in {0, 32}`) with automatic eager fallback on out-of-bucket shapes (`raw_a > 32`, `raw_e > max_e`, `tot_B > 512`)
  so hot-path recompilation is impossible.
- Flat-1D double-buffered pinned staging (`[slot 0, slot 1]`) + per-engine `torch.cuda.Stream` + `cuda.Event` releasing
  `gpu_lock` immediately after kernel enqueue and synchronizing DMA asynchronously outside `gpu_lock`.
"""

import argparse
import inspect
import json
import os
import queue
import socket
import struct
import sys
import threading
import time

os.environ.setdefault("TORCHINDUCTOR_FX_GRAPH_CACHE", "1")

import numpy as np
import torch
import torch._dynamo
import torch.nn as nn

import model as _model_mod
from model import (
    NO_ENT,
    REL_K,
    Net,
    Tx,
    hl_gauss_to_logit,
    load_dir,
)
from train import device as pick_device

GLOB_F_V4 = getattr(_model_mod, "GLOB_F_V4", 97)
ENT_F_V4 = getattr(_model_mod, "ENT_F_V4", 49)
ACT_F_V4 = getattr(_model_mod, "ACT_F_V4", 65)

GLOB_F_V5 = getattr(_model_mod, "GLOB_F_V5", 113)
ENT_F_V5 = getattr(_model_mod, "ENT_F_V5", 65)
ACT_F_V5 = getattr(_model_mod, "ACT_F_V5", 77)

GLOB_F_V6 = getattr(_model_mod, "GLOB_F_V6", 129)
ENT_F_V6 = getattr(_model_mod, "ENT_F_V6", 81)
ACT_F_V6 = getattr(_model_mod, "ACT_F_V6", 93)

BELIEF_META_F_V5 = 8
BELIEF_META_F_V6 = 12

# Opt-in `--compile` static `dynamic=False` buckets (zero symbolic-shape guards):
# `B in {64, 512}`, `T = 1 + E in {32, 64, 112}` (`{32, 80}` on v4), `A = 32` (`0` on state-only waves) =>
# 12 static graphs on Obs-v5/v6 (8 on Obs-v4). Any outlier (`raw_a > 32`, `raw_e > max_e`, `tot_B > 512`)
# routes directly to uncompiled `eager_net` / `eager_state_net` so hot-path recompiles can never happen.
_COMPILE_B_BUCKETS = (64, 512)
_COMPILE_E_BUCKETS_V4 = (31, 79)
_COMPILE_E_BUCKETS_V56 = (31, 63, 111)
_COMPILE_E_BUCKETS = _COMPILE_E_BUCKETS_V56
_COMPILE_A_BUCKETS = (32,)


def _configure_dynamo_for_server():
    """Raises Dynamo per-function cache limits so multi-model `--models` servers never hit `recompile_limit (8)`."""
    torch._dynamo.config.cache_size_limit = max(int(getattr(torch._dynamo.config, "cache_size_limit", 8)), 256)
    torch._dynamo.config.recompile_limit = max(int(getattr(torch._dynamo.config, "recompile_limit", 8)), 256)
    torch._dynamo.config.automatic_dynamic_shapes = False
    if hasattr(torch._dynamo.config, "accumulated_cache_size_limit"):
        torch._dynamo.config.accumulated_cache_size_limit = max(
            int(getattr(torch._dynamo.config, "accumulated_cache_size_limit", 64)),
            1024,
        )


def model_obs_ver(net) -> int:
    """Returns `6` for Obs-v6 (129/81/93), `5` for Obs-v5 (113/65/77), or `4` for legacy Obs-v4 (97/49/65)."""
    orig = getattr(net, "_orig_mod", net)
    if isinstance(orig, _StateOnlyWrapper):
        orig = orig.base
    gf = int(getattr(orig, "glob_f", GLOB_F_V4))
    ef = int(getattr(orig, "ent_f", ENT_F_V4))
    af = int(getattr(orig, "act_f", ACT_F_V4))
    if gf >= GLOB_F_V6 or ef >= ENT_F_V6 or af >= ACT_F_V6:
        return 6
    if gf == GLOB_F_V5 or ef == ENT_F_V5 or af == ACT_F_V5:
        return 5
    return 4


def is_model_obsv5(net) -> bool:
    return model_obs_ver(net) == 5


def is_model_obsv6(net) -> bool:
    return model_obs_ver(net) == 6


def obs_dims_for_ver(obs_ver: int):
    if obs_ver >= 6:
        return (GLOB_F_V6, ENT_F_V6, ACT_F_V6, REL_K)
    if obs_ver == 5:
        return (GLOB_F_V5, ENT_F_V5, ACT_F_V5, REL_K)
    return (GLOB_F_V4, ENT_F_V4, ACT_F_V4, 1)


def _bucket_up(val: int, buckets, align: int) -> int:
    for b in buckets:
        if val <= b:
            return b
    return ((val + align - 1) // align) * align


def _bucket_up_e(val: int, buckets) -> int:
    """Buckets `E` so `T = 1 + E` is always a multiple of 16 (`T % 16 == 0`)."""
    val = max(1, int(val))
    for b in buckets:
        if val <= b:
            return b
    return ((val + 1 + 15) // 16) * 16 - 1


def _align_e_bf16(val: int) -> int:
    """Pads `E` so `T = 1 + E` is a multiple of 8 (`16-byte` row stride in BF16/FP16)."""
    val = max(1, int(val))
    return ((val + 1 + 7) // 8) * 8 - 1


def _infer_trunk_dim(net) -> int:
    orig = getattr(net, "_orig_mod", net)
    bel = getattr(orig, "belief", None)
    if bel is None:
        bel = getattr(orig, "belief_proj", None)
    if isinstance(bel, nn.Linear):
        return int(bel.weight.shape[1])
    if hasattr(orig, "trunk1") and hasattr(orig.trunk1, "out_features"):
        return int(orig.trunk1.out_features)
    if hasattr(orig, "trunk2") and hasattr(orig.trunk2, "out_features"):
        return int(orig.trunk2.out_features)
    return int(getattr(orig, "d", 128))


def _install_zero_act_fastpath(net):
    """Installs a zero-overhead guard on `_decode_actions` so `wa == 0` skips all decoder layers cleanly."""
    orig = getattr(net, "_orig_mod", net)
    if getattr(orig, "_zero_act_installed", False):
        return net
    if hasattr(orig, "_decode_actions") and callable(orig._decode_actions):
        raw_decode = orig._decode_actions

        def _fast_decode_actions(b, t, mask, h, *args, **kwargs):
            if b["act_ids"].shape[1] == 0:
                B = t.shape[0]
                return (
                    t.new_zeros((B, 0)),
                    t.new_zeros((B, 0, orig.d)),
                )
            return raw_decode(b, t, mask, h, *args, **kwargs)

        orig._decode_actions = _fast_decode_actions
        orig._zero_act_installed = True
    return net


class _StateOnlyWrapper(nn.Module):
    """Evaluates `(v, h)` when `raw_a == 0` (leaf quiescence / mulligan batches), skipping action decoding & ActQ."""

    def __init__(self, base: nn.Module):
        super().__init__()
        self.base = base

    def forward(self, b):
        orig = self.base
        if hasattr(orig, "forward_state_only") and callable(orig.forward_state_only):
            return orig.forward_state_only(b)
        if hasattr(orig, "_decode_actions"):
            _, v, h = orig(b)
            return v, h
        if isinstance(orig, Tx):
            drop_salt, proj_text = orig._emb_ctx(b)
            t, mask = orig.tokens(b, drop_salt=drop_salt, proj_text=proj_text)
            vfeat, mean = orig._pool_val_features(t, mask, b["glob"])
            h = orig._act(orig.trunk1(torch.cat([t[:, 0], mean], -1)))
            if orig.val_mlp:
                vh = orig.val_drop(orig._act(orig.val_fc1(orig.val_ln(vfeat))))
                v_raw = orig.val_fc2(vh)
                v = v_raw.squeeze(-1) if orig.val_bins == 1 else v_raw
            else:
                v = orig.value(h).squeeze(-1)
            return v, h
        # Fallback for legacy Mlp (`Net`): run with 1 dummy action slot
        B = b["glob"].shape[0]
        dev = b["glob"].device
        dt = b["glob"].dtype
        af = int(getattr(orig, "act_f", ACT_F_V4))
        b1 = dict(
            b,
            acts=torch.zeros((B, 1, af), device=dev, dtype=dt),
            act_ids=torch.zeros((B, 1), device=dev, dtype=torch.long),
            act_mask=torch.ones((B, 1), device=dev, dtype=torch.bool),
            act_ent_idx=torch.full((B, 1), NO_ENT, device=dev, dtype=torch.long),
        )
        _, v, h = orig(b1)
        return v, h


def freeze_card_emb(net):
    """Folds static card-text adapter/projection into a single lookup table once at startup (`Tx`, `TxV2`, `TxV3`)."""
    emb = getattr(net, "emb", None)
    if emb is None:
        return net
    if hasattr(emb, "freeze_for_inference") and callable(emb.freeze_for_inference):
        emb.freeze_for_inference()
        return net
    if hasattr(emb, "table") and callable(emb.table) and getattr(emb, "text", None) is not None:
        with torch.no_grad():
            folded = emb.table().detach().clone()
            emb.weight = nn.Parameter(folded, requires_grad=False)
            emb.text = None
            if hasattr(emb, "proj"):
                emb.proj = None
    return net


def load_pmnet(path, dev):
    with open(path, "rb") as f:
        magic = f.read(4)
    if magic == b"PK\x03\x04":
        return freeze_card_emb(_model_mod.load_bundle(path, dev).eval())
    with open(path, "rb") as f:
        raw = f.read()
    nl = raw.index(b"\n")
    header = json.loads(raw[:nl])
    off = nl + 1
    sd = {}
    for name, shape in header["tensors"]:
        n = 1
        for d in shape:
            n *= d
        arr = np.frombuffer(raw, dtype="<f4", count=n, offset=off).copy()
        sd[name] = torch.from_numpy(arr).view(*shape)
        off += 4 * n
    net = Tx(**header["config"]) if header.get("arch") == "tx" else Net(belief="belief.weight" in sd)
    cur_sd = net.state_dict()
    for k, w in list(sd.items()):
        if k in cur_sd and w.ndim == 2 and w.shape[0] == cur_sd[k].shape[0] and w.shape[1] < cur_sd[k].shape[1]:
            padded = torch.zeros_like(cur_sd[k])
            padded[:, : w.shape[1]] = w
            sd[k] = padded
    net.load_state_dict(sd)
    return freeze_card_emb(net.to(dev).eval())


def load_any_model(path, dev):
    if os.path.isfile(path) and path.endswith(".pmnet"):
        return load_pmnet(path, dev)
    return freeze_card_emb(load_dir(path, dev).eval())


def recv_exact(conn, n):
    buf = bytearray(n)
    view = memoryview(buf)
    got = 0
    while got < n:
        r = conn.recv_into(view[got:])
        if r == 0:
            raise EOFError("client closed")
        got += r
    return buf


def pack_handshake(net):
    orig = getattr(net, "_orig_mod", net)
    emb_mod = orig.emb
    emb_t = emb_mod.table() if (hasattr(emb_mod, "table") and callable(emb_mod.table)) else emb_mod.weight
    emb = emb_t.detach().float().cpu().contiguous()
    buckets = int(emb.shape[0])
    dim = int(emb.shape[1])

    bel = getattr(orig, "belief", None)
    if bel is None:
        bel = getattr(orig, "belief_proj", None)
    has_bel = 1 if isinstance(bel, nn.Linear) else 0
    if has_bel:
        trunk = int(bel.weight.shape[1])
        bw = bel.weight.detach().float().cpu().contiguous()
        bb = (
            bel.bias.detach().float().cpu().contiguous()
            if bel.bias is not None
            else torch.zeros(dim, dtype=torch.float32)
        )
    else:
        trunk = _infer_trunk_dim(orig)
        bw = torch.zeros(0)
        bb = torch.zeros(0)

    obs_ver = model_obs_ver(orig)
    want_tf = BELIEF_META_F_V6 if obs_ver >= 6 else BELIEF_META_F_V5

    th = getattr(orig, "threat", None)
    if th is None:
        cand_th = getattr(orig, "threat_head", None)
        if isinstance(cand_th, nn.Linear):
            th = cand_th
    has_threat = (
        1
        if (
            isinstance(th, nn.Linear)
            and int(th.weight.shape[1]) == trunk
            and int(th.weight.shape[0]) in (BELIEF_META_F_V5, BELIEF_META_F_V6)
        )
        else 0
    )
    if has_threat:
        raw_tw = th.weight.detach().float().cpu().contiguous()
        raw_tb = (
            th.bias.detach().float().cpu().contiguous()
            if th.bias is not None
            else torch.zeros(int(raw_tw.shape[0]), dtype=torch.float32)
        )
        cur_tf = int(raw_tw.shape[0])
        if cur_tf == want_tf:
            tw, tb = raw_tw, raw_tb
        elif cur_tf > want_tf:
            tw = raw_tw[:want_tf].contiguous()
            tb = raw_tb[:want_tf].contiguous()
        else:
            # Pad 8-row threat head onto 12-row Obs-v6 wire format with NaN bias on rows 8..12
            # so `RemoteNet::apply_threat_tilt` skips unpopulated slots cleanly.
            tw = torch.zeros((want_tf, trunk), dtype=torch.float32)
            tw[:cur_tf] = raw_tw
            tb = torch.full((want_tf,), float("nan"), dtype=torch.float32)
            tb[:cur_tf] = raw_tb
    else:
        tw = torch.zeros(0)
        tb = torch.zeros(0)

    has_act_q = 1 if (hasattr(orig, "forward_with_act_q") and callable(orig.forward_with_act_q)) else 0
    ver_flag = 0x10 if obs_ver >= 6 else (0x08 if obs_ver == 5 else 0)
    # Bit 0x80 = Protocol v2; 0x04 = f16 act_q; 0x08 = Obs-v5; 0x10 = Obs-v6 (129/81/93, tf=12)
    flags = (1 if has_bel else 0) | (2 if has_threat else 0) | (4 if has_act_q else 0) | ver_flag | 0x80
    hdr = struct.pack("<IIIB", dim, buckets, trunk, flags)
    out = hdr
    if has_bel:
        out += emb.numpy().tobytes() + bw.numpy().tobytes() + bb.numpy().tobytes()
    if has_threat:
        out += tw.numpy().tobytes() + tb.numpy().tobytes()
    return out


def _resolve_obs_ver(obs_ver=None, is_obsv5=False, is_obsv6=False) -> int:
    if obs_ver is not None:
        return int(obs_ver)
    if is_obsv6:
        return 6
    if is_obsv5:
        return 5
    return 4


def wire_payload_bytes(B, w_e, w_a, is_obsv5=False, is_obsv6=False, obs_ver=None):
    ver = _resolve_obs_ver(obs_ver=obs_ver, is_obsv5=is_obsv5, is_obsv6=is_obsv6)
    gf, ef, af, rk = obs_dims_for_ver(ver)
    return (
        B * gf * 2
        + B * w_e * 2
        + B * w_e * ef * 2
        + B * w_e * (1 + 2 * rk)
        + B * w_a * 2
        + B * w_a * af * 2
        + B * w_a * 2
    )


def unpack_v2(B, w_e, w_a, mv, is_obsv5=False, is_obsv6=False, obs_ver=None):
    ver = _resolve_obs_ver(obs_ver=obs_ver, is_obsv5=is_obsv5, is_obsv6=is_obsv6)
    gf, ef, af, rk = obs_dims_for_ver(ver)
    rel_shape = (B, w_e, rk) if rk > 1 else (B, w_e)
    off = 0
    glob = np.frombuffer(mv, dtype=np.float16, count=B * gf, offset=off).reshape(B, gf)
    off += B * gf * 2
    eids = np.frombuffer(mv, dtype=np.uint16, count=B * w_e, offset=off).reshape(B, w_e)
    off += B * w_e * 2
    ents = np.frombuffer(mv, dtype=np.float16, count=B * w_e * ef, offset=off).reshape(B, w_e, ef)
    off += B * w_e * ef * 2
    em = np.frombuffer(mv, dtype=np.bool_, count=B * w_e, offset=off).reshape(B, w_e)
    off += B * w_e
    eridx = np.frombuffer(mv, dtype=np.uint8, count=B * w_e * rk, offset=off).reshape(rel_shape)
    off += B * w_e * rk
    ertyp = np.frombuffer(mv, dtype=np.uint8, count=B * w_e * rk, offset=off).reshape(rel_shape)
    off += B * w_e * rk
    aids = np.frombuffer(mv, dtype=np.uint16, count=B * w_a, offset=off).reshape(B, w_a)
    off += B * w_a * 2
    acts = np.frombuffer(mv, dtype=np.float16, count=B * w_a * af, offset=off).reshape(B, w_a, af)
    off += B * w_a * af * 2
    am = np.frombuffer(mv, dtype=np.bool_, count=B * w_a, offset=off).reshape(B, w_a)
    off += B * w_a
    aent = np.frombuffer(mv, dtype=np.uint8, count=B * w_a, offset=off).reshape(B, w_a)
    return (glob, eids, ents, em, eridx, ertyp, aids, acts, am, aent)


class _Req:
    __slots__ = ("req_id", "B", "w_e", "w_a", "need_h", "arrs", "send_q")

    def __init__(self, req_id, B, w_e, w_a, need_h, arrs, send_q):
        self.req_id = req_id
        self.B = B
        self.w_e = w_e
        self.w_a = w_a
        self.need_h = need_h
        self.arrs = arrs
        self.send_q = send_q


class _PinnedStaging:
    """Reusable host input & output buffers (pinned on CUDA) for true async H2D + D2H DMA."""

    def __init__(self, cap_b, cap_e, cap_a, trunk_dim, pin, obs_ver=5, has_act_q=False):
        self.cap_b = cap_b
        self.cap_e = cap_e
        self.cap_a = max(1, cap_a)
        self.trunk_dim = max(1, int(trunk_dim))
        self.pin = bool(pin)
        self.obs_ver = int(obs_ver)
        self.has_act_q = bool(has_act_q)
        self.gf, self.ef, self.af, self.rk = obs_dims_for_ver(self.obs_ver)
        self.lock = threading.Lock()
        self._alloc(cap_b, cap_e, self.cap_a)

    def _mk(self, shape, dtype):
        t = torch.empty(shape, dtype=dtype)
        return t.pin_memory() if self.pin else t

    def _alloc(self, b, e, a):
        a = max(1, a)
        self.cap_b, self.cap_e, self.cap_a = b, e, a
        # Allocate flat 1D pinned backing buffers for `(B, E, ...)` and `(B, A, ...)` so `.slice_views(pad_B, max_e, max_a)`
        # returns 100% contiguous pinned views (`stride == (max_e, 1)`), cutting PCIe H2D DMA volume by up to 3.6x on
        # `E=31` and matching `_warmup_compiled` tensor strides bit-for-bit (`0` stride-guard Dynamo recompilations!).
        self.glob = self._mk((b, self.gf), torch.float16)
        self._eids_flat = self._mk((b * e,), torch.int32)
        self._ents_flat = self._mk((b * e * self.ef,), torch.float16)
        self._em_flat = self._mk((b * e,), torch.bool)
        self._eridx_flat = self._mk((b * e * self.rk,), torch.uint8)
        self._ertyp_flat = self._mk((b * e * self.rk,), torch.uint8)
        self._aids_flat = self._mk((b * a,), torch.int32)
        self._acts_flat = self._mk((b * a * self.af,), torch.float16)
        self._am_flat = self._mk((b * a,), torch.bool)
        self._aent_flat = self._mk((b * a,), torch.uint8)
        # Output host staging (async D2H targets)
        self.out_v = self._mk((b,), torch.float32)
        self._out_l_flat = self._mk((b * a,), torch.float32)
        self._out_aq_flat = self._mk((b * a,), torch.float16) if self.has_act_q else None
        self.out_h = self._mk((b, self.trunk_dim), torch.float32)

    def slice_views(self, b, e, a):
        self.ensure(b, e, a)
        rel_shape = (b, e, self.rk) if self.rk > 1 else (b, e)
        be = b * e
        ba = b * a
        g_t = self.glob[:b]
        ei_t = self._eids_flat[:be].view(b, e)
        en_t = self._ents_flat[: be * self.ef].view(b, e, self.ef)
        em_t = self._em_flat[:be].view(b, e)
        ri_t = self._eridx_flat[: be * self.rk].view(rel_shape)
        rt_t = self._ertyp_flat[: be * self.rk].view(rel_shape)
        ai_t = self._aids_flat[:ba].view(b, a)
        ac_t = self._acts_flat[: ba * self.af].view(b, a, self.af)
        am_t = self._am_flat[:ba].view(b, a)
        ae_t = self._aent_flat[:ba].view(b, a)
        return g_t, ei_t, en_t, em_t, ri_t, rt_t, ai_t, ac_t, am_t, ae_t

    def out_action_views(self, b, raw_a):
        if raw_a <= 0:
            return None, None
        ba = b * raw_a
        l_v = self._out_l_flat[:ba].view(b, raw_a)
        aq_v = self._out_aq_flat[:ba].view(b, raw_a) if self._out_aq_flat is not None else None
        return l_v, aq_v

    def ensure(self, b, e, a):
        need_a = max(1, a)
        if b > self.cap_b or e > self.cap_e or need_a > self.cap_a:
            nb = max(b, self.cap_b * 2)
            ne = max(e, self.cap_e)
            na = max(need_a, self.cap_a)
            self._alloc(nb, ne, na)


def _supports_return_act_q_kw(net):
    orig = getattr(net, "_orig_mod", net)
    fwd = getattr(orig, "forward", None)
    if fwd is None:
        return False
    try:
        return "return_act_q" in inspect.signature(fwd).parameters
    except (TypeError, ValueError):
        return False


def _warmup_compiled(net, state_net, dev, amp, amp_dtype, obs_ver=None):
    """Pre-compiles concrete `dynamic=False` `(B, E, A)` buckets (`12` graphs on v5/v6, `8` on v4; `0` symbolic guards)."""
    orig = getattr(net, "_orig_mod", net)
    if obs_ver is None:
        obs_ver = model_obs_ver(orig)
    gf, ef, af, rk = obs_dims_for_ver(obs_ver)
    e_buckets = _COMPILE_E_BUCKETS_V56 if obs_ver >= 5 else _COMPILE_E_BUCKETS_V4
    in_dtype = amp_dtype if amp else torch.float32
    has_aq = hasattr(orig, "forward_with_act_q") and callable(orig.forward_with_act_q)
    use_kw = has_aq and _supports_return_act_q_kw(net)
    n_graphs = 0

    for wb in _COMPILE_B_BUCKETS:
        for we in e_buckets:
            rel_sh = (wb, we, rk) if rk > 1 else (wb, we)
            base_b = {
                "glob": torch.zeros((wb, gf), device=dev, dtype=in_dtype),
                "ents": torch.zeros((wb, we, ef), device=dev, dtype=in_dtype),
                "ent_ids": torch.zeros((wb, we), device=dev, dtype=torch.long),
                "ent_mask": torch.ones((wb, we), device=dev, dtype=torch.bool),
                "ent_rel_idx": torch.full(rel_sh, NO_ENT, device=dev, dtype=torch.long),
                "ent_rel_type": torch.zeros(rel_sh, device=dev, dtype=torch.long),
            }
            if state_net is not None:
                b0 = dict(
                    base_b,
                    acts=torch.zeros((wb, 0, af), device=dev, dtype=in_dtype),
                    act_ids=torch.zeros((wb, 0), device=dev, dtype=torch.long),
                    act_mask=torch.zeros((wb, 0), device=dev, dtype=torch.bool),
                    act_ent_idx=torch.zeros((wb, 0), device=dev, dtype=torch.long),
                )
                with torch.inference_mode(), torch.autocast("cuda", dtype=amp_dtype, enabled=amp):
                    _ = state_net(b0)
                n_graphs += 1
            for wa in _COMPILE_A_BUCKETS:
                b = dict(
                    base_b,
                    acts=torch.zeros((wb, wa, af), device=dev, dtype=in_dtype),
                    act_ids=torch.zeros((wb, wa), device=dev, dtype=torch.long),
                    act_mask=torch.ones((wb, wa), device=dev, dtype=torch.bool),
                    act_ent_idx=torch.full((wb, wa), NO_ENT, device=dev, dtype=torch.long),
                )
                with torch.inference_mode(), torch.autocast("cuda", dtype=amp_dtype, enabled=amp):
                    if use_kw:
                        _ = net(b, return_act_q=True)
                    elif has_aq:
                        _ = net.forward_with_act_q(b)
                    else:
                        _ = net(b)
                n_graphs += 1
    if dev.type == "cuda":
        torch.cuda.synchronize(dev)
    return n_graphs


class InferEngine:
    def __init__(
        self,
        net,
        dev,
        amp,
        max_batch=512,
        wait_ms=0.5,
        yield_ms=0.0,
        compiled=False,
        gpu_lock=None,
        label="",
        state_net=None,
    ):
        _install_zero_act_fastpath(net)
        self.net = net
        self.dev = dev
        self.amp = bool(amp) and dev.type == "cuda"
        self.amp_dtype = (
            torch.bfloat16
            if (dev.type == "cuda" and torch.cuda.is_bf16_supported())
            else torch.float16
        )
        self.in_dtype = self.amp_dtype if self.amp else torch.float32
        orig = getattr(net, "_orig_mod", net)
        self.eager_net = orig
        orig_state = getattr(state_net, "_orig_mod", state_net) if state_net is not None else None
        self.eager_state_net = orig_state if orig_state is not None else _StateOnlyWrapper(orig).eval()
        self.state_net = state_net if state_net is not None else self.eager_state_net
        self.obs_ver = model_obs_ver(orig)
        self.is_obsv5 = self.obs_ver == 5
        self.is_obsv6 = self.obs_ver >= 6
        self.trunk_dim = _infer_trunk_dim(orig)
        self.e_buckets = _COMPILE_E_BUCKETS_V56 if self.obs_ver >= 5 else _COMPILE_E_BUCKETS_V4
        self.has_act_q = bool(hasattr(orig, "forward_with_act_q") and callable(orig.forward_with_act_q))
        self.use_return_act_q_kw = self.has_act_q and _supports_return_act_q_kw(net)
        self.max_batch = max(1, int(max_batch))
        self.wait_s = max(0.0, float(wait_ms)) / 1000.0
        self.yield_s = max(0.0, float(yield_ms)) / 1000.0
        self.compiled = bool(compiled)
        self.gpu_lock = gpu_lock
        self.label = label
        self.stream = torch.cuda.Stream(device=dev) if dev.type == "cuda" else None
        self.q = queue.Queue()
        self._pending_req = None
        self._finish_q = queue.Queue(maxsize=1)
        self.stop_ev = threading.Event()
        self.reqs = 0
        self.gpu_batches = 0
        self.items = 0
        self._slot_idx = 0
        init_b = max(self.max_batch, 512)
        self.staging = [
            _PinnedStaging(
                init_b,
                111,
                64,
                self.trunk_dim,
                pin=(dev.type == "cuda"),
                obs_ver=self.obs_ver,
                has_act_q=self.has_act_q,
            )
            for _ in range(2)
        ]
        self.finisher = threading.Thread(target=self._finish_loop, daemon=True)
        self.finisher.start()
        self.worker = threading.Thread(target=self._loop, daemon=True)
        self.worker.start()

    def stop(self):
        self.stop_ev.set()
        self.q.put(None)
        self.worker.join(timeout=2.0)
        self._finish_q.put(None)
        self.finisher.join(timeout=2.0)

    def payload_bytes(self, B, w_e, w_a):
        return wire_payload_bytes(B, w_e, w_a, obs_ver=self.obs_ver)

    def enqueue_v2(self, req_id, B, w_e, w_a, need_h, mv, send_q):
        req = _Req(req_id, B, w_e, w_a, bool(need_h), unpack_v2(B, w_e, w_a, mv, obs_ver=self.obs_ver), send_q)
        self.q.put(req)

    def _run_superbatch(self, group):
        dev = self.dev
        nb = dev.type == "cuda"
        tot_B = sum(r.B for r in group)
        raw_e = max(r.w_e for r in group)
        raw_a = max(r.w_a for r in group)
        state_only = raw_a == 0

        max_b_bkt = _COMPILE_B_BUCKETS[-1]
        max_e_bkt = self.e_buckets[-1]
        max_a_bkt = _COMPILE_A_BUCKETS[-1]
        use_compiled = (
            self.compiled
            and tot_B <= max_b_bkt
            and raw_e <= max_e_bkt
            and raw_a <= max_a_bkt
        )
        if use_compiled:
            pad_B = _bucket_up(tot_B, _COMPILE_B_BUCKETS, max_b_bkt)
            max_e = _bucket_up_e(raw_e, self.e_buckets)
            max_a = 0 if state_only else _COMPILE_A_BUCKETS[0]
        elif nb:
            pad_B = tot_B
            max_e = _align_e_bf16(raw_e)
            max_a = 0 if state_only else ((raw_a + 7) // 8) * 8
        else:
            pad_B = tot_B
            max_e = max(1, raw_e)
            max_a = raw_a

        slot = self._slot_idx
        self._slot_idx ^= 1
        st = self.staging[slot]
        st.lock.acquire()
        st_handed_off = False
        try:
            g_t, ei_t, en_t, em_t, ri_t, rt_t, ai_t, ac_t, am_t, ae_t = st.slice_views(pad_B, max_e, max_a)
            out_l_t, out_aq_t = st.out_action_views(tot_B, raw_a)

            if len(group) > 1 or pad_B > tot_B or max_e > raw_e or max_a > raw_a:
                if pad_B > tot_B:
                    g_t[tot_B:].zero_()
                ei_t.zero_()
                en_t.zero_()
                em_t.zero_()
                ri_t.fill_(NO_ENT)
                rt_t.zero_()
                if max_a > 0:
                    ai_t.zero_()
                    ac_t.zero_()
                    am_t.zero_()
                    ae_t.fill_(NO_ENT)
                    if pad_B > tot_B:
                        am_t[tot_B:, 0] = True

            g_np = g_t.numpy()
            ei_np = ei_t.numpy()
            en_np = en_t.numpy()
            em_np = em_t.numpy()
            ri_np = ri_t.numpy()
            rt_np = rt_t.numpy()
            ai_np = ai_t.numpy() if max_a > 0 else None
            ac_np = ac_t.numpy() if max_a > 0 else None
            am_np = am_t.numpy() if max_a > 0 else None
            ae_np = ae_t.numpy() if max_a > 0 else None

            row = 0
            any_h = False
            for r in group:
                if r.need_h:
                    any_h = True
                g, ei, en, m_e, ri, rt, ai, ac, m_a, ae = r.arrs
                b0, b1 = row, row + r.B
                we, wa = r.w_e, r.w_a
                g_np[b0:b1] = g
                if we > 0:
                    ei_np[b0:b1, :we] = ei
                    en_np[b0:b1, :we] = en
                    em_np[b0:b1, :we] = m_e
                    ri_np[b0:b1, :we] = ri
                    rt_np[b0:b1, :we] = rt
                if wa > 0 and max_a > 0:
                    ai_np[b0:b1, :wa] = ai
                    ac_np[b0:b1, :wa] = ac
                    am_np[b0:b1, :wa] = m_a
                    ae_np[b0:b1, :wa] = ae
                elif max_a > 0:
                    # Mixed superbatch where one request had 0 actions and another had >0: keep col 0 valid to avoid NaN
                    am_np[b0:b1, 0] = True
                r.arrs = None
                row = b1

            in_dt = self.in_dtype

            def _enqueue_gpu():
                b = {
                    "glob": g_t.to(dev, dtype=in_dt, non_blocking=nb),
                    "ents": en_t.to(dev, dtype=in_dt, non_blocking=nb),
                    "ent_ids": ei_t.to(dev, dtype=torch.long, non_blocking=nb),
                    "ent_mask": em_t.to(dev, non_blocking=nb),
                    "ent_rel_idx": ri_t.to(dev, dtype=torch.long, non_blocking=nb),
                    "ent_rel_type": rt_t.to(dev, dtype=torch.long, non_blocking=nb),
                    "acts": ac_t.to(dev, dtype=in_dt, non_blocking=nb),
                    "act_ids": ai_t.to(dev, dtype=torch.long, non_blocking=nb),
                    "act_mask": am_t.to(dev, non_blocking=nb),
                    "act_ent_idx": ae_t.to(dev, dtype=torch.long, non_blocking=nb),
                }
                run_state = self.state_net if use_compiled else self.eager_state_net
                run_net = self.net if use_compiled else self.eager_net
                with torch.inference_mode(), torch.autocast("cuda", dtype=self.amp_dtype, enabled=self.amp):
                    if state_only:
                        v, h = run_state(b)
                        logits = None
                        act_q = None
                    elif self.use_return_act_q_kw:
                        logits, v, h, act_q = run_net(b, return_act_q=True)
                    elif self.has_act_q:
                        logits, v, h, act_q = run_net.forward_with_act_q(b)
                    else:
                        logits, v, h = run_net(b)
                        act_q = None

                v_gpu = hl_gauss_to_logit(v[:tot_B])
                st.out_v[:tot_B].copy_(v_gpu, non_blocking=nb)
                if not state_only and raw_a > 0 and out_l_t is not None:
                    out_l_t.copy_(logits[:tot_B, :raw_a].float(), non_blocking=nb)
                    if act_q is not None and out_aq_t is not None:
                        out_aq_t.copy_(act_q[:tot_B, :raw_a].to(torch.float16), non_blocking=nb)
                if any_h:
                    rtrunk = int(h.shape[1])
                    if rtrunk > st.out_h.shape[1]:
                        st.trunk_dim = rtrunk
                        st.out_h = st._mk((st.cap_b, rtrunk), torch.float32)
                    st.out_h[:tot_B, :rtrunk].copy_(h[:tot_B, :rtrunk].float(), non_blocking=nb)
                else:
                    rtrunk = 0

                if self.stream is not None:
                    ev = torch.cuda.Event()
                    ev.record(self.stream)
                    return ev, rtrunk
                return None, rtrunk

            if self.gpu_lock is not None:
                with self.gpu_lock:
                    if self.stream is not None:
                        with torch.cuda.stream(self.stream):
                            ev, rtrunk = _enqueue_gpu()
                    else:
                        ev, rtrunk = _enqueue_gpu()
            else:
                if self.stream is not None:
                    with torch.cuda.stream(self.stream):
                        ev, rtrunk = _enqueue_gpu()
                else:
                    ev, rtrunk = _enqueue_gpu()

            self.gpu_batches += 1
            self.reqs += len(group)
            self.items += tot_B

            st_handed_off = True
            self._finish_q.put((group, st, tot_B, raw_a, rtrunk, ev))
        finally:
            if not st_handed_off:
                st.lock.release()

    def _finish_loop(self):
        while True:
            item = self._finish_q.get()
            if item is None:
                break
            group, st, tot_B, raw_a, rtrunk, ev = item
            try:
                if ev is not None:
                    ev.synchronize()
                v_np = st.out_v[:tot_B].numpy()
                out_l_t, out_aq_t = st.out_action_views(tot_B, raw_a)
                logits_np = out_l_t.numpy() if out_l_t is not None else None
                aq_np = out_aq_t.numpy() if (self.has_act_q and out_aq_t is not None) else None
                h_np = st.out_h[:tot_B, :rtrunk].numpy() if rtrunk > 0 else None

                row = 0
                for r in group:
                    b0, b1 = row, row + r.B
                    v_b = np.ascontiguousarray(v_np[b0:b1]).tobytes()
                    if r.w_a > 0 and logits_np is not None:
                        l_b = np.ascontiguousarray(logits_np[b0:b1, : r.w_a]).tobytes()
                        aq_b = np.ascontiguousarray(aq_np[b0:b1, : r.w_a]).tobytes() if aq_np is not None else b""
                    else:
                        l_b = b""
                        aq_b = b""
                    if r.need_h and h_np is not None:
                        h_b = np.ascontiguousarray(h_np[b0:b1]).tobytes()
                        frame = struct.pack("<III", r.req_id, r.B, rtrunk) + v_b + l_b + aq_b + h_b
                    else:
                        frame = struct.pack("<III", r.req_id, r.B, 0) + v_b + l_b + aq_b
                    r.send_q.put(frame)
                    row = b1
            except Exception as e:
                import traceback
                traceback.print_exc()
                for r in group:
                    r.send_q.put(e)
            finally:
                st.lock.release()

    def _loop(self):
        coalesce_target = min(self.max_batch, 192)
        while not self.stop_ev.is_set():
            if self._pending_req is not None:
                first = self._pending_req
                self._pending_req = None
            else:
                first = self.q.get()
            if first is None:
                break
            group = [first]
            tot_B = first.B
            while tot_B < self.max_batch:
                try:
                    nxt = self.q.get_nowait()
                except queue.Empty:
                    break
                if nxt is None:
                    self.stop_ev.set()
                    break
                if tot_B + nxt.B > self.max_batch:
                    self._pending_req = nxt
                    break
                group.append(nxt)
                tot_B += nxt.B
            if self.wait_s > 0.0 and not self.stop_ev.is_set() and self._pending_req is None and tot_B < coalesce_target:
                deadline = time.perf_counter() + self.wait_s
                while tot_B < self.max_batch:
                    rem = deadline - time.perf_counter()
                    if rem <= 0.0:
                        break
                    try:
                        nxt = self.q.get(timeout=rem)
                    except queue.Empty:
                        break
                    if nxt is None:
                        self.stop_ev.set()
                        break
                    if tot_B + nxt.B > self.max_batch:
                        self._pending_req = nxt
                        break
                    group.append(nxt)
                    tot_B += nxt.B
                    if tot_B >= coalesce_target:
                        break
            try:
                self._run_superbatch(group)
                if self.yield_s > 0.0:
                    time.sleep(self.yield_s)
            except Exception as e:
                import traceback
                traceback.print_exc()
                for r in group:
                    r.send_q.put(e)


def _client_sender(conn, send_q):
    try:
        while True:
            item = send_q.get()
            if item is None:
                break
            if isinstance(item, Exception):
                try:
                    conn.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
                break
            conn.sendall(item)
    except (OSError, BrokenPipeError, ConnectionResetError):
        pass


def handle_client(conn, is_tcp, engine, handshake):
    send_q = queue.Queue()
    sender = threading.Thread(target=_client_sender, args=(conn, send_q), daemon=True)
    sender.start()
    try:
        if is_tcp:
            conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        send_q.put(handshake)
        while True:
            hdr = recv_exact(conn, 16)
            req_id, B, w_e, w_a, need_h = struct.unpack("<IIHHB3x", hdr)
            if B == 0:
                break
            payload_bytes = engine.payload_bytes(B, w_e, w_a)
            raw = recv_exact(conn, payload_bytes)
            engine.enqueue_v2(req_id, B, w_e, w_a, need_h, memoryview(raw), send_q)
    except (EOFError, ConnectionResetError, BrokenPipeError, OSError):
        pass
    except Exception:
        import traceback
        traceback.print_exc()
        sys.stdout.flush()
    finally:
        send_q.put(None)
        sender.join(timeout=2.0)
        if engine.gpu_batches > 0:
            tag = f"[{engine.label}] " if engine.label else ""
            print(
                f"INFER_SERVER {tag}client done: {engine.items} evals in {engine.gpu_batches} gpu_batches "
                f"({engine.reqs} reqs, avg_gpu_B={engine.items / engine.gpu_batches:.1f}, "
                f"coalesce={engine.reqs / engine.gpu_batches:.2f}x)",
                flush=True,
            )
        conn.close()


def _accept_loop(srv, is_tcp, engine, handshake):
    try:
        while True:
            conn, _ = srv.accept()
            threading.Thread(target=handle_client, args=(conn, is_tcp, engine, handshake), daemon=True).start()
    except OSError:
        pass


def _bind_tcp(host, port):
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind((host, port))
    actual_port = srv.getsockname()[1]
    srv.listen(128)
    return srv, actual_port


def _bind_unix(path):
    if not hasattr(socket, "AF_UNIX"):
        raise RuntimeError("AF_UNIX not supported on this platform")
    if os.path.exists(path):
        os.unlink(path)
    srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    srv.bind(path)
    srv.listen(128)
    return srv


def _prepare_model(net, dev, amp, do_compile):
    obs_ver = model_obs_ver(net)
    # Pack handshake first from exact fp32 weights before optional native BF16/FP16 inference conversion
    handshake = pack_handshake(net)
    _install_zero_act_fastpath(net)
    amp_on = bool(amp) and dev.type == "cuda"
    amp_dtype = (
        torch.bfloat16
        if (dev.type == "cuda" and torch.cuda.is_bf16_supported())
        else torch.float16
    )
    if amp_on:
        net = net.to(device=dev, dtype=amp_dtype).eval()
    else:
        net = net.to(device=dev).eval()
    orig = getattr(net, "_orig_mod", net)
    eager_state_net = _StateOnlyWrapper(orig).eval()
    # CPU graph capture (including the AOTAutograd parity check) does not use Triton.
    if do_compile and dev.type != "cpu":
        import importlib.util

        if importlib.util.find_spec("triton") is None:
            print(
                "INFER_SERVER compile skipped (triton not available on this platform); using aligned BF16 SDPA eager",
                flush=True,
            )
            do_compile = False
    if do_compile:
        _configure_dynamo_for_server()
        t_c0 = time.perf_counter()
        net = torch.compile(orig, mode="default", dynamic=False)
        state_net = torch.compile(eager_state_net, mode="default", dynamic=False)
        n_graphs = _warmup_compiled(net, state_net, dev, amp_on, amp_dtype, obs_ver=obs_ver)
        print(
            f"INFER_SERVER compiled {n_graphs} static (B,E,A) graphs (obs_v{obs_ver}) in {time.perf_counter() - t_c0:.2f}s",
            flush=True,
        )
    else:
        state_net = eager_state_net
    return net, handshake, state_net


def main():
    ap = argparse.ArgumentParser()
    src = ap.add_mutually_exclusive_group(required=True)
    src.add_argument("--dir", help="run folder with net.pt and arch.json")
    src.add_argument("--pmnet", help="exported .pmnet file to serve directly")
    src.add_argument(
        "--models",
        help="multi-model single-process spec: '18600=/path/ckpt0,18601=/path/ckpt1' or 'unix:/tmp/m0.sock=/path/ckpt0'",
    )
    src.add_argument(
        "--model-entry",
        action="append",
        help="repeatable multi-model endpoint=path entry (safe for Windows/spaces paths)",
    )
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=18400, help="TCP port (-1 to disable TCP when --unix is set)")
    ap.add_argument("--unix", default="", help="optional Unix domain socket path for zero-TCP-overhead IPC")
    ap.add_argument("--device", default="auto", choices=["auto", "cuda", "mps", "cpu"])
    ap.add_argument("--amp", type=int, default=1)
    ap.add_argument("--max-batch", type=int, default=512, help="max super-batch items across concurrent threads")
    ap.add_argument("--wait-ms", type=float, default=0.5, help="micro-batch coalescing window in ms")
    ap.add_argument("--yield-ms", type=float, default=0.0, help="sleep after each GPU superbatch to leave desktop GPU headroom")
    ap.add_argument("--low-priority", action="store_true", help="lower OS scheduling priority (IDLE_PRIORITY_CLASS / nice 19)")
    ap.add_argument(
        "--compile",
        action="store_true",
        help="opt-in static (B in {64,512}, E, A) torch.compile(dynamic=False) with eager outlier fallback",
    )
    args = ap.parse_args()

    if args.low_priority:
        if os.name == "nt":
            try:
                import ctypes
                ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(), 0x00000040)
            except Exception:
                pass
        elif hasattr(os, "nice"):
            try:
                os.nice(19)
            except OSError:
                pass

    torch.set_num_threads(1)

    dev = pick_device() if args.device == "auto" else torch.device(args.device)
    if dev.type == "cuda":
        torch.set_float32_matmul_precision("high")

    engines = []
    listeners = []
    unix_paths = []
    t0 = time.time()

    if args.models or args.model_entry:
        if args.model_entry:
            specs = [s.strip() for s in args.model_entry if s and s.strip()]
        else:
            specs = [s.strip() for s in args.models.replace(";", ",").split(",") if s.strip()]
        if not specs:
            raise ValueError("--models / --model-entry requires at least one endpoint=path entry")
        gpu_lock = threading.Lock() if len(specs) > 1 else None
        for idx, entry in enumerate(specs):
            ep, path = entry.split("=", 1)
            ep, path = ep.strip(), path.strip()
            net = load_any_model(path, dev)
            do_compile = bool(args.compile and dev.type == "cuda")
            net, handshake, state_net = _prepare_model(net, dev, args.amp, do_compile)
            eng = InferEngine(
                net,
                dev,
                bool(args.amp),
                max_batch=args.max_batch,
                wait_ms=args.wait_ms,
                yield_ms=args.yield_ms,
                compiled=do_compile,
                gpu_lock=gpu_lock,
                label=f"m{idx}",
                state_net=state_net,
            )
            engines.append(eng)
            if ep.startswith("unix://") or ep.startswith("unix:"):
                upath = ep[7:] if ep.startswith("unix://") else ep[5:]
                srv = _bind_unix(upath)
                unix_paths.append(upath)
                listeners.append((srv, False, eng, handshake))
                print(
                    f"INFER_SERVER ready unix://{upath} model={path} obs_v{eng.obs_ver} device={dev} amp={eng.amp} "
                    f"max_batch={args.max_batch} wait_ms={args.wait_ms} yield_ms={args.yield_ms} compile={do_compile}",
                    flush=True,
                )
            else:
                host, port_s = (ep.rsplit(":", 1) if ":" in ep else (args.host, ep))
                srv, actual_port = _bind_tcp(host, int(port_s))
                listeners.append((srv, True, eng, handshake))
                print(
                    f"INFER_SERVER ready tcp://{host}:{actual_port} model={path} obs_v{eng.obs_ver} device={dev} amp={eng.amp} "
                    f"max_batch={args.max_batch} wait_ms={args.wait_ms} yield_ms={args.yield_ms} compile={do_compile}",
                    flush=True,
                )
    else:
        net = load_pmnet(args.pmnet, dev) if args.pmnet else freeze_card_emb(load_dir(args.dir, dev).eval())
        do_compile = bool(args.compile and dev.type == "cuda")
        net, handshake, state_net = _prepare_model(net, dev, args.amp, do_compile)
        eng = InferEngine(
            net,
            dev,
            bool(args.amp),
            max_batch=args.max_batch,
            wait_ms=args.wait_ms,
            yield_ms=args.yield_ms,
            compiled=do_compile,
            state_net=state_net,
        )
        engines.append(eng)
        if args.port >= 0 or not args.unix:
            srv, actual_port = _bind_tcp(args.host, max(0, args.port))
            listeners.append((srv, True, eng, handshake))
            print(
                f"INFER_SERVER ready tcp://{args.host}:{actual_port} obs_v{eng.obs_ver} device={dev} amp={eng.amp} "
                f"max_batch={args.max_batch} wait_ms={args.wait_ms} compile={do_compile}",
                flush=True,
            )
        if args.unix:
            usock = _bind_unix(args.unix)
            unix_paths.append(args.unix)
            listeners.append((usock, False, eng, handshake))
            print(
                f"INFER_SERVER ready unix://{args.unix} obs_v{eng.obs_ver} device={dev} amp={eng.amp} "
                f"max_batch={args.max_batch} wait_ms={args.wait_ms} compile={do_compile}",
                flush=True,
            )

    accept_threads = []
    for srv, is_tcp, eng, hs in listeners:
        t = threading.Thread(target=_accept_loop, args=(srv, is_tcp, eng, hs), daemon=True)
        t.start()
        accept_threads.append(t)

    try:
        while True:
            time.sleep(3600.0)
    except KeyboardInterrupt:
        pass
    finally:
        for srv, _, _, _ in listeners:
            try:
                srv.close()
            except OSError:
                pass
        for upath in unix_paths:
            try:
                if os.path.exists(upath):
                    os.unlink(upath)
            except OSError:
                pass
        dt = max(time.time() - t0, 1e-6)
        tot_items = sum(e.items for e in engines)
        tot_batches = sum(e.gpu_batches for e in engines)
        for e in engines:
            e.stop()
        gb = max(tot_batches, 1)
        print(
            f"INFER_SERVER stopped: {tot_items} evals in {tot_batches} gpu_batches "
            f"(avg_gpu_B={tot_items / gb:.1f}, {tot_items / dt:.0f} eval/s)",
            flush=True,
        )


if __name__ == "__main__":
    main()
