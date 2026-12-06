"""The policy, value and belief network: the same as playmat-ai's `net.rs`, in PyTorch, plus a critic that sees the
opponent's hand (training only, never exported).

Shapes come from `obs.rs`: ENT_F entity features, GLOB_F global ones, ACT_F per action, BUCKETS card-name buckets.
"""

import json
import math
import struct

import torch
import torch.nn as nn
import torch.nn.functional as F
from torch.utils.checkpoint import checkpoint as _grad_checkpoint

ENT_F_V4 = 49
ENT_F_V5 = 65
ENT_F = 81
GLOB_F_V1 = 65
GLOB_F_V2 = 81
GLOB_F_V3 = 89
GLOB_F_V4 = 97
GLOB_F_V5 = 113
GLOB_F = 129
BELIEF_META_F_V4 = 8
BELIEF_META_F_V5 = 8
BELIEF_META_F = 12
ACT_F_V4 = 65
ACT_F_V5 = 77
ACT_F = 93
AUX_OUT_DIM = 8
REL_K = 3
BUCKETS = 4096
BUCKETS_32K = 32768
CARDTEXT_V2_DIM = 1088
CARDTEXT_V3_DIM = 1152
NUM_REL_TYPES = 4
NO_ENT = 255
_HAS_RMS_NORM = hasattr(F, "rms_norm")


def is_model_obsv6(net):
    orig = getattr(net, "_orig_mod", net)
    return (
        getattr(orig, "ent_f", ENT_F_V4) >= ENT_F
        or getattr(orig, "glob_f", GLOB_F_V4) >= GLOB_F
        or getattr(orig, "act_f", ACT_F_V4) >= ACT_F
    )


def is_model_obsv5(net):
    orig = getattr(net, "_orig_mod", net)
    return (
        not is_model_obsv6(orig)
        and (
            getattr(orig, "ent_f", ENT_F_V4) == ENT_F_V5
            or getattr(orig, "glob_f", GLOB_F_V4) == GLOB_F_V5
            or getattr(orig, "act_f", ACT_F_V4) == ACT_F_V5
        )
    )


def _fit_last_dim(x, target_dim):
    if x.shape[-1] == target_dim:
        return x
    if x.shape[-1] > target_dim:
        return x[..., :target_dim]
    return F.pad(x, (0, target_dim - x.shape[-1]))


class Net(nn.Module):
    def __init__(self, dim=16, ent=64, glob=64, trunk=128, act=64, belief=True, ent_f=ENT_F_V4, glob_f=GLOB_F_V4, act_f=ACT_F_V4):
        super().__init__()
        self.ent_f = int(ent_f)
        self.glob_f = int(glob_f)
        self.act_f = int(act_f)
        self.emb = nn.Embedding(BUCKETS, dim)
        self.ent1 = nn.Linear(dim + self.ent_f, ent)
        self.ent2 = nn.Linear(ent, ent)
        self.glob1 = nn.Linear(self.glob_f, glob)
        self.trunk1 = nn.Linear(2 * ent + glob, trunk)
        self.trunk2 = nn.Linear(trunk, trunk)
        self.value = nn.Linear(trunk, 1)
        self.act1 = nn.Linear(dim + self.act_f, act)
        self.act2 = nn.Linear(act, act)
        self.query = nn.Linear(trunk, act)
        self.abias = nn.Linear(act, 1)
        self.belief = nn.Linear(trunk, dim) if belief else None

    def pool(self, ids, feats, mask):
        """Entities [B, N] ids, [B, N, ent_f] feats, [B, N] mask -> [B, 2*ent] (mean, max; zeros when empty)"""
        x = torch.cat([self.emb(ids), _fit_last_dim(feats, self.ent_f)], -1)
        z = F.relu(self.ent2(F.relu(self.ent1(x))))
        m = mask.unsqueeze(-1).float()
        n = m.sum(1).clamp(min=1)
        mean = (z * m).sum(1) / n
        mx = torch.where(m > 0, z, torch.full_like(z, -1e9)).max(1).values
        mx = torch.where(m.sum(1) > 0, mx, torch.zeros_like(mx))
        return torch.cat([mean, mx], -1)

    def state(self, b):
        p = self.pool(b["ent_ids"], b["ents"], b["ent_mask"])
        g = F.relu(self.glob1(_fit_last_dim(b["glob"], self.glob_f)))
        return F.relu(self.trunk2(F.relu(self.trunk1(torch.cat([p, g], -1)))))

    def forward(self, b, return_vfeat=False, return_act_emb=False, detach_val=False):
        """-> logits [B, K] (masked to -inf past each row's actions), value logit [B], state h [B, trunk]"""
        h = self.state(b)
        v = self.value(h.detach() if detach_val else h).squeeze(-1)
        a = self.act2(F.relu(self.act1(torch.cat([self.emb(b["act_ids"]), _fit_last_dim(b["acts"], self.act_f)], -1))))
        q = self.query(h).unsqueeze(1)
        logits = (q * a).sum(-1) + self.abias(a).squeeze(-1)
        logits = logits.masked_fill(~b["act_mask"], -1e9)
        if return_act_emb:
            return logits, v, h, h, a
        if return_vfeat:
            return logits, v, h, h
        return logits, v, h

    def belief_logits(self, h, pool_ids, drop_salt=None, proj_text=None):
        """[B, trunk], [B, P] -> [B, P]"""
        q = self.belief(h).unsqueeze(1)
        return (q * self.emb(pool_ids)).sum(-1)


class Critic(nn.Module):
    """A value network that also sees the opponent's hand (PerfectDou's critic): training only"""

    def __init__(self, dim=16, ent=64, glob=64, trunk=128, ent_f=ENT_F, glob_f=GLOB_F):
        super().__init__()
        self.ent_f = int(ent_f)
        self.glob_f = int(glob_f)
        self.emb = nn.Embedding(BUCKETS, dim)
        self.ent1 = nn.Linear(dim + self.ent_f, ent)
        self.ent2 = nn.Linear(ent, ent)
        self.hid1 = nn.Linear(dim + self.ent_f, ent)
        self.hid2 = nn.Linear(ent, ent)
        self.glob1 = nn.Linear(self.glob_f, glob)
        self.trunk1 = nn.Linear(4 * ent + glob, trunk)
        self.trunk2 = nn.Linear(trunk, trunk)
        self.value = nn.Linear(trunk, 1)

    def _pool(self, l1, l2, ids, feats, mask):
        z = F.relu(l2(F.relu(l1(torch.cat([self.emb(ids), _fit_last_dim(feats, self.ent_f)], -1)))))
        m = mask.unsqueeze(-1).float()
        mean = (z * m).sum(1) / m.sum(1).clamp(min=1)
        mx = torch.where(m > 0, z, torch.full_like(z, -1e9)).max(1).values
        mx = torch.where(m.sum(1) > 0, mx, torch.zeros_like(mx))
        return torch.cat([mean, mx], -1)

    def forward(self, b):
        p = self._pool(self.ent1, self.ent2, b["ent_ids"], b["ents"], b["ent_mask"])
        q = self._pool(self.hid1, self.hid2, b["hid_ids"], b["hid"], b["hid_mask"])
        g = F.relu(self.glob1(_fit_last_dim(b["glob"], self.glob_f)))
        h = F.relu(self.trunk2(F.relu(self.trunk1(torch.cat([p, q, g], -1)))))
        return self.value(h).squeeze(-1)


class CardEmb(nn.Module):
    """The name embedding, plus (with `text`) a learned projection of the fixed card-text rows (`cardtext.py`):
    `weight[id] + text[id] @ proj`. `export` writes the sum as one table, so `net.rs` sees a plain embedding."""

    def __init__(self, dim, text=0):
        super().__init__()
        self.weight = nn.Parameter(torch.zeros(BUCKETS, dim))
        self.id_drop = 0.0
        if text:
            import os
            import numpy as np

            fname = "cardtext_sem.npy" if int(text) == 2 else "cardtext.npy"
            rows = np.load(os.path.join(os.path.dirname(os.path.abspath(__file__)), "data", fname))
            self.register_buffer("text", torch.from_numpy(rows.astype("float32")))
            self.proj = nn.Parameter(torch.zeros(rows.shape[1], dim))
        else:
            self.text = None

    def projected_text(self):
        return None if self.text is None else (self.text @ self.proj)

    @staticmethod
    def sample_salt(device):
        return torch.randint(0, 1 << 30, (1,), device=device, dtype=torch.int32)

    @staticmethod
    def _drop_scale_impl(ids, id_drop, dtype, salt=None):
        """Per-example, per-unique-card-ID inverted dropout mask (`E[scale] == 1.0`).
        Uses pure 32-bit Murmur3 fmix32 integer ops so torch.compile / Triton never
        emits out-of-range int64 scalar literals when fusing with int32 arange."""
        thresh = int(round(float(id_drop) * 16777216.0))
        if thresh <= 0:
            return None
        if thresh >= 16777216:
            return torch.zeros(ids.shape + (1,), device=ids.device, dtype=dtype)
        s = CardEmb.sample_salt(ids.device) if salt is None else salt.to(device=ids.device, dtype=torch.int32)
        ids_i32 = ids.to(torch.int32)
        if ids_i32.ndim >= 2:
            row_shape = (ids_i32.shape[0],) + (1,) * (ids_i32.ndim - 1)
            row = torch.arange(ids_i32.shape[0], device=ids.device, dtype=torch.int32).view(row_shape)
        else:
            row = 0
        # 32-bit Murmur3 fmix32 hash of (salt, example_row, card_id) so every occurrence of a card in one state shares one draw
        x = s ^ (row * -1640531527) ^ (ids_i32 * 1597334677)
        x = (x ^ ((x >> 16) & 0xFFFF)) * -2048144789
        x = (x ^ ((x >> 13) & 0x7FFFF)) * -1028477387
        x = x ^ ((x >> 16) & 0xFFFF)
        u24 = x & 0xFFFFFF
        inv_keep = 16777216.0 / float(16777216 - thresh)
        return (u24 >= thresh).to(dtype).unsqueeze(-1) * inv_keep

    def _drop_scale(self, ids, dtype, salt=None):
        return self._drop_scale_impl(ids, self.id_drop, dtype, salt=salt)

    def table(self):
        return self.weight if self.text is None else self.weight + self.text @ self.proj

    def forward(self, ids, salt=None, proj_text=None):
        w = F.embedding(ids, self.weight)
        if self.text is None:
            return w
        if self.training and self.id_drop > 0.0:
            scale = self._drop_scale(ids, w.dtype, salt=salt)
            if scale is not None:
                w = w * scale
        pt = (self.text @ self.proj) if proj_text is None else proj_text
        return w + F.embedding(ids, pt)


class AuxHead(nn.Module):
    """Training-only KataGo-style auxiliary positional head; never exported.
    Predicts up to 8 dense targets: [turns_left, final_life_diff, next_life_delta, next_board_delta,
    lethal_2t, next_mana_delta, outcome_margin, opp_mana_board_jump]."""

    def __init__(self, in_dim, hidden=192, out_dim=AUX_OUT_DIM):
        super().__init__()
        self.out_dim = int(out_dim)
        self.fc1 = nn.Linear(in_dim, hidden)
        self.fc2 = nn.Linear(hidden, self.out_dim)

    def forward(self, x):
        return self.fc2(F.gelu(self.fc1(x)))


class ThreatHead(nn.Module):
    """Training-only hidden-hand threat BCE auxiliary head (`belief_meta.f16`, 8 or 12 targets); never exported."""

    def __init__(self, in_f, out_dim=BELIEF_META_F):
        super().__init__()
        self.out_dim = int(out_dim)
        self.net = nn.Sequential(nn.Linear(in_f, 128), nn.GELU(), nn.Linear(128, self.out_dim))

    def forward(self, h):
        return self.net(h)


class ActQHead(nn.Module):
    """Training-only per-action Q-value head for v3 shards (`act_q.f16`); never exported."""

    def __init__(self, in_dim, hidden=128):
        super().__init__()
        self.fc1 = nn.Linear(in_dim, hidden)
        self.fc2 = nn.Linear(hidden, 1)

    def forward(self, a):
        return self.fc2(F.gelu(self.fc1(a))).squeeze(-1)


def _gelu(x):
    return F.gelu(x, approximate="tanh")




_HL_EDGES_CACHE = {}
_HL_CENTERS_CACHE = {}


def _is_compiling():
    comp = getattr(torch, "compiler", None)
    return bool(comp is not None and hasattr(comp, "is_compiling") and comp.is_compiling())


def hl_gauss_targets(z, n_bins=21, sigma_ratio=0.75):
    """Exact HL-Gauss categorical target distribution over [0, 1] via Gaussian CDF differences (Stop Regressing, ICML 2024)."""
    if _is_compiling():
        edges = torch.linspace(0.0, 1.0, n_bins + 1, device=z.device, dtype=torch.float32)
    else:
        key = (z.device, int(n_bins))
        edges = _HL_EDGES_CACHE.get(key)
        if edges is None:
            edges = torch.linspace(0.0, 1.0, n_bins + 1, device=z.device, dtype=torch.float32)
            _HL_EDGES_CACHE[key] = edges
    sigma = float(sigma_ratio) / float(n_bins - 1)
    zc = z.float().clamp(0.0, 1.0).unsqueeze(-1)
    cdf = 0.5 * (1.0 + torch.erf((edges.unsqueeze(0) - zc) / (sigma * (2.0 ** 0.5))))
    p = (cdf[..., 1:] - cdf[..., :-1]).clamp(min=0.0)
    return p / p.sum(dim=-1, keepdim=True).clamp(min=1e-8)


def hl_gauss_mean(v_logits):
    """Expected value in (0, 1) from HL-Gauss categorical value logits [B, K], or sigmoid(v) for scalar [B]."""
    if v_logits.ndim == 1:
        return torch.sigmoid(v_logits.float())
    k = v_logits.shape[-1]
    if _is_compiling():
        centers = torch.linspace(0.0, 1.0, k, device=v_logits.device, dtype=torch.float32)
    else:
        key = (v_logits.device, int(k))
        centers = _HL_CENTERS_CACHE.get(key)
        if centers is None:
            centers = torch.linspace(0.0, 1.0, k, device=v_logits.device, dtype=torch.float32)
            _HL_CENTERS_CACHE[key] = centers
    probs = F.softmax(v_logits.float(), dim=-1)
    return (probs * centers).sum(dim=-1)


def hl_gauss_to_logit(v_logits):
    """Converts HL-Gauss [B, K] value logits to equivalent scalar logit ln(mu/(1-mu)) for Rust/infer_server."""
    if v_logits.ndim == 1:
        return v_logits.float()
    mu = hl_gauss_mean(v_logits).clamp(1e-5, 1.0 - 1e-5)
    return torch.log(mu / (1.0 - mu))


class Tx(nn.Module):
    """The transformer network (#400 R2): a global token and one token per entity through `layers` pre-norm
    self-attention blocks; each candidate attends to the tokens once. Same outputs as `Net`. `net.rs` (`Tx`) runs it
    in plain Rust; everything here is written out by hand so the two match exactly.

    Optional extensions (all default off so older checkpoints load identically):
    - `val_mlp=1`: dedicated 2-layer value MLP reading `[t[:, 0], mean_ent, max_ent, glob]` with LayerNorm & dropout
    - `gelu=1`: tanh-approximated GELU instead of ReLU in FFN / trunk / value layers
    - `drop`: training-only dropout rate in transformer blocks (0.0 at eval/export)
    """

    def __init__(
        self,
        d=128,
        heads=4,
        layers=3,
        ff=256,
        dim=32,
        trunk=128,
        text=0,
        val_mlp=0,
        val_bins=1,
        gelu=0,
        glob_f=GLOB_F_V1,
        rel=0,
        act_ent=0,
        threat_head=0,
        drop=0.0,
    ):
        super().__init__()
        self.cfg = {"d": d, "heads": heads, "layers": layers, "ff": ff, "dim": dim, "trunk": trunk}
        if text:
            self.cfg["text"] = int(text)
        if val_mlp:
            self.cfg["val_mlp"] = 1
        if int(val_bins) > 1:
            self.cfg["val_bins"] = int(val_bins)
        if gelu:
            self.cfg["gelu"] = 1
        if int(glob_f) != GLOB_F_V1:
            self.cfg["glob_f"] = int(glob_f)
        if rel:
            self.cfg["rel"] = 1
        if act_ent:
            self.cfg["act_ent"] = 1
        if threat_head:
            self.cfg["threat_head"] = 1
        self.heads = heads
        self.d = d
        self.glob_f = int(glob_f)
        self.val_mlp = bool(val_mlp)
        self.val_bins = int(val_bins)
        self.use_gelu = bool(gelu)
        self.use_rel = bool(rel)
        self.act_ent = bool(act_ent)
        self.drop = nn.Dropout(drop) if drop > 0 else nn.Identity()
        self.emb = CardEmb(dim, int(text))
        self.ent_in = nn.Linear(dim + ENT_F_V4, d)
        self.glob_in = nn.Linear(self.glob_f, d)
        self.rel_bias = nn.Parameter(torch.zeros(2 * NUM_REL_TYPES, heads)) if self.use_rel else None
        self.blocks = nn.ModuleList()
        for _ in range(layers):
            b = nn.Module()
            b.ln1, b.qkv, b.out = nn.LayerNorm(d), nn.Linear(d, 3 * d), nn.Linear(d, d)
            b.ln2, b.ff1, b.ff2 = nn.LayerNorm(d), nn.Linear(d, ff), nn.Linear(ff, d)
            self.blocks.append(b)
        self.ln_f = nn.LayerNorm(d)
        self.trunk1 = nn.Linear(2 * d, trunk)
        if self.val_mlp:
            v_in = 3 * d + self.glob_f
            self.val_ln = nn.LayerNorm(v_in)
            self.val_fc1 = nn.Linear(v_in, trunk)
            self.val_drop = nn.Dropout(0.3)
            self.val_fc2 = nn.Linear(trunk, self.val_bins)
            self.value = None
        else:
            self.value = nn.Linear(trunk, 1)
        self.belief = nn.Linear(trunk, dim)
        self.threat = nn.Linear(trunk, BELIEF_META_F_V4) if threat_head else None
        self.act_in = nn.Linear(dim + ACT_F_V4 + (d if self.act_ent else 0), d)
        self.act_ln = nn.LayerNorm(d)
        self.act_q, self.act_kv, self.act_o = nn.Linear(d, d), nn.Linear(d, 2 * d), nn.Linear(d, d)
        self.act_ff = nn.Linear(d, d)
        self.query = nn.Linear(trunk, d)
        self.abias = nn.Linear(d, 1)

    def _act(self, x):
        return _gelu(x) if self.use_gelu else F.relu(x)

    def _glob(self, g):
        return _fit_last_dim(g, self.glob_f)

    def _build_attn_bias(self, b, mask, dtype):
        if self.rel_bias is None or "ent_rel_idx" not in b or "ent_rel_type" not in b:
            return mask[:, None, None, :]
        B, T = mask.shape
        ne = T - 1
        if ne <= 0:
            return mask[:, None, None, :]
        ri = b["ent_rel_idx"]
        rt = b["ent_rel_type"]
        if ri.ndim == 3:
            ri = ri[..., 0]
            rt = rt[..., 0]
        ri = ri.long()
        rt = rt.long()
        em = b["ent_mask"]
        ri_safe = ri.clamp(0, ne - 1)
        valid = em & (rt >= 1) & (rt <= NUM_REL_TYPES) & (ri >= 0) & (ri < ne) & em.gather(1, ri_safe)
        r_safe = (rt - 1).clamp(0, NUM_REL_TYPES - 1)
        rb = self.rel_bias.to(dtype)
        vmask = valid.to(dtype).unsqueeze(1)
        src_fwd = F.embedding(r_safe, rb[:NUM_REL_TYPES]).permute(0, 2, 1) * vmask
        src_rev = F.embedding(r_safe, rb[NUM_REL_TYPES:]).permute(0, 2, 1) * vmask
        ei_idx = torch.arange(1, T, device=mask.device, dtype=torch.long).unsqueeze(0)
        ti_idx = 1 + ri_safe
        flat_fwd = (ei_idx * T + ti_idx).unsqueeze(1).expand(B, self.heads, ne)
        flat_rev = (ti_idx * T + ei_idx).unsqueeze(1).expand(B, self.heads, ne)
        bias_flat = torch.zeros((B, self.heads, T * T), device=mask.device, dtype=dtype)
        bias_flat = bias_flat.scatter_add(2, torch.cat([flat_fwd, flat_rev], dim=2), torch.cat([src_fwd, src_rev], dim=2))
        return bias_flat.view(B, self.heads, T, T).masked_fill(~mask[:, None, None, :], float("-inf"))

    def _attend(self, q, k, v, attn_mask):
        """q [B, Q, d], k/v [B, T, d], attn_mask [B, 1/H, 1/Q, T] -> [B, Q, d], `heads` heads"""
        B, Q, D = q.shape
        T = k.shape[1]
        h, hd = self.heads, D // self.heads
        q = q.view(B, Q, h, hd).transpose(1, 2)
        k = k.view(B, T, h, hd).transpose(1, 2)
        v = v.view(B, T, h, hd).transpose(1, 2)
        if attn_mask is not None and attn_mask.is_floating_point() and attn_mask.dtype != q.dtype:
            attn_mask = attn_mask.to(q.dtype)
        out = F.scaled_dot_product_attention(q, k, v, attn_mask=attn_mask)
        return out.transpose(1, 2).reshape(B, Q, D)

    def _emb_ctx(self, b, drop_salt=None, proj_text=None):
        if drop_salt is None:
            drop_salt = b.get("_drop_salt")
        if drop_salt is None and self.training and self.emb.text is not None and self.emb.id_drop > 0.0:
            drop_salt = self.emb.sample_salt(b["ent_ids"].device)
        if proj_text is None and self.emb.text is not None:
            proj_text = self.emb.projected_text()
        return drop_salt, proj_text

    def tokens(self, b, drop_salt=None, proj_text=None):
        """-> tokens [B, 1+N, d] after the blocks (normed), mask [B, 1+N]"""
        drop_salt, proj_text = self._emb_ctx(b, drop_salt=drop_salt, proj_text=proj_text)
        g = self.glob_in(self._glob(b["glob"])).unsqueeze(1)
        e_feats = _fit_last_dim(b["ents"], ENT_F_V4)
        e = self.ent_in(torch.cat([self.emb(b["ent_ids"], salt=drop_salt, proj_text=proj_text), e_feats], -1))
        x = torch.cat([g, e], 1)
        mask = torch.cat([torch.ones_like(b["ent_mask"][:, :1]), b["ent_mask"]], 1)
        attn_mask = self._build_attn_bias(b, mask, x.dtype)
        for blk in self.blocks:
            y = blk.ln1(x)
            q, k, v = blk.qkv(y).chunk(3, -1)
            x = x + self.drop(blk.out(self._attend(q, k, v, attn_mask)))
            x = x + self.drop(blk.ff2(self._act(blk.ff1(blk.ln2(x)))))
        return self.ln_f(x), mask

    def _pool_val_features(self, t, mask, glob):
        m = mask[:, 1:].unsqueeze(-1).float()
        ent_t = t[:, 1:]
        mean = (ent_t * m).sum(1) / m.sum(1).clamp(min=1)
        mx = torch.where(m > 0, ent_t, torch.full_like(ent_t, -1e9)).max(1).values
        mx = torch.where(m.sum(1) > 0, mx, torch.zeros_like(mx))
        return torch.cat([t[:, 0], mean, mx, self._glob(glob)], -1), mean

    def state_tokens(self, b):
        t, mask = self.tokens(b)
        m = mask[:, 1:].unsqueeze(-1).float()
        mean = (t[:, 1:] * m).sum(1) / m.sum(1).clamp(min=1)
        h = self._act(self.trunk1(torch.cat([t[:, 0], mean], -1)))
        return h, t, mask

    def state(self, b):
        return self.state_tokens(b)[0]

    def forward(self, b, return_vfeat=False, return_act_emb=False, detach_val=False):
        drop_salt, proj_text = self._emb_ctx(b)
        t, mask = self.tokens(b, drop_salt=drop_salt, proj_text=proj_text)
        vfeat, mean = self._pool_val_features(t, mask, b["glob"])
        h = self._act(self.trunk1(torch.cat([t[:, 0], mean], -1)))
        if self.val_mlp:
            vf = vfeat.detach() if detach_val else vfeat
            vh = self.val_drop(self._act(self.val_fc1(self.val_ln(vf))))
            v_raw = self.val_fc2(vh)
            v = v_raw.squeeze(-1) if self.val_bins == 1 else v_raw
        else:
            v = self.value(h.detach() if detach_val else h).squeeze(-1)
        act_emb_in = self.emb(b["act_ids"], salt=drop_salt, proj_text=proj_text)
        a_feats = _fit_last_dim(b["acts"], ACT_F_V4)
        if self.act_ent:
            B, na = b["act_ids"].shape
            ne = t.shape[1] - 1
            if ne > 0 and "act_ent_idx" in b:
                ae = b["act_ent_idx"].long()
                ae_valid = (ae < ne) & b["act_mask"]
                ae_safe = ae.clamp(0, ne - 1)
                ctx = t[:, 1:].gather(1, ae_safe.unsqueeze(-1).expand(-1, -1, self.d))
                ctx = ctx * ae_valid.unsqueeze(-1).to(ctx.dtype)
            else:
                ctx = torch.zeros((B, na, self.d), device=t.device, dtype=t.dtype)
            a_feat = torch.cat([act_emb_in, a_feats, ctx], -1)
        else:
            a_feat = torch.cat([act_emb_in, a_feats], -1)
        a = self.act_in(a_feat)
        k, vv = self.act_kv(t).chunk(2, -1)
        a = a + self.act_o(self._attend(self.act_q(self.act_ln(a)), k, vv, mask[:, None, None, :]))
        a = a + self._act(self.act_ff(a))
        logits = (self.query(h).unsqueeze(1) * a).sum(-1) + self.abias(a).squeeze(-1)
        logits = logits.masked_fill(~b["act_mask"], -1e9)
        if return_act_emb:
            return logits, v, h, vfeat, a
        if return_vfeat:
            return logits, v, h, vfeat
        return logits, v, h

    def belief_logits(self, h, pool_ids, drop_salt=None, proj_text=None):
        return (self.belief(h).unsqueeze(1) * self.emb(pool_ids, salt=drop_salt, proj_text=proj_text)).sum(-1)


class RMSNorm(nn.Module):
    def __init__(self, dim, eps=1e-6):
        super().__init__()
        self.dim = int(dim)
        self.eps = float(eps)
        self.weight = nn.Parameter(torch.ones(self.dim))

    def reset_parameters(self):
        nn.init.ones_(self.weight)

    def forward(self, x):
        w = self.weight if self.weight.dtype == x.dtype else self.weight.to(x.dtype)
        if _HAS_RMS_NORM:
            return F.rms_norm(x, (self.dim,), w, self.eps)
        rms = torch.rsqrt(x.float().pow(2).mean(dim=-1, keepdim=True) + self.eps).to(x.dtype)
        return x * rms * w


class SwiGLU(nn.Module):
    def __init__(self, d, ff, drop=0.0):
        super().__init__()
        self.w12 = nn.Linear(d, 2 * ff, bias=False)
        self.w3 = nn.Linear(ff, d, bias=False)
        self.drop = nn.Dropout(drop) if drop > 0 else nn.Identity()

    def forward(self, x):
        g, u = self.w12(x).chunk(2, dim=-1)
        return self.drop(self.w3(F.silu(g) * u))


def _resolve_cardtext_v2_path(buckets, cardtext_path=None, text_dim=CARDTEXT_V2_DIM):
    import os

    here = os.path.dirname(os.path.abspath(__file__))
    if cardtext_path:
        base = os.path.basename(cardtext_path)
        cands = [
            cardtext_path,
            os.path.join(here, "data", cardtext_path),
            os.path.join(here, "data", base),
            os.path.join(here, "..", "..", "cardtext", base),
            os.path.join("/content/playmat/cardtext", base),
            os.path.join("/tmp/playmat_train/cardtext", base),
        ]
        for p in cands:
            if os.path.exists(p):
                return os.path.abspath(p)
        raise FileNotFoundError(f"cardtext file not found: {cardtext_path} (searched {cands})")
    ver = "v3" if int(text_dim) == CARDTEXT_V3_DIM else "v2"
    suf = "32k" if int(buckets) == BUCKETS_32K else "4k"
    fname = f"cardtext_{ver}_{suf}.npy"
    for p in (
        os.path.join(here, "data", fname),
        os.path.join(here, "..", "..", "cardtext", fname),
        os.path.join("/content/playmat/cardtext", fname),
        os.path.join("/tmp/playmat_train/cardtext", fname),
    ):
        if os.path.exists(p):
            return os.path.abspath(p)
    return None


def _maybe_backfill_legacy_4k_rows(text_t, text_dim, sibling_dir=None):
    """Ensures `text_t[16485..=20579]` (`LEGACY_4K_BASE_32K + 1..4095`) holds bucket-averaged 4k card-text rows
    even when loading an older un-backfilled `cardtext_v2_32k.npy` or Phase 7 Wave 3 checkpoint."""
    import os

    if text_t is None or text_t.shape[0] != BUCKETS_32K:
        return
    lo = 16485
    hi = 16484 + BUCKETS  # 20580
    if float(text_t[lo:hi].abs().max().item()) > 1e-8:
        return
    p4 = None
    if sibling_dir:
        fnames = ("cardtext_v3_4k.npy", "cardtext_v2_4k.npy") if int(text_dim) == CARDTEXT_V3_DIM else ("cardtext_v2_4k.npy",)
        for fn in fnames:
            cand = os.path.join(sibling_dir, fn)
            if os.path.exists(cand):
                p4 = cand
                break
    if p4 is None:
        p4 = _resolve_cardtext_v2_path(BUCKETS, cardtext_path=None, text_dim=text_dim)
    if p4 is None and int(text_dim) == CARDTEXT_V3_DIM:
        p4 = _resolve_cardtext_v2_path(BUCKETS, cardtext_path=None, text_dim=CARDTEXT_V2_DIM)
    if p4 is None:
        return
    import numpy as np

    r4 = np.load(p4).astype("float32")
    w = min(r4.shape[1], text_t.shape[1])
    with torch.no_grad():
        text_t[lo:hi, :w].copy_(torch.from_numpy(r4[1:BUCKETS, :w]).to(device=text_t.device, dtype=text_t.dtype))


class CardEmbV2(nn.Module):
    """Full-sheet card encoder (`TxV2` 1088d & `TxV3` 1152d):
    2-layer SwiGLU `CardAdapter(text -> adapter_hidden -> d_card)` + zero-init residual `emb_id [buckets, d_card]`
    with per-example, per-unique-card-ID inverted dropout (`p=0.50`). `freeze_for_inference()` folds `CardAdapter(text) + emb_id`
    into a static `[buckets, d_card]` lookup table at server startup (`0` runtime adapter FLOPs)."""

    def __init__(
        self,
        buckets=BUCKETS_32K,
        d_card=256,
        adapter_hidden=384,
        text_dim=CARDTEXT_V2_DIM,
        cardtext_path=None,
        id_drop=0.50,
    ):
        super().__init__()
        import numpy as np

        self.buckets = int(buckets)
        self.d_card = int(d_card)
        self.adapter_hidden = int(adapter_hidden)
        self.text_dim = int(text_dim)
        self.id_drop = float(id_drop)
        self._frozen = False

        if cardtext_path == "__frozen__":
            self.text = None
            self.norm = None
            self.w12 = None
            self.w3 = None
            self.emb_id = nn.Parameter(torch.zeros(self.buckets, self.d_card))
            self._frozen = True
            return

        resolved = _resolve_cardtext_v2_path(self.buckets, cardtext_path, text_dim=self.text_dim)
        if resolved is not None:
            rows = np.load(resolved).astype("float32")
            if rows.shape[0] != self.buckets:
                raise ValueError(f"cardtext buckets {rows.shape[0]} != expected {self.buckets} ({resolved})")
            if rows.shape[1] < self.text_dim:
                pad_c = np.zeros((self.buckets, self.text_dim - rows.shape[1]), dtype="float32")
                rows = np.concatenate([rows, pad_c], axis=1)
            elif rows.shape[1] > self.text_dim:
                rows = rows[:, : self.text_dim]
            text_t = torch.from_numpy(rows)
            if self.buckets == BUCKETS_32K:
                import os as _os

                _maybe_backfill_legacy_4k_rows(text_t, self.text_dim, sibling_dir=_os.path.dirname(_os.path.abspath(resolved)))
        else:
            text_t = torch.zeros((self.buckets, self.text_dim), dtype=torch.float32)
        self.register_buffer("text", text_t)
        self.norm = RMSNorm(self.text_dim)
        self.w12 = nn.Linear(self.text_dim, 2 * self.adapter_hidden, bias=False)
        self.w3 = nn.Linear(self.adapter_hidden, self.d_card, bias=False)
        self.emb_id = nn.Parameter(torch.zeros(self.buckets, self.d_card))

    @staticmethod
    def sample_salt(device):
        return CardEmb.sample_salt(device)

    def _drop_scale(self, ids, dtype, salt=None):
        return CardEmb._drop_scale_impl(ids, self.id_drop, dtype, salt=salt)

    def _norm_text(self, dtype=None):
        dt = dtype
        if dt is None:
            if self.text.is_cuda and torch.is_autocast_enabled():
                dt = torch.get_autocast_gpu_dtype()
            else:
                dt = self.text.dtype
        txt = self.text if self.text.dtype == dt else self.text.to(dt)
        if self.text_dim <= CARDTEXT_V2_DIM:
            return self.norm(txt)
        x_base = txt[:, :CARDTEXT_V2_DIM]
        x_ext = txt[:, CARDTEXT_V2_DIM:]
        w = self.norm.weight if self.norm.weight.dtype == dt else self.norm.weight.to(dt)
        if _HAS_RMS_NORM:
            nb = F.rms_norm(x_base, (CARDTEXT_V2_DIM,), w[:CARDTEXT_V2_DIM], self.norm.eps)
        else:
            rms = torch.rsqrt(x_base.float().pow(2).mean(dim=-1, keepdim=True) + self.norm.eps).to(dt)
            nb = x_base * rms * w[:CARDTEXT_V2_DIM]
        return torch.cat([nb, x_ext * w[CARDTEXT_V2_DIM:]], dim=-1)

    def projected_text(self, dtype=None):
        if self._frozen or self.text is None:
            return None
        g, u = self.w12(self._norm_text(dtype=dtype)).chunk(2, dim=-1)
        return self.w3(F.silu(g) * u)

    def table(self):
        if self._frozen or self.text is None:
            return self.emb_id
        return self.emb_id + self.projected_text()

    def freeze_for_inference(self):
        if not self._frozen:
            with torch.no_grad():
                folded = self.table().detach().float().clone()
                self.emb_id = nn.Parameter(folded, requires_grad=False)
                self.text = None
                self.norm = None
                self.w12 = None
                self.w3 = None
                self._frozen = True
        return self

    def forward(self, ids, salt=None, proj_text=None):
        if self._frozen or self.text is None:
            return F.embedding(ids, self.emb_id)
        w = F.embedding(ids, self.emb_id)
        if self.training and self.id_drop > 0.0:
            scale = self._drop_scale(ids, w.dtype, salt=salt)
            if scale is not None:
                w = w * scale
        pt = self.projected_text() if proj_text is None else proj_text
        return w + F.embedding(ids, pt)


TXV2_PRESETS = {
    "txv2-28m": {
        "d": 384,
        "heads": 6,
        "layers": 10,
        "ff": 1024,
        "d_card": 256,
        "text_dim": CARDTEXT_V2_DIM,
        "act_layers": 2,
        "pool_queries": 4,
        "val_bins": 51,
        "ent_f": ENT_F_V5,
        "act_f": ACT_F_V5,
        "glob_f": GLOB_F_V5,
        "rel_k": REL_K,
        "threat_dim": BELIEF_META_F_V5,
    },
    "txv2-51m": {
        "d": 512,
        "heads": 8,
        "layers": 10,
        "ff": 1536,
        "d_card": 256,
        "text_dim": CARDTEXT_V2_DIM,
        "act_layers": 2,
        "pool_queries": 4,
        "val_bins": 51,
        "ent_f": ENT_F_V5,
        "act_f": ACT_F_V5,
        "glob_f": GLOB_F_V5,
        "rel_k": REL_K,
        "threat_dim": BELIEF_META_F_V5,
    },
    "oracle-txv2-58m": {
        "d": 512,
        "heads": 8,
        "layers": 12,
        "ff": 1536,
        "d_card": 256,
        "text_dim": CARDTEXT_V2_DIM,
        "act_layers": 2,
        "pool_queries": 4,
        "val_bins": 51,
        "ent_f": ENT_F_V5,
        "act_f": ACT_F_V5,
        "glob_f": GLOB_F_V5,
        "rel_k": REL_K,
        "threat_dim": BELIEF_META_F_V5,
    },
}

TXV3_PRESETS = {
    "txv3-40m": {
        "d": 384,
        "heads": 6,
        "layers": 12,
        "ff": 1024,
        "d_card": 256,
        "text_dim": CARDTEXT_V3_DIM,
        "act_layers": 2,
        "pool_queries": 8,
        "val_bins": 51,
        "ent_f": ENT_F,
        "act_f": ACT_F,
        "glob_f": GLOB_F,
        "rel_k": REL_K,
        "threat_dim": BELIEF_META_F,
    },
    "txv3-85m": {
        "d": 512,
        "heads": 8,
        "layers": 16,
        "ff": 1536,
        "d_card": 256,
        "text_dim": CARDTEXT_V3_DIM,
        "act_layers": 3,
        "pool_queries": 8,
        "val_bins": 51,
        "ent_f": ENT_F,
        "act_f": ACT_F,
        "glob_f": GLOB_F,
        "rel_k": REL_K,
        "threat_dim": BELIEF_META_F,
    },
    "oracle-txv3-92m": {
        "d": 512,
        "heads": 8,
        "layers": 18,
        "ff": 1536,
        "d_card": 256,
        "text_dim": CARDTEXT_V3_DIM,
        "act_layers": 3,
        "pool_queries": 8,
        "val_bins": 51,
        "ent_f": ENT_F,
        "act_f": ACT_F,
        "glob_f": GLOB_F,
        "rel_k": REL_K,
        "threat_dim": BELIEF_META_F,
    },
    "txv3-99m": {
        "d": 640,
        "heads": 10,
        "layers": 12,
        "ff": 1792,
        "d_card": 320,
        "text_dim": CARDTEXT_V3_DIM,
        "act_layers": 3,
        "pool_queries": 8,
        "val_bins": 51,
        "ent_f": ENT_F,
        "act_f": ACT_F,
        "glob_f": GLOB_F,
        "rel_k": REL_K,
        "threat_dim": BELIEF_META_F,
    },
}


class TxV2(nn.Module):
    """Phase 7 TensorCore-aligned (`head_dim = 64`) Transformer architecture:
    - `CardEmbV2`: 2-layer SwiGLU `CardAdapter` (`1088d -> d -> d_card`) + zero-init `emb_id` (`4096` or `32768` buckets)
    - Pre-RMSNorm + per-head QK-Norm + SwiGLU FFN encoder blocks + zero-sync `scatter_add` relational attention bias (`rel_k=1` or `3`)
    - Multi-Query Attention Pooling (`K=4`: `[self_board, opp_board, hand_stack, combat_race]`) -> trunk `h [B, d]`
    - 2-Layer Comparative Action Decoder (Cross-Attn to state + Candidate-to-Candidate Self-Attn + SwiGLU FFN)
    - Distributional `HL-Gauss` Value Head (`val_bins=51`), `belief` (`Linear(d, d_card)` + `belief_bias`), `threat` (`Linear(d, 8/12)`),
      and exported `act_q_head` (`Linear(d, 1)`) via `forward_with_act_q(b)`."""

    def __init__(
        self,
        d=384,
        heads=6,
        layers=10,
        ff=1024,
        buckets=BUCKETS_32K,
        d_card=256,
        text_dim=None,
        act_layers=2,
        pool_queries=4,
        val_bins=51,
        ent_f=None,
        act_f=None,
        glob_f=None,
        rel=1,
        rel_k=None,
        act_ent=1,
        threat_dim=None,
        dueling_act_q=0,
        belief_bias_init=-2.725,
        grad_ckpt=0,
        drop=0.0,
        val_drop=0.10,
        val_trunk_scale=1.0,
        id_drop=0.0,
        cardtext_path=None,
        preset=None,
    ):
        super().__init__()
        if preset:
            if preset not in TXV2_PRESETS:
                raise ValueError(f"unknown TxV2 preset {preset!r}; choices={list(TXV2_PRESETS)}")
            p_cfg = TXV2_PRESETS[preset]
            d = p_cfg["d"]
            heads = p_cfg["heads"]
            layers = p_cfg["layers"]
            ff = p_cfg["ff"]
            d_card = p_cfg["d_card"]
            act_layers = p_cfg["act_layers"]
            pool_queries = p_cfg["pool_queries"]
            val_bins = p_cfg["val_bins"]
            if text_dim is None:
                text_dim = p_cfg.get("text_dim", CARDTEXT_V2_DIM)
            if ent_f is None:
                ent_f = p_cfg["ent_f"]
            if act_f is None:
                act_f = p_cfg["act_f"]
            if glob_f is None:
                glob_f = p_cfg["glob_f"]
            if rel_k is None:
                rel_k = p_cfg["rel_k"]
            if threat_dim is None:
                threat_dim = p_cfg.get("threat_dim")
        if text_dim is None:
            text_dim = CARDTEXT_V2_DIM
        if ent_f is None:
            ent_f = ENT_F_V5
        if act_f is None:
            act_f = ACT_F_V5
        if glob_f is None:
            glob_f = GLOB_F_V5
        if rel_k is None:
            rel_k = REL_K
        if threat_dim is None:
            threat_dim = BELIEF_META_F if int(ent_f) >= ENT_F else BELIEF_META_F_V5

        assert d % heads == 0, f"d={d} must be divisible by heads={heads}"
        self.d = int(d)
        self.heads = int(heads)
        self.head_dim = self.d // self.heads
        self.layers = int(layers)
        self.ff = int(ff)
        self.buckets = int(buckets)
        self.d_card = int(d_card)
        self.text_dim = int(text_dim)
        self.act_layers = int(act_layers)
        self.pool_queries = int(pool_queries)
        self.val_bins = int(val_bins)
        self.ent_f = int(ent_f)
        self.act_f = int(act_f)
        self.glob_f = int(glob_f)
        self.rel_k = int(rel_k)
        self.threat_dim = int(threat_dim)
        self.dueling_act_q = bool(dueling_act_q)
        self.grad_ckpt = int(grad_ckpt)
        self.use_rel = bool(rel)
        self.act_ent = bool(act_ent)
        self.val_mlp = True

        self.cfg = {
            "d": self.d,
            "heads": self.heads,
            "layers": self.layers,
            "ff": self.ff,
            "buckets": self.buckets,
            "d_card": self.d_card,
            "text_dim": self.text_dim,
            "act_layers": self.act_layers,
            "pool_queries": self.pool_queries,
            "val_bins": self.val_bins,
            "ent_f": self.ent_f,
            "act_f": self.act_f,
            "glob_f": self.glob_f,
            "rel": int(self.use_rel),
            "rel_k": self.rel_k,
            "act_ent": int(self.act_ent),
        }
        if self.threat_dim != BELIEF_META_F_V5:
            self.cfg["threat_dim"] = self.threat_dim
        if self.dueling_act_q:
            self.cfg["dueling_act_q"] = 1

        self.drop = nn.Dropout(drop) if drop > 0 else nn.Identity()
        self.emb = CardEmbV2(
            buckets=self.buckets,
            d_card=self.d_card,
            adapter_hidden=self.d,
            text_dim=self.text_dim,
            cardtext_path=cardtext_path,
            id_drop=id_drop,
        )
        self.ent_in = nn.Linear(self.d_card + self.ent_f, self.d)
        self.glob_in = nn.Linear(self.glob_f, self.d)
        self.rel_bias = nn.Parameter(torch.zeros(2 * NUM_REL_TYPES, self.heads)) if self.use_rel else None

        self.blocks = nn.ModuleList()
        for _ in range(self.layers):
            blk = nn.Module()
            blk.ln1 = RMSNorm(self.d)
            blk.qkv = nn.Linear(self.d, 3 * self.d, bias=False)
            blk.q_norm = RMSNorm(self.head_dim)
            blk.k_norm = RMSNorm(self.head_dim)
            blk.out = nn.Linear(self.d, self.d, bias=False)
            blk.ln2 = RMSNorm(self.d)
            blk.ffn = SwiGLU(self.d, self.ff, drop=drop)
            self.blocks.append(blk)
        self.ln_f = RMSNorm(self.d)

        # Multi-Query Attention Pooling -> trunk `h [B, d]`
        self.pool_q = nn.Parameter(torch.randn(1, self.pool_queries, self.d) * (self.d ** -0.5))
        self.pool_kv = nn.Linear(self.d, 2 * self.d, bias=False)
        self.pool_q_norm = RMSNorm(self.head_dim)
        self.pool_k_norm = RMSNorm(self.head_dim)
        trunk_in = (1 + self.pool_queries) * self.d + self.glob_f
        self.trunk_ln = RMSNorm(trunk_in)
        self.trunk1 = nn.Linear(trunk_in, self.d)

        # Distributional HL-Gauss Value Head
        self.val_ln = RMSNorm(trunk_in)
        self.val_fc1 = nn.Linear(trunk_in, self.d)
        self.val_drop = nn.Dropout(float(val_drop)) if float(val_drop) > 0.0 else nn.Identity()
        self.val_trunk_scale = float(val_trunk_scale)
        self.val_fc2 = nn.Linear(self.d, self.val_bins)
        self.value = None

        # Belief & Threat Heads (compatible with RemoteNet handshake: dim=d_card, trunk=d)
        self.belief = nn.Linear(self.d, self.d_card)
        nn.init.normal_(self.belief.weight, mean=0.0, std=0.5 * (self.d ** -0.5))
        nn.init.zeros_(self.belief.bias)
        self.belief_bias = nn.Parameter(torch.tensor(float(belief_bias_init), dtype=torch.float32))
        self.threat = nn.Linear(self.d, self.threat_dim)

        # Comparative Action Decoder (Cross-Attn + Candidate Self-Attn + SwiGLU)
        act_in_dim = self.d_card + self.act_f + (self.d if self.act_ent else 0)
        self.act_in = nn.Linear(act_in_dim, self.d)
        ff_act = 2 * self.d
        self.act_blocks = nn.ModuleList()
        for _ in range(self.act_layers):
            ab = nn.Module()
            ab.ln_x = RMSNorm(self.d)
            ab.x_q = nn.Linear(self.d, self.d, bias=False)
            ab.x_kv = nn.Linear(self.d, 2 * self.d, bias=False)
            ab.x_q_norm = RMSNorm(self.head_dim)
            ab.x_k_norm = RMSNorm(self.head_dim)
            ab.x_out = nn.Linear(self.d, self.d, bias=False)
            ab.ln_s = RMSNorm(self.d)
            ab.s_qkv = nn.Linear(self.d, 3 * self.d, bias=False)
            ab.s_q_norm = RMSNorm(self.head_dim)
            ab.s_k_norm = RMSNorm(self.head_dim)
            ab.s_out = nn.Linear(self.d, self.d, bias=False)
            ab.ln_ff = RMSNorm(self.d)
            ab.ffn = SwiGLU(self.d, ff_act, drop=drop)
            self.act_blocks.append(ab)
        self.act_ln_f = RMSNorm(self.d)

        self.query = nn.Linear(self.d, self.d)
        self.pol_q_ln = RMSNorm(self.d)
        self.pol_k_ln = RMSNorm(self.d)
        self.abias = nn.Sequential(nn.Linear(self.d, self.d // 2), nn.SiLU(), nn.Linear(self.d // 2, 1))
        self.act_q_head = nn.Linear(self.d, 1)

    def _glob(self, g):
        return _fit_last_dim(g, self.glob_f)

    def _ents(self, e):
        return _fit_last_dim(e, self.ent_f)

    def _acts(self, a):
        return _fit_last_dim(a, self.act_f)

    @staticmethod
    def _bool_to_bias(mask, dtype):
        return torch.zeros(mask.shape, device=mask.device, dtype=dtype).masked_fill(~mask, float("-inf")).contiguous()

    @staticmethod
    def _align_cuda_seq(x, mask, align=16):
        if x.is_cuda and (x.shape[1] % align) != 0:
            pad_t = align - (x.shape[1] % align)
            x = F.pad(x, (0, 0, 0, pad_t))
            mask = F.pad(mask, (0, pad_t), value=False)
        return x, mask

    def _build_attn_bias(self, b, mask, dtype):
        if self.rel_bias is None or "ent_rel_idx" not in b or "ent_rel_type" not in b:
            return self._bool_to_bias(mask[:, None, None, :], dtype)
        B, T = mask.shape
        em = b["ent_mask"]
        ne = em.shape[1]
        if ne <= 0:
            return self._bool_to_bias(mask[:, None, None, :], dtype)
        ri = b["ent_rel_idx"]
        rt = b["ent_rel_type"]
        if ri.ndim == 2:
            ri = ri.unsqueeze(-1)
            rt = rt.unsqueeze(-1)
        if ri.shape[-1] > self.rel_k:
            ri = ri[..., : self.rel_k]
            rt = rt[..., : self.rel_k]
        ri = ri.long()
        rt = rt.long()
        K = ri.shape[-1]
        M = ne * K
        ri_safe = ri.clamp(0, ne - 1)
        em_tgt = em.gather(1, ri_safe.reshape(B, M)).view(B, ne, K)
        valid = em.unsqueeze(-1) & (rt >= 1) & (rt <= NUM_REL_TYPES) & (ri >= 0) & (ri < ne) & em_tgt
        r_safe = (rt - 1).clamp(0, NUM_REL_TYPES - 1).reshape(B, M)
        rb = self.rel_bias.to(dtype)
        vmask = valid.reshape(B, M).to(dtype).unsqueeze(1)
        src_fwd = F.embedding(r_safe, rb[:NUM_REL_TYPES]).permute(0, 2, 1) * vmask
        src_rev = F.embedding(r_safe, rb[NUM_REL_TYPES:]).permute(0, 2, 1) * vmask
        ei_idx = torch.arange(1, 1 + ne, device=mask.device, dtype=torch.long).view(1, ne, 1).expand(B, ne, K).reshape(B, M)
        ti_idx = (1 + ri_safe).reshape(B, M)
        flat_fwd = (ei_idx * T + ti_idx).unsqueeze(1).expand(B, self.heads, M)
        flat_rev = (ti_idx * T + ei_idx).unsqueeze(1).expand(B, self.heads, M)
        bias_flat = torch.zeros((B, self.heads, T * T), device=mask.device, dtype=dtype)
        bias_flat = bias_flat.scatter_add(2, torch.cat([flat_fwd, flat_rev], dim=2), torch.cat([src_fwd, src_rev], dim=2))
        return bias_flat.view(B, self.heads, T, T).masked_fill(~mask[:, None, None, :], float("-inf")).contiguous()

    def _attend_qk(self, q, k, v, q_norm, k_norm, attn_mask):
        B, Q, D = q.shape
        T = k.shape[1]
        h, hd = self.heads, self.head_dim
        q = q_norm(q.view(B, Q, h, hd).transpose(1, 2))
        k = k_norm(k.view(B, T, h, hd).transpose(1, 2))
        v = v.view(B, T, h, hd).transpose(1, 2)
        if k.dtype != q.dtype:
            k = k.to(q.dtype)
        if v.dtype != q.dtype:
            v = v.to(q.dtype)
        if attn_mask is not None:
            if attn_mask.is_floating_point() and attn_mask.dtype != q.dtype:
                attn_mask = attn_mask.to(q.dtype)
            if not attn_mask.is_contiguous():
                attn_mask = attn_mask.contiguous()
        out = F.scaled_dot_product_attention(q, k, v, attn_mask=attn_mask)
        return out.transpose(1, 2).reshape(B, Q, D)

    def _emb_ctx(self, b, drop_salt=None, proj_text=None):
        if drop_salt is None:
            drop_salt = b.get("_drop_salt")
        if drop_salt is None and self.training and not self.emb._frozen and self.emb.id_drop > 0.0:
            drop_salt = self.emb.sample_salt(b["ent_ids"].device)
        if proj_text is None and not self.emb._frozen:
            proj_text = self.emb.projected_text()
        return drop_salt, proj_text

    def _run_enc_block(self, blk, x, attn_mask):
        q, k, v = blk.qkv(blk.ln1(x)).chunk(3, -1)
        x = x + self.drop(blk.out(self._attend_qk(q, k, v, blk.q_norm, blk.k_norm, attn_mask)))
        return x + blk.ffn(blk.ln2(x))

    def tokens(self, b, drop_salt=None, proj_text=None):
        drop_salt, proj_text = self._emb_ctx(b, drop_salt=drop_salt, proj_text=proj_text)
        g = self.glob_in(self._glob(b["glob"])).unsqueeze(1)
        e = self.ent_in(torch.cat([self.emb(b["ent_ids"], salt=drop_salt, proj_text=proj_text), self._ents(b["ents"])], -1))
        x = torch.cat([g, e], 1)
        mask = torch.cat([torch.ones_like(b["ent_mask"][:, :1]), b["ent_mask"]], 1)
        x, mask = self._align_cuda_seq(x, mask, align=16)
        attn_mask = self._build_attn_bias(b, mask, x.dtype)
        use_ckpt = self.training and self.grad_ckpt > 0 and torch.is_grad_enabled()
        for li, blk in enumerate(self.blocks):
            if use_ckpt and (li % self.grad_ckpt == 0):
                x = _grad_checkpoint(self._run_enc_block, blk, x, attn_mask, use_reentrant=False)
            else:
                x = self._run_enc_block(blk, x, attn_mask)
        return self.ln_f(x), mask

    def _pool_trunk(self, t, mask, glob):
        B = t.shape[0]
        pq = self.pool_q.to(dtype=t.dtype).expand(B, -1, -1)
        pk, pv = self.pool_kv(t).chunk(2, dim=-1)
        mask_bias = self._bool_to_bias(mask[:, None, None, :], pq.dtype)
        pooled = self._attend_qk(pq, pk, pv, self.pool_q_norm, self.pool_k_norm, mask_bias)
        vfeat = torch.cat([t[:, 0], pooled.reshape(B, self.pool_queries * self.d), self._glob(glob)], dim=-1)
        h = F.silu(self.trunk1(self.trunk_ln(vfeat)))
        return h, vfeat

    def state_tokens(self, b):
        t, mask = self.tokens(b)
        h, _ = self._pool_trunk(t, mask, b["glob"])
        return h, t, mask

    def state(self, b):
        return self.state_tokens(b)[0]

    def _compute_act_q_logits(self, a, logits, v, am):
        adv_raw = self.act_q_head(a).squeeze(-1)
        if not self.dueling_act_q:
            return adv_raw
        if a.shape[1] == 0:
            return adv_raw.float()
        col0 = (torch.arange(am.shape[1], device=am.device) == 0).unsqueeze(0)
        safe_am = am | (~am.any(dim=-1, keepdim=True) & col0)
        pi_det = torch.where(am, F.softmax(logits.detach().float().masked_fill(~safe_am, -1e9), dim=-1), 0.0)
        adv_c = adv_raw.float() - (pi_det * adv_raw.float()).sum(dim=-1, keepdim=True)
        return hl_gauss_to_logit(v.detach()).unsqueeze(-1) + adv_c

    def _decode_actions(self, b, t, mask, h, drop_salt, proj_text):
        B, na = b["act_ids"].shape
        if na == 0:
            return (
                torch.zeros((B, 0), device=t.device, dtype=t.dtype),
                torch.zeros((B, 0, self.d), device=t.device, dtype=t.dtype),
            )
        act_emb_in = self.emb(b["act_ids"], salt=drop_salt, proj_text=proj_text)
        act_f_in = self._acts(b["acts"])
        if self.act_ent:
            ne = b["ent_mask"].shape[1]
            if ne > 0 and "act_ent_idx" in b:
                ae = b["act_ent_idx"].long()
                ae_valid = (ae >= 0) & (ae < ne) & b["act_mask"]
                ae_safe = ae.clamp(0, ne - 1)
                ctx = t[:, 1 : 1 + ne].gather(1, ae_safe.unsqueeze(-1).expand(-1, -1, self.d))
                ctx = ctx * ae_valid.unsqueeze(-1).to(ctx.dtype)
            else:
                ctx = torch.zeros((B, na, self.d), device=t.device, dtype=t.dtype)
            a_feat = torch.cat([act_emb_in, act_f_in, ctx], -1)
        else:
            a_feat = torch.cat([act_emb_in, act_f_in], -1)

        a = self.act_in(a_feat)
        am = b["act_mask"]
        col0 = (torch.arange(na, device=am.device) == 0).unsqueeze(0)
        safe_am = am | (~am.any(dim=-1, keepdim=True) & col0)
        a_pad, safe_am_pad = self._align_cuda_seq(a, safe_am, align=8)
        self_mask = self._bool_to_bias(safe_am_pad[:, None, None, :], a_pad.dtype)
        state_mask = self._bool_to_bias(mask[:, None, None, :], a_pad.dtype)

        for ab in self.act_blocks:
            xq = ab.x_q(ab.ln_x(a_pad))
            xk, xv = ab.x_kv(t).chunk(2, dim=-1)
            a_pad = a_pad + self.drop(ab.x_out(self._attend_qk(xq, xk, xv, ab.x_q_norm, ab.x_k_norm, state_mask)))
            sq, sk, sv = ab.s_qkv(ab.ln_s(a_pad)).chunk(3, dim=-1)
            a_pad = a_pad + self.drop(ab.s_out(self._attend_qk(sq, sk, sv, ab.s_q_norm, ab.s_k_norm, self_mask)))
            a_pad = a_pad + ab.ffn(ab.ln_ff(a_pad))
        a = self.act_ln_f(a_pad[:, :na] if a_pad.shape[1] != na else a_pad)

        pol_q = self.pol_q_ln(self.query(h)).unsqueeze(1)
        pol_k = self.pol_k_ln(a)
        logits = (pol_q * pol_k).sum(-1) * (self.d ** -0.5) + self.abias(a).squeeze(-1)
        logits = logits.masked_fill(~am, -1e9)
        return logits, a

    def _compute_value(self, vfeat, detach_val=False):
        vf = vfeat.detach() if detach_val else vfeat
        vh = self.val_drop(F.silu(self.val_fc1(self.val_ln(vf))))
        v_raw = self.val_fc2(vh)
        return v_raw.squeeze(-1) if self.val_bins == 1 else v_raw

    def forward(
        self,
        b,
        return_vfeat=False,
        return_act_emb=False,
        detach_val=False,
        return_act_q_logits=False,
        return_act_q=False,
        proj_text=None,
        return_train_heads=False,
    ):
        drop_salt, proj_text = self._emb_ctx(b, proj_text=proj_text)
        t, mask = self.tokens(b, drop_salt=drop_salt, proj_text=proj_text)
        h, vfeat = self._pool_trunk(t, mask, b["glob"])
        v = self._compute_value(vfeat, detach_val=detach_val)
        logits, a = self._decode_actions(b, t, mask, h, drop_salt, proj_text)
        if return_train_heads:
            aq_logits = self._compute_act_q_logits(a, logits, v, b["act_mask"])
            bl = self.belief_logits(h, b["pool"], drop_salt=drop_salt, proj_text=proj_text)
            th = self.threat_logits(h)
            return logits, v, h, vfeat, a, aq_logits, bl, th
        if return_act_q_logits:
            aq_logits = self._compute_act_q_logits(a, logits, v, b["act_mask"])
            return logits, v, h, vfeat, a, aq_logits
        if return_act_q:
            aq_logits = self._compute_act_q_logits(a, logits, v, b["act_mask"])
            act_q = torch.where(b["act_mask"], torch.sigmoid(aq_logits.float()), 0.5)
            return logits, v, h, act_q
        if return_act_emb:
            return logits, v, h, vfeat, a
        if return_vfeat:
            return logits, v, h, vfeat
        return logits, v, h

    def forward_with_act_q(self, b):
        """Inference helper for `infer_server.py`: returns `(logits, value_logits, h, act_q_prob_in_0_1)`."""
        return self.forward(b, return_act_q=True)

    def belief_logits(self, h, pool_ids, drop_salt=None, proj_text=None):
        raw = (self.belief(h).unsqueeze(1) * self.emb(pool_ids, salt=drop_salt, proj_text=proj_text)).sum(-1)
        return raw + self.belief_bias.to(raw.dtype)

    def threat_logits(self, h):
        return self.threat(h)


class TxV3(TxV2):
    """Phase 8 Scaled Relational Transformer (`head_dim = 64`, `Obs-v6` `129/81/93`, `cardtext_v3` `1152d`):
    - Per-layer encoder `rel_bias` + Set-Equivariant Stack-LIFO relative order bias (`stack_bias`, strictly gated on `Zone::Stack`)
    - 8-Query Role-Specialized Pooling (`pool_scale` gated for exact `TxV2 -> TxV3` warm-start parity)
    - 2-Block Residual SwiGLU Trunk & Value Heads (`w3` zero-init)
    - 3-Layer Comparative Action Decoder with Action-to-Entity 2-Hop Relational Cross-Attention Bias (`act_rel_bias [6, heads]`)
    - Dueling Zero-Mean Advantage `ActQ` (`v_logit_det + adv - E_pi[adv]`), calibrated `belief_bias`, and 12-dim `threat` head."""

    def __init__(
        self,
        d=512,
        heads=8,
        layers=16,
        ff=1536,
        buckets=BUCKETS_32K,
        d_card=256,
        text_dim=None,
        act_layers=3,
        pool_queries=8,
        val_bins=51,
        ent_f=None,
        act_f=None,
        glob_f=None,
        rel=1,
        rel_k=None,
        act_ent=1,
        threat_dim=None,
        dueling_act_q=1,
        belief_bias_init=-2.725,
        grad_ckpt=0,
        drop=0.0,
        val_drop=0.10,
        val_trunk_scale=1.0,
        id_drop=0.0,
        cardtext_path=None,
        preset=None,
    ):
        if preset:
            if preset not in TXV3_PRESETS:
                raise ValueError(f"unknown TxV3 preset {preset!r}; choices={list(TXV3_PRESETS)}")
            p_cfg = TXV3_PRESETS[preset]
            d = p_cfg["d"]
            heads = p_cfg["heads"]
            layers = p_cfg["layers"]
            ff = p_cfg["ff"]
            d_card = p_cfg["d_card"]
            act_layers = p_cfg["act_layers"]
            pool_queries = p_cfg["pool_queries"]
            val_bins = p_cfg["val_bins"]
            if text_dim is None:
                text_dim = p_cfg.get("text_dim", CARDTEXT_V3_DIM)
            if ent_f is None:
                ent_f = p_cfg["ent_f"]
            if act_f is None:
                act_f = p_cfg["act_f"]
            if glob_f is None:
                glob_f = p_cfg["glob_f"]
            if rel_k is None:
                rel_k = p_cfg["rel_k"]
            if threat_dim is None:
                threat_dim = p_cfg.get("threat_dim", BELIEF_META_F)
        if text_dim is None:
            text_dim = CARDTEXT_V3_DIM
        if ent_f is None:
            ent_f = ENT_F
        if act_f is None:
            act_f = ACT_F
        if glob_f is None:
            glob_f = GLOB_F
        if threat_dim is None:
            threat_dim = BELIEF_META_F

        super().__init__(
            d=d,
            heads=heads,
            layers=layers,
            ff=ff,
            buckets=buckets,
            d_card=d_card,
            text_dim=text_dim,
            act_layers=act_layers,
            pool_queries=pool_queries,
            val_bins=val_bins,
            ent_f=ent_f,
            act_f=act_f,
            glob_f=glob_f,
            rel=rel,
            rel_k=rel_k,
            act_ent=act_ent,
            threat_dim=threat_dim,
            dueling_act_q=dueling_act_q,
            belief_bias_init=belief_bias_init,
            grad_ckpt=grad_ckpt,
            drop=drop,
            val_drop=val_drop,
            val_trunk_scale=val_trunk_scale,
            id_drop=id_drop,
            cardtext_path=cardtext_path,
            preset=None,
        )
        # Replace shared `self.rel_bias` with per-layer `blk.rel_bias` + Set-Equivariant Stack-LIFO `blk.stack_bias`
        self.rel_bias = None
        for blk in self.blocks:
            blk.rel_bias = nn.Parameter(torch.zeros(2 * NUM_REL_TYPES, self.heads)) if self.use_rel else None
            blk.stack_bias = nn.Parameter(torch.zeros(9, self.heads))

        # Per-query scale (`1.0` default; queries `4..8` set to `0.0` on TxV2->TxV3 warm-start for exact step-0 parity)
        self.pool_scale = nn.Parameter(torch.ones(1, self.pool_queries, 1))

        # Residual SwiGLU blocks on Trunk and Value Head (`w3` zero-init -> exact residual identity at step 0)
        self.trunk_ffn_ln = RMSNorm(self.d)
        self.trunk_ffn = SwiGLU(self.d, 2 * self.d, drop=drop)
        nn.init.zeros_(self.trunk_ffn.w3.weight)

        self.val_ffn_ln = RMSNorm(self.d)
        self.val_ffn = SwiGLU(self.d, 2 * self.d, drop=drop)
        nn.init.zeros_(self.val_ffn.w3.weight)

        # Per-layer Action-to-Entity 2-hop relational cross-attention bias `[6, heads]` (`0`=glob, `1`=self_ent, `2..5`=rel_types 1..4)
        for ab in self.act_blocks:
            ab.act_rel_bias = nn.Parameter(torch.zeros(2 + NUM_REL_TYPES, self.heads))

    def _build_v3_enc_biases(self, b, e_feats, mask, dtype):
        """Builds 2 stage-shared `[B, heads, T, T]` encoder biases (`early` for `0..L//2-1`, `late` for `L//2..L-1`)
        OUTSIDE activation checkpointing, fusing entity relations AND sparse `K_STK <= 8` LIFO stack relative order
        into a single `scatter_add` per stage (0 dense `[B, ne, ne, H]` allocations, 0 `slice_scatter` clones)."""
        B, T = mask.shape
        em = b["ent_mask"]
        ne = em.shape[1]
        if ne <= 0:
            base = self._bool_to_bias(mask[:, None, None, :], dtype)
            return base, base

        has_rel = self.use_rel and ("ent_rel_idx" in b) and ("ent_rel_type" in b)
        cat_idx, r_safe, vmask = None, None, None
        if has_rel:
            ri = b["ent_rel_idx"]
            rt = b["ent_rel_type"]
            if ri.ndim == 2:
                ri = ri.unsqueeze(-1)
                rt = rt.unsqueeze(-1)
            if ri.shape[-1] > self.rel_k:
                ri = ri[..., : self.rel_k]
                rt = rt[..., : self.rel_k]
            ri = ri.long()
            rt = rt.long()
            K = ri.shape[-1]
            M = ne * K
            ri_safe = ri.clamp(0, ne - 1)
            em_tgt = em.gather(1, ri_safe.reshape(B, M)).view(B, ne, K)
            valid = em.unsqueeze(-1) & (rt >= 1) & (rt <= NUM_REL_TYPES) & (ri >= 0) & (ri < ne) & em_tgt
            r_safe = (rt - 1).clamp(0, NUM_REL_TYPES - 1).reshape(B, M)
            vmask = valid.reshape(B, M).to(dtype).unsqueeze(1)
            ei_idx = torch.arange(1, 1 + ne, device=mask.device, dtype=torch.long).view(1, ne, 1).expand(B, ne, K).reshape(B, M)
            ti_idx = (1 + ri_safe).reshape(B, M)
            flat_fwd = (ei_idx * T + ti_idx).unsqueeze(1).expand(B, self.heads, M)
            flat_rev = (ti_idx * T + ei_idx).unsqueeze(1).expand(B, self.heads, M)
            cat_idx = torch.cat([flat_fwd, flat_rev], dim=2)

        # Sparse set-equivariant LIFO stack relative order on up to K_STK=8 stack entities (64 pairs vs 12,321!)
        is_stk = (e_feats[..., 3] > 0.5) & em
        k_s = min(8, ne)
        _, stk_i = torch.topk(is_stk.to(torch.int32), k=k_s, dim=1)
        val_s = is_stk.gather(1, stk_i)
        if e_feats.shape[-1] > 56:
            pos_s = torch.round(1.0 / e_feats[..., 56].gather(1, stk_i).float().clamp(min=0.05) - 1.0).to(torch.long).clamp(0, 16)
        else:
            pos_s = torch.zeros_like(stk_i, dtype=torch.long)
        ks2 = k_s * k_s
        rel_pos_s = (pos_s.unsqueeze(2) - pos_s.unsqueeze(1) + 4).clamp(0, 8).reshape(B, ks2)
        pair_vmask = (val_s.unsqueeze(2) & val_s.unsqueeze(1)).reshape(B, 1, ks2).to(dtype)
        ti_s = 1 + stk_i
        stk_flat_idx = (ti_s.unsqueeze(2) * T + ti_s.unsqueeze(1)).reshape(B, 1, ks2).expand(B, self.heads, ks2)

        half = max(1, len(self.blocks) // 2)
        grp_slices = (self.blocks[:half], self.blocks[half:] if len(self.blocks) > half else self.blocks[:half])
        not_mask = ~mask[:, None, None, :]
        out_biases = []
        for g_blks in grp_slices:
            sb_g = torch.stack([blk.stack_bias for blk in g_blks], dim=0).mean(dim=0).to(dtype)
            stk_src = F.embedding(rel_pos_s, sb_g).permute(0, 2, 1) * pair_vmask
            if cat_idx is not None and g_blks[0].rel_bias is not None:
                rb_g = torch.stack([blk.rel_bias for blk in g_blks], dim=0).mean(dim=0).to(dtype)
                src_fwd = F.embedding(r_safe, rb_g[:NUM_REL_TYPES]).permute(0, 2, 1) * vmask
                src_rev = F.embedding(r_safe, rb_g[NUM_REL_TYPES:]).permute(0, 2, 1) * vmask
                idx_all = torch.cat([cat_idx, stk_flat_idx], dim=2)
                src_all = torch.cat([src_fwd, src_rev, stk_src], dim=2)
            else:
                idx_all = stk_flat_idx
                src_all = stk_src
            bias_flat = torch.zeros((B, self.heads, T * T), device=mask.device, dtype=dtype).scatter_add(2, idx_all, src_all)
            out_biases.append(bias_flat.view(B, self.heads, T, T).masked_fill(not_mask, float("-inf")).contiguous())
        return out_biases[0], out_biases[1]

    def tokens(self, b, drop_salt=None, proj_text=None):
        drop_salt, proj_text = self._emb_ctx(b, drop_salt=drop_salt, proj_text=proj_text)
        g = self.glob_in(self._glob(b["glob"])).unsqueeze(1)
        e_feats = self._ents(b["ents"])
        e = self.ent_in(torch.cat([self.emb(b["ent_ids"], salt=drop_salt, proj_text=proj_text), e_feats], -1))
        x = torch.cat([g, e], 1)
        mask = torch.cat([torch.ones_like(b["ent_mask"][:, :1]), b["ent_mask"]], 1)
        x, mask = self._align_cuda_seq(x, mask, align=16)
        bias_early, bias_late = self._build_v3_enc_biases(b, e_feats, mask, x.dtype)
        half = max(1, len(self.blocks) // 2)
        use_ckpt = self.training and self.grad_ckpt > 0 and torch.is_grad_enabled()
        for li, blk in enumerate(self.blocks):
            attn_mask = bias_early if li < half else bias_late
            if use_ckpt and (li % self.grad_ckpt == 0):
                x = _grad_checkpoint(self._run_enc_block, blk, x, attn_mask, use_reentrant=False)
            else:
                x = self._run_enc_block(blk, x, attn_mask)
        return self.ln_f(x), mask

    def _pool_trunk(self, t, mask, glob):
        B = t.shape[0]
        pq = self.pool_q.to(dtype=t.dtype).expand(B, -1, -1)
        pk, pv = self.pool_kv(t).chunk(2, dim=-1)
        mask_bias = self._bool_to_bias(mask[:, None, None, :], pq.dtype)
        pooled = self._attend_qk(pq, pk, pv, self.pool_q_norm, self.pool_k_norm, mask_bias)
        pooled = pooled * self.pool_scale.to(dtype=pooled.dtype)
        vfeat = torch.cat([t[:, 0], pooled.reshape(B, self.pool_queries * self.d), self._glob(glob)], dim=-1)
        h = F.silu(self.trunk1(self.trunk_ln(vfeat)))
        h = h + self.trunk_ffn(self.trunk_ffn_ln(h))
        return h, vfeat

    def _compute_value(self, vfeat, detach_val=False):
        if detach_val:
            vf = vfeat.detach()
        elif self.training and getattr(self, "val_trunk_scale", 1.0) < 1.0:
            s = max(0.0, float(self.val_trunk_scale))
            vf = vfeat.detach() * (1.0 - s) + vfeat * s
        else:
            vf = vfeat
        vh = F.silu(self.val_fc1(self.val_ln(vf)))
        vh = vh + self.val_ffn(self.val_ffn_ln(vh))
        v_raw = self.val_fc2(self.val_drop(vh))
        return v_raw.squeeze(-1) if self.val_bins == 1 else v_raw

    def _prep_act_rel_ctx(self, b, na_pad, T, safe_am_pad, dtype):
        B = safe_am_pad.shape[0]
        em = b["ent_mask"]
        ne = em.shape[1]
        na_raw = b["act_ids"].shape[1]
        a_rows = torch.arange(na_pad, device=safe_am_pad.device, dtype=torch.long).view(1, na_pad, 1)
        idx_g = (a_rows * T).expand(B, na_pad, 1)
        type_g = torch.zeros((B, na_pad, 1), device=safe_am_pad.device, dtype=torch.long)
        val_g = safe_am_pad.unsqueeze(-1)
        if ne <= 0 or "act_ent_idx" not in b:
            return (
                idx_g.reshape(B, na_pad).unsqueeze(1).expand(B, self.heads, na_pad),
                type_g.reshape(B, na_pad),
                val_g.reshape(B, na_pad).to(dtype).unsqueeze(1),
            )
        ae = b["act_ent_idx"].long()
        am_raw = b["act_mask"]
        if na_pad > na_raw:
            ae = F.pad(ae, (0, na_pad - na_raw), value=NO_ENT)
            am_raw = F.pad(am_raw, (0, na_pad - na_raw), value=False)
        ae_safe = ae.clamp(0, ne - 1)
        ae_valid = (ae >= 0) & (ae < ne) & am_raw & em.gather(1, ae_safe)
        idx_e = (a_rows * T + 1 + ae_safe.unsqueeze(-1))
        type_e = torch.ones((B, na_pad, 1), device=safe_am_pad.device, dtype=torch.long)
        val_e = ae_valid.unsqueeze(-1)

        parts_i = [idx_g, idx_e]
        parts_t = [type_g, type_e]
        parts_v = [val_g, val_e]
        if self.use_rel and "ent_rel_idx" in b and "ent_rel_type" in b:
            ri = b["ent_rel_idx"]
            rt = b["ent_rel_type"]
            if ri.ndim == 2:
                ri = ri.unsqueeze(-1)
                rt = rt.unsqueeze(-1)
            if ri.shape[-1] > self.rel_k:
                ri = ri[..., : self.rel_k]
                rt = rt[..., : self.rel_k]
            ri = ri.long()
            rt = rt.long()
            K = ri.shape[-1]
            ae_exp = ae_safe.unsqueeze(-1).expand(B, na_pad, K)
            ri_a = ri.gather(1, ae_exp)
            rt_a = rt.gather(1, ae_exp)
            ri_a_safe = ri_a.clamp(0, ne - 1)
            em_nb = em.gather(1, ri_a_safe.reshape(B, na_pad * K)).view(B, na_pad, K)
            val_nb = ae_valid.unsqueeze(-1) & (rt_a >= 1) & (rt_a <= NUM_REL_TYPES) & (ri_a >= 0) & (ri_a < ne) & em_nb
            idx_nb = a_rows * T + 1 + ri_a_safe
            type_nb = 1 + rt_a.clamp(1, NUM_REL_TYPES)
            parts_i.append(idx_nb)
            parts_t.append(type_nb)
            parts_v.append(val_nb)

        all_i = torch.cat(parts_i, dim=2).reshape(B, -1)
        all_t = torch.cat(parts_t, dim=2).reshape(B, -1)
        all_v = torch.cat(parts_v, dim=2).reshape(B, -1).to(dtype).unsqueeze(1)
        return (all_i.unsqueeze(1).expand(B, self.heads, all_i.shape[1]), all_t, all_v)

    def _decode_actions(self, b, t, mask, h, drop_salt, proj_text):
        B, na = b["act_ids"].shape
        if na == 0:
            return (
                torch.zeros((B, 0), device=t.device, dtype=t.dtype),
                torch.zeros((B, 0, self.d), device=t.device, dtype=t.dtype),
            )
        act_emb_in = self.emb(b["act_ids"], salt=drop_salt, proj_text=proj_text)
        act_f_in = self._acts(b["acts"])
        T = t.shape[1]
        ne = b["ent_mask"].shape[1]
        if self.act_ent:
            if ne > 0 and "act_ent_idx" in b:
                ae = b["act_ent_idx"].long()
                ae_valid = (ae >= 0) & (ae < ne) & b["act_mask"]
                ae_safe = ae.clamp(0, ne - 1)
                ctx = t[:, 1 : 1 + ne].gather(1, ae_safe.unsqueeze(-1).expand(-1, -1, self.d))
                ctx = ctx * ae_valid.unsqueeze(-1).to(ctx.dtype)
            else:
                ctx = torch.zeros((B, na, self.d), device=t.device, dtype=t.dtype)
            a_feat = torch.cat([act_emb_in, act_f_in, ctx], -1)
        else:
            a_feat = torch.cat([act_emb_in, act_f_in], -1)

        a = self.act_in(a_feat)
        am = b["act_mask"]
        col0 = (torch.arange(na, device=am.device) == 0).unsqueeze(0)
        safe_am = am | (~am.any(dim=-1, keepdim=True) & col0)
        a_pad, safe_am_pad = self._align_cuda_seq(a, safe_am, align=8)
        na_pad = a_pad.shape[1]
        self_mask = self._bool_to_bias(safe_am_pad[:, None, None, :], a_pad.dtype)
        act_idx_exp, act_types, act_val = self._prep_act_rel_ctx(b, na_pad, T, safe_am_pad, a_pad.dtype)
        arb_shared = torch.stack([ab.act_rel_bias for ab in self.act_blocks], dim=0).mean(dim=0).to(a_pad.dtype)
        src_a = F.embedding(act_types, arb_shared).permute(0, 2, 1) * act_val
        st_bias = (
            torch.zeros((B, self.heads, na_pad * T), device=a_pad.device, dtype=a_pad.dtype)
            .scatter_add(2, act_idx_exp, src_a)
            .view(B, self.heads, na_pad, T)
            .masked_fill(~mask[:, None, None, :], float("-inf"))
            .contiguous()
        )

        for ab in self.act_blocks:
            xq = ab.x_q(ab.ln_x(a_pad))
            xk, xv = ab.x_kv(t).chunk(2, dim=-1)
            a_pad = a_pad + self.drop(ab.x_out(self._attend_qk(xq, xk, xv, ab.x_q_norm, ab.x_k_norm, st_bias)))
            sq, sk, sv = ab.s_qkv(ab.ln_s(a_pad)).chunk(3, dim=-1)
            a_pad = a_pad + self.drop(ab.s_out(self._attend_qk(sq, sk, sv, ab.s_q_norm, ab.s_k_norm, self_mask)))
            a_pad = a_pad + ab.ffn(ab.ln_ff(a_pad))
        a = self.act_ln_f(a_pad[:, :na] if na_pad != na else a_pad)

        pol_q = self.pol_q_ln(self.query(h)).unsqueeze(1)
        pol_k = self.pol_k_ln(a)
        logits = (pol_q * pol_k).sum(-1) * (self.d ** -0.5) + self.abias(a).squeeze(-1)
        logits = logits.masked_fill(~am, -1e9)
        return logits, a


def make(arch, **kw):
    if arch in TXV3_PRESETS:
        return TxV3(preset=arch, **kw)
    if arch == "txv3":
        return TxV3(**kw)
    if arch in TXV2_PRESETS:
        return TxV2(preset=arch, **kw)
    if arch == "txv2":
        return TxV2(**kw)
    if arch == "tx":
        return Tx(**kw)
    return Net(**kw)


def arch_of(net):
    if isinstance(net, TxV3):
        return {"arch": "txv3", **net.cfg}
    if isinstance(net, TxV2):
        return {"arch": "txv2", **net.cfg}
    if isinstance(net, Tx):
        return {"arch": "tx", **net.cfg}
    return {"arch": "mlp"}


def build(spec):
    spec = dict(spec)
    return make(spec.pop("arch", "mlp"), **spec)


def save_dir(net, d):
    """Writes net.pt and arch.json into run folder `d`"""
    import os

    os.makedirs(d, exist_ok=True)
    torch.save(net.state_dict(), f"{d}/net.pt")
    with open(f"{d}/arch.json", "w") as f:
        json.dump(arch_of(net), f, indent=2)


def _transfer_4k_to_32k_emb(net, sd, cardtext_path=None):
    """Losslessly transfers 4k `emb_id` residuals (`1..4095 -> map_4_to_32`) and backfills collided legacy 4k `emb.text`
    rows (`16485..=20579`). Fails loud (`FileNotFoundError`) if required cardtext/registry tables are missing."""
    import numpy as _np
    import cardtext as _ct

    map_4_to_32, exact_mask = _ct.map_4k_to_32k_table(t32_path=cardtext_path)
    old_id = sd["emb.emb_id"].to(device=net.emb.emb_id.device, dtype=net.emb.emb_id.dtype)
    min_dc = min(old_id.shape[1], net.emb.emb_id.shape[1])
    with torch.no_grad():
        src_idx = torch.arange(1, BUCKETS, device=net.emb.emb_id.device, dtype=torch.long)
        dst_idx = torch.as_tensor(map_4_to_32[1:].astype(_np.int64), device=net.emb.emb_id.device, dtype=torch.long)
        net.emb.emb_id.data.zero_()
        net.emb.emb_id.data[dst_idx, :min_dc] = old_id[src_idx, :min_dc]
        if "emb.text" in sd and net.emb.text is not None:
            old_txt = sd["emb.text"].to(device=net.emb.text.device, dtype=net.emb.text.dtype)
            min_td = min(old_txt.shape[1], net.emb.text.shape[1])
            legacy_mask = ~exact_mask[1:]
            if legacy_mask.any():
                leg_src = src_idx[torch.as_tensor(legacy_mask, device=net.emb.text.device)]
                leg_dst = dst_idx[torch.as_tensor(legacy_mask, device=net.emb.text.device)]
                if float(net.emb.text.data[leg_dst, :min_td].abs().max().item()) < 1e-8:
                    net.emb.text.data[leg_dst, :min_td] = old_txt[leg_src, :min_td]
        import os as _os

        _sib = _os.path.dirname(_os.path.abspath(cardtext_path)) if (cardtext_path and _os.path.exists(cardtext_path)) else None
        _maybe_backfill_legacy_4k_rows(net.emb.text, net.text_dim, sibling_dir=_sib)


def _warmstart_txv2_to_txv3(net, old_spec, sd, cardtext_path=None, preserve_emb_id=True):
    """Function-preserving warm-start from a `TxV2` (or smaller `TxV3`) checkpoint into `net` (`TxV3` or widened `TxV2`),
    supporting simultaneous upgrades of `Obs-v4/v5 -> Obs-v6`, `4k -> 32k`, `1088d -> 1152d`, `pool_queries 4 -> 8`,
    `layers 10 -> 12/16/18`, `act_layers 2 -> 3`, `threat_dim 8 -> 12`, and optional width expansion."""
    import os as _os

    old_d = int(old_spec.get("d", net.d))
    old_heads = int(old_spec.get("heads", net.heads))
    old_layers = int(old_spec.get("layers", net.layers))
    old_ff = int(old_spec.get("ff", net.ff))
    old_dc = int(old_spec.get("d_card", net.d_card))
    old_td = int(old_spec.get("text_dim", CARDTEXT_V2_DIM))
    old_al = int(old_spec.get("act_layers", 2))
    old_pq = int(old_spec.get("pool_queries", 4))
    old_ef = int(old_spec.get("ent_f", ENT_F_V4))
    old_af = int(old_spec.get("act_f", ACT_F_V4))
    old_gf = int(old_spec.get("glob_f", GLOB_F_V4))
    old_bk = int(old_spec.get("buckets", BUCKETS_32K))
    min_d = min(old_d, net.d)
    min_h = min(old_heads, net.heads)
    min_ff = min(old_ff, net.ff)
    min_dc = min(old_dc, net.d_card)
    min_td = min(old_td, net.text_dim)
    min_ef = min(old_ef, net.ent_f)
    min_af = min(old_af, net.act_f)
    min_gf = min(old_gf, net.glob_f)
    min_pq = min(old_pq, net.pool_queries)

    def _cp_chunks(dst_w, src_w, k, old_out, new_out, old_in, new_in, zero_new=True):
        mr = min(old_out, new_out)
        mc = min(old_in, new_in)
        if zero_new:
            dst_w.zero_()
        else:
            dst_w.mul_(0.25)
            for ci in range(k):
                dst_w[ci * new_out : ci * new_out + mr, :].zero_()
        for ci in range(k):
            dst_w[ci * new_out : ci * new_out + mr, :mc] = src_w[ci * old_out : ci * old_out + mr, :mc]

    def _cp_rmsnorm(dst_ln, src_w, old_dim, new_dim):
        dst_ln.weight.fill_(1.0)
        m = min(old_dim, new_dim)
        scale = math.sqrt(float(old_dim) / float(new_dim)) if old_dim != new_dim else 1.0
        dst_ln.weight[:m] = src_w[:m].to(dst_ln.weight.dtype) * scale

    sib_dir = _os.path.dirname(_os.path.abspath(cardtext_path)) if (cardtext_path and _os.path.exists(cardtext_path)) else None
    with torch.no_grad():
        # 1. CardEmbV2 (`emb`)
        if "emb.norm.weight" in sd:
            net.emb.norm.weight.fill_(1.0)
            net.emb.norm.weight[:min_td] = sd["emb.norm.weight"][:min_td].to(net.emb.norm.weight.dtype)
        if "emb.w12.weight" in sd:
            old_ah = sd["emb.w12.weight"].shape[0] // 2
            _cp_chunks(net.emb.w12.weight, sd["emb.w12.weight"], 2, old_ah, net.emb.adapter_hidden, old_td, net.text_dim, zero_new=True)
        if "emb.w3.weight" in sd:
            old_ah_w3 = sd["emb.w3.weight"].shape[1]
            min_ah = min(old_ah_w3, net.emb.adapter_hidden)
            net.emb.w3.weight.zero_()
            net.emb.w3.weight[:min_dc, :min_ah] = sd["emb.w3.weight"][:min_dc, :min_ah]
        if old_bk == BUCKETS and net.buckets == BUCKETS_32K:
            if preserve_emb_id and "emb.emb_id" in sd:
                _transfer_4k_to_32k_emb(net, sd, cardtext_path=cardtext_path)
        elif old_bk == net.buckets:
            if preserve_emb_id and "emb.emb_id" in sd:
                net.emb.emb_id.zero_()
                net.emb.emb_id[:, :min_dc] = sd["emb.emb_id"][:, :min_dc]
            if cardtext_path is None and "emb.text" in sd and net.emb.text is not None:
                if float(net.emb.text.abs().max().item()) < 1e-8 or old_td == net.text_dim:
                    net.emb.text[:, :min_td] = sd["emb.text"][:, :min_td]
            _maybe_backfill_legacy_4k_rows(net.emb.text, net.text_dim, sibling_dir=sib_dir)

        # 2. Input projections (`ent_in`, `glob_in`)
        if "ent_in.weight" in sd:
            net.ent_in.weight.zero_()
            net.ent_in.bias.zero_()
            net.ent_in.weight[:min_d, :min_dc] = sd["ent_in.weight"][:min_d, :min_dc]
            net.ent_in.weight[:min_d, net.d_card : net.d_card + min_ef] = sd["ent_in.weight"][:min_d, old_dc : old_dc + min_ef]
            net.ent_in.bias[:min_d] = sd["ent_in.bias"][:min_d]
        if "glob_in.weight" in sd:
            net.glob_in.weight.zero_()
            net.glob_in.bias.zero_()
            net.glob_in.weight[:min_d, :min_gf] = sd["glob_in.weight"][:min_d, :min_gf]
            net.glob_in.bias[:min_d] = sd["glob_in.bias"][:min_d]

        # 3. Encoder blocks (`0..old_layers-1` copied; `old_layers..net.layers-1` residual zero-init!)
        for li, blk in enumerate(net.blocks):
            pfx = f"blocks.{li}."
            if li < old_layers and (pfx + "qkv.weight") in sd:
                _cp_rmsnorm(blk.ln1, sd[pfx + "ln1.weight"], old_d, net.d)
                _cp_chunks(blk.qkv.weight, sd[pfx + "qkv.weight"], 3, old_d, net.d, old_d, net.d, zero_new=(net.d == old_d))
                if net.d > old_d:
                    blk.qkv.weight[:, old_d:] = 0.0
                _cp_rmsnorm(blk.q_norm, sd[pfx + "q_norm.weight"], old_d // old_heads, net.head_dim)
                _cp_rmsnorm(blk.k_norm, sd[pfx + "k_norm.weight"], old_d // old_heads, net.head_dim)
                blk.out.weight.zero_()
                blk.out.weight[:min_d, :min_d] = sd[pfx + "out.weight"][:min_d, :min_d]
                _cp_rmsnorm(blk.ln2, sd[pfx + "ln2.weight"], old_d, net.d)
                _cp_chunks(blk.ffn.w12.weight, sd[pfx + "ffn.w12.weight"], 2, old_ff, net.ff, old_d, net.d, zero_new=(net.ff == old_ff))
                if net.d > old_d:
                    blk.ffn.w12.weight[:, old_d:] = 0.0
                blk.ffn.w3.weight.zero_()
                blk.ffn.w3.weight[:min_d, :min_ff] = sd[pfx + "ffn.w3.weight"][:min_d, :min_ff]
                if getattr(blk, "rel_bias", None) is not None:
                    blk.rel_bias.zero_()
                    if (pfx + "rel_bias") in sd:
                        blk.rel_bias[:, :min_h] = sd[pfx + "rel_bias"][:, :min_h]
                    elif "rel_bias" in sd:
                        blk.rel_bias[:, :min_h] = sd["rel_bias"][:, :min_h]
                if getattr(blk, "stack_bias", None) is not None:
                    blk.stack_bias.zero_()
                    if (pfx + "stack_bias") in sd:
                        blk.stack_bias[:, :min_h] = sd[pfx + "stack_bias"][:, :min_h]
            else:
                blk.out.weight.zero_()
                blk.ffn.w3.weight.zero_()
                if getattr(blk, "rel_bias", None) is not None:
                    blk.rel_bias.zero_()
                if getattr(blk, "stack_bias", None) is not None:
                    blk.stack_bias.zero_()
        if "ln_f.weight" in sd:
            _cp_rmsnorm(net.ln_f, sd["ln_f.weight"], old_d, net.d)
        if getattr(net, "rel_bias", None) is not None and "rel_bias" in sd:
            net.rel_bias.zero_()
            net.rel_bias[:, :min_h] = sd["rel_bias"][:, :min_h]

        # 4. Multi-Query Pooling + Trunk + Value
        if "pool_q" in sd:
            if net.d > old_d:
                net.pool_q[:, :min_pq, old_d:] = 0.0
            net.pool_q[:, :min_pq, :min_d] = sd["pool_q"][:, :min_pq, :min_d]
            if net.pool_queries > min_pq:
                # Seed new query slots with orthogonal perturbations around existing queries so attention diversifies at step 1
                extra_q = net.pool_queries - min_pq
                base_q = net.pool_q[:, :min_pq, :][0, torch.arange(extra_q, device=net.pool_q.device) % max(min_pq, 1)]
                ortho = torch.randn_like(base_q) * (0.5 * (net.d ** -0.5))
                net.pool_q[:, min_pq:, :] = (base_q + ortho).unsqueeze(0)
        if "pool_kv.weight" in sd:
            _cp_chunks(net.pool_kv.weight, sd["pool_kv.weight"], 2, old_d, net.d, old_d, net.d, zero_new=True)
        if "pool_q_norm.weight" in sd:
            _cp_rmsnorm(net.pool_q_norm, sd["pool_q_norm.weight"], old_d // old_heads, net.head_dim)
            _cp_rmsnorm(net.pool_k_norm, sd["pool_k_norm.weight"], old_d // old_heads, net.head_dim)
        if hasattr(net, "pool_scale"):
            # Initialize expanded query scales to 0.25 (never 0.0, which traps pool_q[min_pq:] with exact zero gradient!)
            net.pool_scale.fill_(0.25)
            if "pool_scale" in sd:
                net.pool_scale[:, :min_pq, :] = sd["pool_scale"][:, :min_pq, :]
            else:
                net.pool_scale[:, :min_pq, :] = 1.0

        old_tin = (1 + old_pq) * old_d + old_gf
        new_tin = (1 + net.pool_queries) * net.d + net.glob_f
        rms_s = math.sqrt(float(old_tin) / float(new_tin))
        for ln_name in ("trunk_ln", "val_ln"):
            ln_mod = getattr(net, ln_name)
            ln_mod.weight.fill_(1.0)
            sw = sd.get(f"{ln_name}.weight")
            if sw is not None:
                for qi in range(1 + min_pq):
                    ln_mod.weight[qi * net.d : qi * net.d + min_d] = sw[qi * old_d : qi * old_d + min_d] * rms_s
                g_old_off = (1 + old_pq) * old_d
                g_new_off = (1 + net.pool_queries) * net.d
                ln_mod.weight[g_new_off : g_new_off + min_gf] = sw[g_old_off : g_old_off + min_gf] * rms_s
        for fc_name in ("trunk1", "val_fc1"):
            fc_mod = getattr(net, fc_name)
            sw = sd.get(f"{fc_name}.weight")
            sb = sd.get(f"{fc_name}.bias")
            if sw is not None:
                # Pair 0.25 pool_scale on new query slots with 0.02 downstream weights (~0.005 step-0 RMS delta, live step-1 grad)
                fc_mod.weight.mul_(0.02)
                for qi in range(1 + min_pq):
                    fc_mod.weight[:, qi * net.d : (qi + 1) * net.d] = 0.0
                    fc_mod.weight[:min_d, qi * net.d : qi * net.d + min_d] = sw[:min_d, qi * old_d : qi * old_d + min_d]
                g_old_off = (1 + old_pq) * old_d
                g_new_off = (1 + net.pool_queries) * net.d
                fc_mod.weight[:, g_new_off:] = 0.0
                fc_mod.weight[:min_d, g_new_off : g_new_off + min_gf] = sw[:min_d, g_old_off : g_old_off + min_gf]
            if sb is not None:
                fc_mod.bias.zero_()
                fc_mod.bias[:min_d] = sb[:min_d]

        if hasattr(net, "trunk_ffn"):
            if "trunk_ffn.w3.weight" in sd:
                _cp_rmsnorm(net.trunk_ffn_ln, sd["trunk_ffn_ln.weight"], old_d, net.d)
                _cp_chunks(net.trunk_ffn.w12.weight, sd["trunk_ffn.w12.weight"], 2, 2 * old_d, 2 * net.d, old_d, net.d, zero_new=True)
                net.trunk_ffn.w3.weight.zero_()
                net.trunk_ffn.w3.weight[:min_d, : 2 * min_d] = sd["trunk_ffn.w3.weight"][:min_d, : 2 * min_d]
            else:
                net.trunk_ffn.w3.weight.zero_()
        if hasattr(net, "val_ffn"):
            if "val_ffn.w3.weight" in sd:
                _cp_rmsnorm(net.val_ffn_ln, sd["val_ffn_ln.weight"], old_d, net.d)
                _cp_chunks(net.val_ffn.w12.weight, sd["val_ffn.w12.weight"], 2, 2 * old_d, 2 * net.d, old_d, net.d, zero_new=True)
                net.val_ffn.w3.weight.zero_()
                net.val_ffn.w3.weight[:min_d, : 2 * min_d] = sd["val_ffn.w3.weight"][:min_d, : 2 * min_d]
            else:
                net.val_ffn.w3.weight.zero_()
        if "val_fc2.weight" in sd and sd["val_fc2.weight"].shape[0] == net.val_bins:
            net.val_fc2.weight.zero_()
            net.val_fc2.bias.zero_()
            net.val_fc2.weight[:, :min_d] = sd["val_fc2.weight"][:, :min_d]
            net.val_fc2.bias.copy_(sd["val_fc2.bias"])

        # 5. Comparative Action Decoder (`act_in`, `act_blocks`, policy readout)
        if "act_in.weight" in sd:
            net.act_in.weight.zero_()
            net.act_in.bias.zero_()
            sw_a = sd["act_in.weight"]
            net.act_in.weight[:min_d, :min_dc] = sw_a[:min_d, :min_dc]
            net.act_in.weight[:min_d, net.d_card : net.d_card + min_af] = sw_a[:min_d, old_dc : old_dc + min_af]
            if net.act_ent and sw_a.shape[1] >= old_dc + old_af + min_d:
                c_old = old_dc + old_af
                c_new = net.d_card + net.act_f
                net.act_in.weight[:min_d, c_new : c_new + min_d] = sw_a[:min_d, c_old : c_old + min_d]
            net.act_in.bias[:min_d] = sd["act_in.bias"][:min_d]

        for ai, ab in enumerate(net.act_blocks):
            pfx = f"act_blocks.{ai}."
            if ai < old_al and (pfx + "x_q.weight") in sd:
                _cp_rmsnorm(ab.ln_x, sd[pfx + "ln_x.weight"], old_d, net.d)
                ab.x_q.weight.zero_()
                ab.x_q.weight[:min_d, :min_d] = sd[pfx + "x_q.weight"][:min_d, :min_d]
                _cp_chunks(ab.x_kv.weight, sd[pfx + "x_kv.weight"], 2, old_d, net.d, old_d, net.d, zero_new=True)
                _cp_rmsnorm(ab.x_q_norm, sd[pfx + "x_q_norm.weight"], old_d // old_heads, net.head_dim)
                _cp_rmsnorm(ab.x_k_norm, sd[pfx + "x_k_norm.weight"], old_d // old_heads, net.head_dim)
                ab.x_out.weight.zero_()
                ab.x_out.weight[:min_d, :min_d] = sd[pfx + "x_out.weight"][:min_d, :min_d]
                _cp_rmsnorm(ab.ln_s, sd[pfx + "ln_s.weight"], old_d, net.d)
                _cp_chunks(ab.s_qkv.weight, sd[pfx + "s_qkv.weight"], 3, old_d, net.d, old_d, net.d, zero_new=True)
                _cp_rmsnorm(ab.s_q_norm, sd[pfx + "s_q_norm.weight"], old_d // old_heads, net.head_dim)
                _cp_rmsnorm(ab.s_k_norm, sd[pfx + "s_k_norm.weight"], old_d // old_heads, net.head_dim)
                ab.s_out.weight.zero_()
                ab.s_out.weight[:min_d, :min_d] = sd[pfx + "s_out.weight"][:min_d, :min_d]
                _cp_rmsnorm(ab.ln_ff, sd[pfx + "ln_ff.weight"], old_d, net.d)
                _cp_chunks(ab.ffn.w12.weight, sd[pfx + "ffn.w12.weight"], 2, 2 * old_d, 2 * net.d, old_d, net.d, zero_new=True)
                ab.ffn.w3.weight.zero_()
                ab.ffn.w3.weight[:min_d, : 2 * min_d] = sd[pfx + "ffn.w3.weight"][:min_d, : 2 * min_d]
                if getattr(ab, "act_rel_bias", None) is not None:
                    ab.act_rel_bias.zero_()
                    if (pfx + "act_rel_bias") in sd:
                        ab.act_rel_bias[:, :min_h] = sd[pfx + "act_rel_bias"][:, :min_h]
            else:
                ab.x_out.weight.zero_()
                ab.s_out.weight.zero_()
                ab.ffn.w3.weight.zero_()
                if getattr(ab, "act_rel_bias", None) is not None:
                    ab.act_rel_bias.zero_()
        if "act_ln_f.weight" in sd:
            _cp_rmsnorm(net.act_ln_f, sd["act_ln_f.weight"], old_d, net.d)
        if "query.weight" in sd:
            net.query.weight.zero_()
            net.query.bias.zero_()
            net.query.weight[:min_d, :min_d] = sd["query.weight"][:min_d, :min_d]
            net.query.bias[:min_d] = sd["query.bias"][:min_d]
            _cp_rmsnorm(net.pol_q_ln, sd["pol_q_ln.weight"], old_d, net.d)
            _cp_rmsnorm(net.pol_k_ln, sd["pol_k_ln.weight"], old_d, net.d)
            if net.d != old_d:
                # `_cp_rmsnorm` already preserves `pol_q[:min_d]` and `pol_k[:min_d]` bit-exact; only `(net.d ** -0.5)` shifts!
                net.pol_q_ln.weight.mul_(math.sqrt(float(net.d) / float(old_d)))
        if "abias.0.weight" in sd:
            mh = min(old_d // 2, net.d // 2)
            net.abias[0].weight.zero_()
            net.abias[0].bias.zero_()
            net.abias[0].weight[:mh, :min_d] = sd["abias.0.weight"][:mh, :min_d]
            net.abias[0].bias[:mh] = sd["abias.0.bias"][:mh]
            net.abias[2].weight.zero_()
            net.abias[2].weight[:, :mh] = sd["abias.2.weight"][:, :mh]
            net.abias[2].bias.copy_(sd["abias.2.bias"])

        # 6. Belief, Threat & ActQ Heads
        if "belief.weight" in sd:
            net.belief.weight.zero_()
            net.belief.bias.zero_()
            net.belief.weight[:min_dc, :min_d] = sd["belief.weight"][:min_dc, :min_d]
            net.belief.bias[:min_dc] = sd["belief.bias"][:min_dc]
        if "belief_bias" in sd:
            net.belief_bias.copy_(sd["belief_bias"].reshape_as(net.belief_bias))
        else:
            net.belief_bias.zero_()
        if "threat.weight" in sd:
            min_th = min(sd["threat.weight"].shape[0], net.threat.weight.shape[0])
            net.threat.weight.zero_()
            net.threat.bias.fill_(-2.5)
            net.threat.weight[:min_th, :min_d] = sd["threat.weight"][:min_th, :min_d]
            net.threat.bias[:min_th] = sd["threat.bias"][:min_th]
        old_duel = bool(old_spec.get("dueling_act_q", 0))
        if net.dueling_act_q and not old_duel:
            net.act_q_head.weight.zero_()
            net.act_q_head.bias.zero_()
        elif "act_q_head.weight" in sd:
            net.act_q_head.weight.zero_()
            net.act_q_head.weight[:, :min_d] = sd["act_q_head.weight"][:, :min_d]
            net.act_q_head.bias.copy_(sd["act_q_head.bias"])
    return net


def unfreeze_dead_pool_queries(net, min_active_pq=4, target_scale=0.08, dead_thresh=0.04):
    """Wakes up near-zero TxV3 attention pool queries (`pool_scale[:, min_active_pq:, :]` trapped near 0 from older
    warm-starts) while rescaling `trunk_ln`/`val_ln` weights on those slots to preserve forward outputs."""
    ps = getattr(net, "pool_scale", None)
    if ps is None or ps.shape[1] <= min_active_pq:
        return False
    with torch.no_grad():
        tail = ps[:, min_active_pq:, :]
        if float(tail.abs().max()) >= dead_thresh:
            return False
        d = net.d
        for qi in range(min_active_pq, ps.shape[1]):
            old_s = float(ps[0, qi, 0])
            sign = -1.0 if old_s < 0.0 else 1.0
            new_s = sign * float(target_scale)
            col_a = (1 + qi) * d
            col_b = (2 + qi) * d
            ratio = (old_s / new_s) if abs(old_s) > 1e-6 else 0.05
            for ln_name in ("trunk_ln", "val_ln"):
                ln_m = getattr(net, ln_name, None)
                if ln_m is not None and ln_m.weight.shape[0] >= col_b:
                    ln_m.weight[col_a:col_b].mul_(ratio)
            ps[0, qi, 0] = new_s
    return True


def load_dir(
    d,
    dev,
    upgrade_val_mlp=False,
    drop=0.0,
    val_drop=None,
    val_trunk_scale=None,
    unfreeze_pool=False,
    upgrade_glob_f=0,
    upgrade_val_bins=0,
    upgrade_threat=False,
    upgrade_buckets=0,
    upgrade_obsv5=False,
    upgrade_obsv6=False,
    upgrade_arch=None,
    grad_ckpt=0,
    cardtext_path=None,
    preserve_emb_id=True,
):
    """The network in run folder `d` (arch.json or meta.json says which; the first network without one)"""
    import os

    arch_file = f"{d}/arch.json" if os.path.exists(f"{d}/arch.json") else (f"{d}/meta.json" if os.path.exists(f"{d}/meta.json") else None)
    spec = json.load(open(arch_file)) if arch_file else {"arch": "mlp"}
    pt_file = f"{d}/net.pt" if os.path.exists(f"{d}/net.pt") else f"{d}/model.pt"
    arch_kind = spec.get("arch", "mlp")
    is_txv2_family = arch_kind in ("txv2", "txv3") or arch_kind in TXV2_PRESETS or arch_kind in TXV3_PRESETS

    if is_txv2_family or upgrade_arch:
        old_spec = dict(spec)
        if arch_kind == "txv2" or arch_kind in TXV2_PRESETS:
            old_spec.setdefault("ent_f", ENT_F_V4)
            old_spec.setdefault("act_f", ACT_F_V4)
            old_spec.setdefault("glob_f", GLOB_F_V4)
            old_spec.setdefault("rel_k", 1)
            old_spec.setdefault("threat_dim", BELIEF_META_F_V4)
            old_spec.setdefault("text_dim", CARDTEXT_V2_DIM)
        else:
            old_spec.setdefault("ent_f", ENT_F)
            old_spec.setdefault("act_f", ACT_F)
            old_spec.setdefault("glob_f", GLOB_F)
            old_spec.setdefault("rel_k", REL_K)
            old_spec.setdefault("threat_dim", BELIEF_META_F)
            old_spec.setdefault("text_dim", CARDTEXT_V3_DIM)

        sd = torch.load(pt_file, map_location=dev)

        # Cross-architecture / depth / width upgrade path (`TxV2 -> TxV3` or preset-to-preset)
        if upgrade_arch:
            u_kw = {"drop": drop, "grad_ckpt": grad_ckpt}
            if val_drop is not None:
                u_kw["val_drop"] = float(val_drop)
            if val_trunk_scale is not None:
                u_kw["val_trunk_scale"] = float(val_trunk_scale)
            if cardtext_path:
                u_kw["cardtext_path"] = cardtext_path
            if upgrade_buckets and int(upgrade_buckets) > 0:
                u_kw["buckets"] = int(upgrade_buckets)
            else:
                u_kw["buckets"] = int(old_spec.get("buckets", BUCKETS_32K))
            if upgrade_val_bins and int(upgrade_val_bins) > 0:
                u_kw["val_bins"] = int(upgrade_val_bins)
            if upgrade_obsv6:
                u_kw.update({"ent_f": ENT_F, "act_f": ACT_F, "glob_f": GLOB_F, "rel_k": REL_K, "threat_dim": BELIEF_META_F})
            elif upgrade_obsv5:
                u_kw.update({"ent_f": max(int(old_spec["ent_f"]), ENT_F_V5), "act_f": max(int(old_spec["act_f"]), ACT_F_V5), "glob_f": max(int(old_spec["glob_f"]), GLOB_F_V5), "rel_k": REL_K})
            net = make(upgrade_arch, **u_kw).to(dev)
            return _warmstart_txv2_to_txv3(net, old_spec, sd, cardtext_path=cardtext_path, preserve_emb_id=preserve_emb_id)

        build_spec = dict(old_spec)
        if drop > 0:
            build_spec["drop"] = drop
        if val_drop is not None:
            build_spec["val_drop"] = float(val_drop)
        if val_trunk_scale is not None:
            build_spec["val_trunk_scale"] = float(val_trunk_scale)
        if grad_ckpt > 0:
            build_spec["grad_ckpt"] = int(grad_ckpt)
        if cardtext_path:
            build_spec["cardtext_path"] = cardtext_path
            if "v3" in os.path.basename(str(cardtext_path)):
                build_spec["text_dim"] = CARDTEXT_V3_DIM

        old_ef = int(old_spec["ent_f"])
        old_af = int(old_spec["act_f"])
        old_gf = int(old_spec["glob_f"])
        old_td = int(old_spec["text_dim"])
        old_th = int(old_spec.get("threat_dim", BELIEF_META_F_V4))

        if upgrade_obsv6:
            build_spec["ent_f"] = max(old_ef, ENT_F)
            build_spec["act_f"] = max(old_af, ACT_F)
            build_spec["glob_f"] = max(old_gf, GLOB_F)
            build_spec["rel_k"] = max(int(build_spec.get("rel_k", 1)), REL_K)
            build_spec["threat_dim"] = max(old_th, BELIEF_META_F)
        elif upgrade_obsv5:
            build_spec["ent_f"] = max(old_ef, ENT_F_V5)
            build_spec["act_f"] = max(old_af, ACT_F_V5)
            build_spec["glob_f"] = max(old_gf, GLOB_F_V5)
            build_spec["rel_k"] = max(int(build_spec.get("rel_k", 1)), REL_K)
        elif upgrade_glob_f and int(upgrade_glob_f) > old_gf:
            build_spec["glob_f"] = int(upgrade_glob_f)

        upgraded_vb = False
        if upgrade_val_bins and int(upgrade_val_bins) > 0 and int(build_spec.get("val_bins", 51)) != int(upgrade_val_bins):
            build_spec["val_bins"] = int(upgrade_val_bins)
            upgraded_vb = True
        upgraded_bk = False
        old_buckets = int(build_spec.get("buckets", BUCKETS_32K))
        if upgrade_buckets and int(upgrade_buckets) > 0 and old_buckets != int(upgrade_buckets):
            build_spec["buckets"] = int(upgrade_buckets)
            upgraded_bk = True

        # Use unified warm-start mapper whenever text_dim or threat_dim expanded (`1088 -> 1152` or `8 -> 12`)
        if int(build_spec["text_dim"]) != old_td or int(build_spec.get("threat_dim", old_th)) != old_th:
            net = build(build_spec).to(dev)
            return _warmstart_txv2_to_txv3(net, old_spec, sd, cardtext_path=cardtext_path, preserve_emb_id=preserve_emb_id)

        delta_ef = int(build_spec["ent_f"]) - old_ef
        delta_af = int(build_spec["act_f"]) - old_af
        delta_gf = int(build_spec["glob_f"]) - old_gf

        net = build(build_spec).to(dev)
        if "belief_bias" not in sd and hasattr(net, "belief_bias"):
            sd["belief_bias"] = torch.zeros_like(net.belief_bias)
        if delta_ef > 0 and "ent_in.weight" in sd:
            if sd["ent_in.weight"].shape[1] + delta_ef == net.ent_in.weight.shape[1]:
                sd["ent_in.weight"] = F.pad(sd["ent_in.weight"], (0, delta_ef))
        if delta_af > 0 and "act_in.weight" in sd:
            w_act = sd["act_in.weight"]
            if w_act.shape[1] + delta_af == net.act_in.weight.shape[1]:
                split_col = net.d_card + old_af
                z_mid = torch.zeros((w_act.shape[0], delta_af), dtype=w_act.dtype, device=w_act.device)
                sd["act_in.weight"] = torch.cat([w_act[:, :split_col], z_mid, w_act[:, split_col:]], dim=1)
        if delta_gf > 0:
            if "glob_in.weight" in sd and sd["glob_in.weight"].shape[1] == old_gf:
                sd["glob_in.weight"] = F.pad(sd["glob_in.weight"], (0, delta_gf))
            for lk in ("trunk1.weight", "val_fc1.weight"):
                if lk in sd and sd[lk].shape[1] + delta_gf == getattr(net, lk.split(".")[0]).weight.shape[1]:
                    sd[lk] = F.pad(sd[lk], (0, delta_gf))
            for nk in ("trunk_ln.weight", "val_ln.weight"):
                mod_ln = getattr(net, nk.split(".")[0])
                if nk in sd and sd[nk].shape[0] + delta_gf == mod_ln.weight.shape[0]:
                    old_dim = sd[nk].shape[0]
                    new_dim = mod_ln.weight.shape[0]
                    rms_scale = math.sqrt(float(old_dim) / float(new_dim))
                    sd[nk] = F.pad(sd[nk] * rms_scale, (0, delta_gf), value=1.0)
        skip_keys = set()
        if upgraded_bk:
            skip_keys.update({"emb.emb_id", "emb.text"})
        elif cardtext_path:
            skip_keys.add("emb.text")
        if upgraded_vb:
            skip_keys.update({"val_fc2.weight", "val_fc2.bias"})
        if skip_keys:
            sd_filtered = {k: v for k, v in sd.items() if k not in skip_keys}
            missing, unexpected = net.load_state_dict(sd_filtered, strict=False)
            bad_missing = [k for k in missing if k not in skip_keys]
            if bad_missing or unexpected:
                raise RuntimeError(f"TxV2/V3 warm-start key mismatch: missing={bad_missing}, unexpected={unexpected}")
        else:
            net.load_state_dict(sd)
        if (
            upgraded_bk
            and preserve_emb_id
            and old_buckets == BUCKETS
            and net.buckets == BUCKETS_32K
            and "emb.emb_id" in sd
        ):
            _transfer_4k_to_32k_emb(net, sd, cardtext_path=cardtext_path)
        elif net.buckets == BUCKETS_32K and getattr(net.emb, "text", None) is not None:
            _maybe_backfill_legacy_4k_rows(net.emb.text, net.text_dim)
        if unfreeze_pool:
            unfreeze_dead_pool_queries(net)
        return net

    upgraded = False
    if upgrade_val_mlp and arch_kind == "tx" and not spec.get("val_mlp"):
        spec["val_mlp"] = 1
        upgraded = True
    upgraded_vb = False
    if upgrade_val_bins and int(upgrade_val_bins) > 1 and arch_kind == "tx" and int(spec.get("val_bins", 1)) != int(upgrade_val_bins):
        spec["val_mlp"] = 1
        spec["val_bins"] = int(upgrade_val_bins)
        upgraded_vb = True
    old_gf = int(spec.get("glob_f", GLOB_F_V1))
    delta_gf = 0
    if upgrade_glob_f and arch_kind == "tx" and int(upgrade_glob_f) > old_gf:
        delta_gf = int(upgrade_glob_f) - old_gf
        spec["glob_f"] = int(upgrade_glob_f)
    upgraded_th = False
    if upgrade_threat and arch_kind == "tx" and not spec.get("threat_head"):
        spec["threat_head"] = 1
        upgraded_th = True
    if arch_kind == "tx" and drop > 0:
        spec["drop"] = drop
    net = build(spec).to(dev)
    sd = torch.load(pt_file, map_location=dev)
    if delta_gf > 0:
        # Zero-loss warm-start expansion of glob_f (e.g. 81 -> 89):
        # pad glob_in.weight and val_fc1.weight columns with 0, val_ln.weight with 1, val_ln.bias with 0
        if "glob_in.weight" in sd and sd["glob_in.weight"].shape[1] == old_gf:
            sd["glob_in.weight"] = F.pad(sd["glob_in.weight"], (0, delta_gf))
        if "val_fc1.weight" in sd and sd["val_fc1.weight"].shape[1] + delta_gf == net.val_fc1.weight.shape[1]:
            sd["val_fc1.weight"] = F.pad(sd["val_fc1.weight"], (0, delta_gf))
        if "val_ln.weight" in sd and sd["val_ln.weight"].shape[0] + delta_gf == net.val_ln.weight.shape[0]:
            sd["val_ln.weight"] = F.pad(sd["val_ln.weight"], (0, delta_gf), value=1.0)
        if "val_ln.bias" in sd and sd["val_ln.bias"].shape[0] + delta_gf == net.val_ln.bias.shape[0]:
            sd["val_ln.bias"] = F.pad(sd["val_ln.bias"], (0, delta_gf), value=0.0)
    if upgraded or upgraded_vb or upgraded_th:
        if upgraded or upgraded_vb:
            sd = {k: v for k, v in sd.items() if not k.startswith("value.") and (not upgraded_vb or not k.startswith("val_fc2."))}
        net.load_state_dict(sd, strict=False)
        if upgraded_th and getattr(net, "threat", None) is not None:
            nn.init.zeros_(net.threat.weight)
            nn.init.zeros_(net.threat.bias)
    else:
        net.load_state_dict(sd)
    return net


def upgrade_txv2_to_32k(src_dir, dst_dir, cardtext_path=None, dev="cpu", preserve_emb_id=True):
    """Upgrades a 4,096-bucket `TxV2` checkpoint to 32,768 canonical buckets:
    preserves 100% of `CardAdapter` + Transformer trunk + decoder + heads, swaps `emb.text` to the 32k table,
    and when `preserve_emb_id=True` transfers all exact-match 4k `emb_id` residuals (zero-initing unseen/collided
    verified cards and parking legacy collided 4k buckets in `16485..=20579`)."""
    net = load_dir(
        src_dir,
        torch.device(dev),
        upgrade_buckets=BUCKETS_32K,
        cardtext_path=cardtext_path,
        preserve_emb_id=preserve_emb_id,
    )
    save_dir(net, dst_dir)
    return net


TENSORS = ["emb", "ent1", "ent2", "glob1", "trunk1", "trunk2", "value", "act1", "act2", "query", "abias", "belief"]


def export(net, path, meta=None):
    """Writes the `.pmnet` file `net.rs` reads: a JSON header line, then little-endian f32 tensors"""
    sd = {k: v.detach().float().cpu() for k, v in net.state_dict().items()}
    if isinstance(net, Tx):
        # the card-text projection folded into the name embedding
        sd["emb.weight"] = net.emb.table().detach().float().cpu()
        names = [k for k in sd if k not in ("emb.text", "emb.proj")]
        cfg = {k: v for k, v in net.cfg.items() if k != "text"}
        header = {"arch": "tx", "config": cfg, "tensors": [[k, list(sd[k].shape)] for k in names], "meta": meta or {}}
    else:
        names = []
        for t in TENSORS:
            for part in ("weight", "bias"):
                k = f"{t}.{part}"
                if k in sd:
                    names.append(k)
        header = {"tensors": [[k, list(sd[k].shape)] for k in names], "meta": meta or {}}
    with open(path, "wb") as f:
        f.write(json.dumps(header).encode() + b"\n")
        for k in names:
            f.write(sd[k].contiguous().view(-1).numpy().astype("<f4", copy=False).tobytes())


def export_bundle(net, path, meta=None, fp16=True):
    """Writes a self-contained single-file `pmpt-v1` inference bundle (`TxV3`, `TxV2`, or `Tx`) with folded card
    embeddings so GPU workers (`infer_server.py --pmnet`) need zero external cardtext `.npy` files and stay well
    under Mana@Home's 256 MB R2 object cap (`~65 MB` for 34M, `~81 MB` for 40M, `~168 MB` for 85M)."""
    spec = arch_of(net)
    raw_sd = net.state_dict()
    sd = {}
    skip_keys = set()
    emb = getattr(net, "emb", None)
    if isinstance(emb, CardEmbV2):
        with torch.no_grad():
            folded = emb.table().detach().float().cpu()
        sd["emb.emb_id"] = folded.to(torch.float16) if fp16 else folded
        skip_keys.update({"emb.emb_id", "emb.text", "emb.norm.weight", "emb.w12.weight", "emb.w3.weight"})
    elif isinstance(emb, CardEmb) and getattr(emb, "text", None) is not None:
        with torch.no_grad():
            folded = emb.table().detach().float().cpu()
        sd["emb.weight"] = folded.to(torch.float16) if fp16 else folded
        skip_keys.update({"emb.weight", "emb.text", "emb.proj"})
        spec = {k: v for k, v in spec.items() if k != "text"}

    for k, v in raw_sd.items():
        if k in skip_keys or k.startswith("emb.norm.") or k.startswith("emb.w12.") or k.startswith("emb.w3."):
            continue
        t = v.detach().cpu()
        if fp16 and t.is_floating_point() and t.ndim >= 2:
            t = t.to(torch.float16)
        elif t.is_floating_point():
            t = t.float()
        sd[k] = t

    payload = {
        "format": "pmpt-v1",
        "arch": spec,
        "state_dict": sd,
        "meta": meta or {},
    }
    tmp = f"{path}.part"
    torch.save(payload, tmp)
    import os as _os

    _os.replace(tmp, path)


def load_bundle(path, dev=None):
    """Loads a single-file `pmpt-v1` inference bundle exported by `export_bundle` without requiring external cardtext."""
    map_loc = dev if dev is not None else "cpu"
    payload = torch.load(path, map_location=map_loc, weights_only=False)
    if not isinstance(payload, dict) or payload.get("format") != "pmpt-v1":
        raise ValueError(f"{path}: not a pmpt-v1 bundle")
    spec = dict(payload["arch"])
    arch_kind = spec.get("arch", "txv2")
    if arch_kind in ("txv2", "txv3") or arch_kind in TXV2_PRESETS or arch_kind in TXV3_PRESETS:
        spec["cardtext_path"] = "__frozen__"
    else:
        spec["text"] = 0
    net = build(spec)
    if dev is not None:
        net = net.to(dev)
    sd = {k: (v.float() if v.is_floating_point() else v) for k, v in payload["state_dict"].items()}
    if "belief_bias" not in sd and hasattr(net, "belief_bias"):
        sd["belief_bias"] = torch.zeros_like(net.belief_bias)
    net.load_state_dict(sd, strict=True)
    return net.eval()


def params(net):
    return sum(p.numel() for p in net.parameters())


if __name__ == "__main__":
    import sys

    torch.manual_seed(0)
    n = Net()
    export(n, sys.argv[1] if len(sys.argv) > 1 else "net.pmnet", {"kind": "random init"})
    print("params", params(n))
