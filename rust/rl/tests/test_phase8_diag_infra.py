"""Comprehensive verification suite for Phase 8 Wave 1 diagnostics/serving/soup/suite infrastructure:
- `archbench/constructed-train-1200` + `build_train_1200.py` strict OOD & C2 disjointness
- `infer_server.py` Obs-v6 (0x10, 129/81/93, tf=12), Obs-v5 (0x08), Obs-v4, aligned buckets,
  `w_a == 0` state-only fast-path, and double-buffered pinned staging round-trips
- `colab_phase7_soup.py` linear folded `CardEmbV2.table()`, Simplex outlier pruning & optimization,
  and lossless `(tau_pol, tau_val)` weight folding
- `colab_phase7_selfplay.py` & `colab_phase7_eval.py` defaults, `RLIMIT_NOFILE`, `+dyn_iters=1`,
  `hardening-v3`, strided C2 deals, and Phase 8 presets
"""

import inspect
import json
import math
import os
import queue
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import unittest
import warnings
from pathlib import Path

import numpy as np
import torch
import torch._dynamo
import torch.nn as nn

RL_DIR = Path(__file__).resolve().parents[1]
REPO_ROOT = RL_DIR.parents[1]
if str(RL_DIR) not in sys.path:
    sys.path.insert(0, str(RL_DIR))

import build_train_1200
import colab_phase7_eval
import colab_phase7_selfplay
import colab_phase7_soup
import infer_server
import model as rl_model


def _make_wire_request(req_id, B, w_e, w_a, need_h, obs_ver, rng):
    gf, ef, af, rk = infer_server.obs_dims_for_ver(obs_ver)
    rel_sh = (B, w_e, rk) if rk > 1 else (B, w_e)
    glob = rng.standard_normal((B, gf)).astype(np.float16)
    eids = rng.integers(1, 256, size=(B, w_e), dtype=np.uint16)
    ents = rng.standard_normal((B, w_e, ef)).astype(np.float16)
    em = np.ones((B, w_e), dtype=np.bool_)
    eridx = np.full(rel_sh, 255, dtype=np.uint8)
    ertyp = np.zeros(rel_sh, dtype=np.uint8)
    if w_e >= 2:
        if rk > 1:
            eridx[:, 0, 0] = 1
            ertyp[:, 0, 0] = 1
        else:
            eridx[:, 0] = 1
            ertyp[:, 0] = 1
    aids = rng.integers(1, 256, size=(B, w_a), dtype=np.uint16)
    acts = rng.standard_normal((B, w_a, af)).astype(np.float16)
    am = np.ones((B, w_a), dtype=np.bool_)
    aent = np.full((B, w_a), 255, dtype=np.uint8)
    if w_a > 0 and w_e > 0:
        aent[:, 0] = 0

    hdr = struct.pack("<IIHHB3x", req_id, B, w_e, w_a, int(bool(need_h)))
    payload = (
        glob.tobytes()
        + eids.tobytes()
        + ents.tobytes()
        + em.tobytes()
        + eridx.tobytes()
        + ertyp.tobytes()
        + aids.tobytes()
        + acts.tobytes()
        + am.tobytes()
        + aent.tobytes()
    )
    assert len(payload) == infer_server.wire_payload_bytes(B, w_e, w_a, obs_ver=obs_ver)
    batch_dict = {
        "glob": torch.from_numpy(glob.astype(np.float32)),
        "ents": torch.from_numpy(ents.astype(np.float32)),
        "ent_ids": torch.from_numpy(eids.astype(np.int64)),
        "ent_mask": torch.from_numpy(em),
        "ent_rel_idx": torch.from_numpy(eridx.astype(np.int64)),
        "ent_rel_type": torch.from_numpy(ertyp.astype(np.int64)),
        "acts": torch.from_numpy(acts.astype(np.float32)),
        "act_ids": torch.from_numpy(aids.astype(np.int64)),
        "act_mask": torch.from_numpy(am),
        "act_ent_idx": torch.from_numpy(aent.astype(np.int64)),
    }
    return hdr, payload, batch_dict


class TestPhase8DiagInfra(unittest.TestCase):
    def test_train_1200_suite_zero_ood_and_c2_overlap(self):
        suite_path = REPO_ROOT / "archbench/constructed-train-1200/suite.json"
        self.assertTrue(suite_path.exists(), "constructed-train-1200/suite.json missing")
        suite = json.loads(suite_path.read_text(encoding="utf-8"))
        self.assertEqual(suite["suite"], "constructed-train@1200")
        self.assertTrue(suite["mulligans"])
        self.assertEqual(len(suite["decks"]), 1200)
        self.assertEqual(suite["deals"], 1200 * 1199)

        ood = json.loads((REPO_ROOT / "archbench/constructed-ood-1/suite.json").read_text(encoding="utf-8"))
        c2 = json.loads((REPO_ROOT / "archbench/constructed-2/suite.json").read_text(encoding="utf-8"))
        ood_files = {d["file"] for d in ood["decks"]}
        ood_hashes = {d["fnv64"] for d in ood["decks"]}
        c2_files = {d["file"] for d in c2["decks"]}
        c2_hashes = {d["fnv64"] for d in c2["decks"]}

        ood_nonbasic = set()
        for d in ood["decks"]:
            bag = build_train_1200.parse_deck_cards((REPO_ROOT / d["file"]).read_text(encoding="utf-8"))
            ood_nonbasic.update(k for k in bag if k not in build_train_1200.ALL_BASIC_NAMES)

        t1200_nonbasic = set()
        seen_hashes = set()
        for d in suite["decks"]:
            self.assertNotIn(d["file"], ood_files)
            self.assertNotIn(d["fnv64"], ood_hashes)
            self.assertNotIn(d["file"], c2_files)
            self.assertNotIn(d["fnv64"], c2_hashes)
            self.assertNotIn(d["fnv64"], seen_hashes)
            seen_hashes.add(d["fnv64"])

            txt = (REPO_ROOT / d["file"]).read_text(encoding="utf-8")
            self.assertEqual(build_train_1200.fnv64(txt), d["fnv64"])
            bag = build_train_1200.parse_deck_cards(txt)
            self.assertEqual(sum(bag.values()), 60)
            t1200_nonbasic.update(k for k in bag if k not in build_train_1200.ALL_BASIC_NAMES)

        self.assertEqual(len(t1200_nonbasic & ood_nonbasic), 0)

    def test_infer_server_bucket_alignment_and_obsv6_handshakes(self):
        self.assertEqual(infer_server._COMPILE_B_BUCKETS, (64, 512))
        for wb in infer_server._COMPILE_B_BUCKETS:
            self.assertEqual(wb % 64, 0)
        for we in infer_server._COMPILE_E_BUCKETS_V56:
            self.assertEqual((1 + we) % 16, 0)
        for we in infer_server._COMPILE_E_BUCKETS_V4:
            self.assertEqual((1 + we) % 16, 0)
        for wa in infer_server._COMPILE_A_BUCKETS:
            self.assertEqual(wa % 16, 0)
        self.assertEqual(infer_server._bucket_up_e(1, infer_server._COMPILE_E_BUCKETS_V56), 31)
        self.assertEqual(infer_server._bucket_up_e(50, infer_server._COMPILE_E_BUCKETS_V56), 63)
        self.assertEqual(infer_server._bucket_up_e(90, infer_server._COMPILE_E_BUCKETS_V56), 111)
        self.assertEqual(infer_server._bucket_up_e(96, infer_server._COMPILE_E_BUCKETS_V56), 111)

        ct4k = str(RL_DIR / "data/cardtext_v2_4k.npy")
        # 1. Obs-v5 TxV2 (threat_dim=8) -> flag 0x08, tf=8
        net_v5 = rl_model.TxV2(
            d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
            glob_f=113, ent_f=65, act_f=77, threat_dim=8, cardtext_path=ct4k,
        ).eval()
        infer_server.freeze_card_emb(net_v5)
        hs5 = infer_server.pack_handshake(net_v5)
        dim5, bkt5, trk5, flg5 = struct.unpack("<IIIB", hs5[:13])
        self.assertEqual((dim5, bkt5, trk5), (256, 4096, 64))
        self.assertEqual(flg5, 0x80 | 0x08 | 0x04 | 0x02 | 0x01)
        exp_len5 = 13 + (4096 * 256 + 256 * 64 + 256 + 8 * 64 + 8) * 4
        self.assertEqual(len(hs5), exp_len5)

        # 2. Obs-v6 TxV2 (129/81/93) with legacy 8-row threat head -> flag 0x10, padded to tf=12 with NaN bias[8:12]
        net_v6_8 = rl_model.TxV2(
            d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
            glob_f=129, ent_f=81, act_f=93, threat_dim=8, cardtext_path=ct4k,
        ).eval()
        infer_server.freeze_card_emb(net_v6_8)
        hs6_8 = infer_server.pack_handshake(net_v6_8)
        _, _, _, flg6_8 = struct.unpack("<IIIB", hs6_8[:13])
        self.assertEqual(flg6_8, 0x80 | 0x10 | 0x04 | 0x02 | 0x01)
        exp_len6 = 13 + (4096 * 256 + 256 * 64 + 256 + 12 * 64 + 12) * 4
        self.assertEqual(len(hs6_8), exp_len6)
        tb_tail = np.frombuffer(hs6_8[-12 * 4 :], dtype="<f4")
        self.assertTrue(np.isfinite(tb_tail[:8]).all())
        self.assertTrue(np.isnan(tb_tail[8:]).all())

        # 3. Obs-v6 TxV3 (`arch="txv3"`, 129/81/93, native 12-row threat head, dueling_act_q=1) -> flag 0x10, exact tf=12
        net_v6_12 = rl_model.TxV3(
            d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
            text_dim=1088, glob_f=129, ent_f=81, act_f=93, threat_dim=12, cardtext_path=ct4k,
        ).eval()
        nn.init.constant_(net_v6_12.threat.bias, 0.375)
        infer_server.freeze_card_emb(net_v6_12)
        hs6_12 = infer_server.pack_handshake(net_v6_12)
        self.assertEqual(len(hs6_12), exp_len6)
        tb_12 = np.frombuffer(hs6_12[-12 * 4 :], dtype="<f4")
        self.assertTrue(np.allclose(tb_12, 0.375))

    def test_infer_engine_obsv6_double_buffer_and_zero_action_fastpath(self):
        rng = np.random.default_rng(42)
        ct4k = str(RL_DIR / "data/cardtext_v2_4k.npy")
        torch.manual_seed(7)
        net = rl_model.TxV3(
            d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
            text_dim=1088, glob_f=129, ent_f=81, act_f=93, threat_dim=12, cardtext_path=ct4k,
        ).eval()
        infer_server.freeze_card_emb(net)
        net_prep, hs, state_net = infer_server._prepare_model(net, torch.device("cpu"), amp=0, do_compile=False)
        eng = infer_server.InferEngine(
            net_prep, torch.device("cpu"), amp=False, max_batch=64, wait_ms=0.2, compiled=False, state_net=state_net
        )
        try:
            # 1. Standard Obs-v6 batch (need_h=1, w_e=31, w_a=16)
            _, payload1, b1 = _make_wire_request(11, 4, 31, 16, True, 6, rng)
            q1 = queue.Queue()
            eng.enqueue_v2(11, 4, 31, 16, 1, memoryview(payload1), q1)
            frame1 = q1.get(timeout=5.0)
            rid, rB, rtrunk = struct.unpack("<III", frame1[:12])
            self.assertEqual((rid, rB, rtrunk), (11, 4, 64))
            off = 12
            v_srv = np.frombuffer(frame1, dtype="<f4", count=4, offset=off)
            off += 4 * 4
            l_srv = np.frombuffer(frame1, dtype="<f4", count=4 * 16, offset=off).reshape(4, 16)
            off += 4 * 16 * 4
            aq_srv = np.frombuffer(frame1, dtype="<f2", count=4 * 16, offset=off).reshape(4, 16)
            off += 4 * 16 * 2
            h_srv = np.frombuffer(frame1, dtype="<f4", count=4 * 64, offset=off).reshape(4, 64)

            with torch.no_grad():
                l_ref, v_ref_bins, h_ref, aq_ref = net.forward_with_act_q(b1)
                v_ref = rl_model.hl_gauss_to_logit(v_ref_bins).numpy()
            np.testing.assert_allclose(v_srv, v_ref, atol=1e-4)
            np.testing.assert_allclose(l_srv, l_ref.numpy(), atol=1e-4)
            np.testing.assert_allclose(aq_srv.astype(np.float32), aq_ref.numpy(), atol=2e-3)
            np.testing.assert_allclose(h_srv, h_ref.numpy(), atol=1e-4)

            # 2. State-only wave (`w_a == 0`, skipping `_decode_actions` & `act_q_head`)
            _, payload0, b0 = _make_wire_request(22, 3, 15, 0, True, 6, rng)
            q0 = queue.Queue()
            eng.enqueue_v2(22, 3, 15, 0, 1, memoryview(payload0), q0)
            frame0 = q0.get(timeout=5.0)
            rid0, rB0, rtrunk0 = struct.unpack("<III", frame0[:12])
            self.assertEqual((rid0, rB0, rtrunk0), (22, 3, 64))
            self.assertEqual(len(frame0), 12 + 3 * 4 + 3 * 64 * 4)
            v0_srv = np.frombuffer(frame0, dtype="<f4", count=3, offset=12)
            h0_srv = np.frombuffer(frame0, dtype="<f4", count=3 * 64, offset=12 + 12).reshape(3, 64)
            # Compare against full forward with 1 dummy action (encoder+trunk+val must match identically!)
            b0_full = dict(
                b0,
                acts=torch.zeros((3, 1, 93)),
                act_ids=torch.zeros((3, 1), dtype=torch.long),
                act_mask=torch.ones((3, 1), dtype=torch.bool),
                act_ent_idx=torch.full((3, 1), 255, dtype=torch.long),
            )
            with torch.no_grad():
                _, v0_bins, h0_ref = net(b0_full)[:3]
                v0_ref = rl_model.hl_gauss_to_logit(v0_bins).numpy()
            np.testing.assert_allclose(v0_srv, v0_ref, atol=1e-4)
            np.testing.assert_allclose(h0_srv, h0_ref.numpy(), atol=1e-4)

            # 3. Concurrent multi-thread wave stress-test across both staging slots [0, 1]
            errs = []

            def _worker(tid):
                try:
                    local_rng = np.random.default_rng(100 + tid)
                    for step in range(6):
                        wa = 0 if step % 3 == 0 else 8
                        need_h = step % 2 == 0
                        _, p_bytes, _ = _make_wire_request(1000 + tid * 10 + step, 2, 15, wa, need_h, 6, local_rng)
                        rq = queue.Queue()
                        eng.enqueue_v2(1000 + tid * 10 + step, 2, 15, wa, int(need_h), memoryview(p_bytes), rq)
                        fr = rq.get(timeout=5.0)
                        self.assertFalse(isinstance(fr, Exception))
                        got_id, got_b, got_t = struct.unpack("<III", fr[:12])
                        self.assertEqual((got_id, got_b, got_t), (1000 + tid * 10 + step, 2, 64 if need_h else 0))
                except Exception as ex:
                    errs.append(ex)

            threads = [threading.Thread(target=_worker, args=(t,)) for t in range(6)]
            for t in threads:
                t.start()
            for t in threads:
                t.join()
            self.assertEqual(errs, [])
        finally:
            eng.stop()

    def test_soup_folded_cardtext_simplex_and_temperature_folding(self):
        ct4k = str(RL_DIR / "data/cardtext_v2_4k.npy")
        arch = {
            "arch": "txv3",
            "d": 64,
            "heads": 4,
            "layers": 2,
            "ff": 128,
            "act_layers": 1,
            "buckets": 4096,
            "text_dim": 1152,
            "glob_f": 129,
            "ent_f": 81,
            "act_f": 93,
            "threat_dim": 12,
        }
        torch.manual_seed(50)
        base_m = rl_model.build(dict(arch, cardtext_path=ct4k)).eval()
        nn.init.normal_(base_m.emb.w12.weight, std=0.25)
        nn.init.normal_(base_m.emb.w3.weight, std=0.25)
        nn.init.normal_(base_m.abias[2].weight, std=0.3)
        nn.init.normal_(base_m.abias[2].bias, std=0.2)
        base_sd = {k: v.clone() for k, v in base_m.state_dict().items() if k != "emb.text"}

        member_sds = []
        member_tables = []
        for seed in (101, 202, 303):
            torch.manual_seed(seed)
            m = rl_model.build(dict(arch, cardtext_path=ct4k)).eval()
            m.load_state_dict(base_sd, strict=False)
            with torch.no_grad():
                for name, p in m.named_parameters():
                    if name == "emb.emb_id":
                        p[1:500].normal_(std=0.1)
                    elif p.is_floating_point():
                        p.add_(torch.randn_like(p) * 0.08)
                member_tables.append(m.emb.table().detach().clone())
            sd = {k: v.clone() for k, v in m.state_dict().items() if k != "emb.text"}
            member_sds.append(sd)

        alpha = [0.5, 0.3, 0.2]
        target_table = alpha[0] * member_tables[0] + alpha[1] * member_tables[1] + alpha[2] * member_tables[2]

        naive_sd = colab_phase7_soup._weighted_state_dict(member_sds, alpha)
        m_naive = rl_model.build(dict(arch, cardtext_path=ct4k)).eval()
        m_naive.load_state_dict(naive_sd, strict=False)
        naive_diff = (m_naive.emb.table() - target_table).abs().max().item()
        self.assertGreater(naive_diff, 1e-2, "SwiGLU nonlinearity should distort naive weight-averaged table")

        folded_sd = colab_phase7_soup.fold_card_table_into_soup(
            dict(naive_sd), member_sds, alpha, arch, rl_model, cardtext_path=ct4k
        )
        m_folded = rl_model.build(dict(arch, cardtext_path=ct4k)).eval()
        m_folded.load_state_dict(folded_sd, strict=False)
        folded_diff = (m_folded.emb.table() - target_table).abs().max().item()
        rel_diff = folded_diff / max(1.0, target_table.abs().max().item())
        self.assertLess(folded_diff, 1e-4, f"folded table must match linear table average in fp32, got {folded_diff}")
        self.assertLess(rel_diff, 5e-6, f"folded table relative error too large: {rel_diff}")
        p_bar = (
            alpha[0] * (member_tables[0] - member_sds[0]["emb.emb_id"])
            + alpha[1] * (member_tables[1] - member_sds[1]["emb.emb_id"])
            + alpha[2] * (member_tables[2] - member_sds[2]["emb.emb_id"])
        )
        proj_err_folded = (m_folded.emb.projected_text() - p_bar).norm().item()
        proj_err_naive = (m_naive.emb.projected_text() - p_bar).norm().item()
        self.assertLess(proj_err_folded, proj_err_naive * 0.80)

        # Verify Simplex outlier pruning + lossless temperature weight folding (including `abias.2`!)
        torch.manual_seed(777)
        B, E, A, P = 16, 6, 4, 8
        pi = torch.softmax(torch.randn(B, A) * 3.0, dim=-1)
        calib_batches = [
            {
                "glob": torch.randn(B, 129),
                "ents": torch.randn(B, E, 81),
                "ent_ids": torch.randint(1, 500, (B, E)),
                "ent_mask": torch.ones(B, E, dtype=torch.bool),
                "ent_rel_idx": torch.full((B, E, 3), 255, dtype=torch.long),
                "ent_rel_type": torch.zeros((B, E, 3), dtype=torch.long),
                "acts": torch.randn(B, A, 93),
                "act_ids": torch.randint(1, 500, (B, A)),
                "act_mask": torch.ones(B, A, dtype=torch.bool),
                "act_ent_idx": torch.full((B, A), 255, dtype=torch.long),
                "pi": pi,
                "has_pol": torch.ones(B, dtype=torch.bool),
                "z": torch.randint(0, 2, (B,)).float(),
                "pool": torch.randint(1, 500, (B, P)),
                "pool_mask": torch.ones(B, P, dtype=torch.bool),
                "hid": (torch.rand(B, P) < 0.1).float(),
            }
        ]
        # Corrupt member 2 into a degraded outlier basin
        bad_sd = {k: (v * 8.0 if v.is_floating_point() else v.clone()) for k, v in member_sds[2].items()}
        opt_w, opt_m, mem_m = colab_phase7_soup.optimize_simplex_weights(
            [member_sds[0], member_sds[1], bad_sd],
            arch,
            calib_batches,
            torch.device("cpu"),
            rl_model,
            fold_cardtext=True,
            cardtext_path=ct4k,
            outlier_tol=0.05,
        )
        self.assertEqual(opt_w[2], 0.0, "corrupted outlier basin must be pruned to weight 0.0")
        self.assertAlmostEqual(sum(opt_w), 1.0, places=5)
        self.assertLessEqual(opt_m[0], min(m[0] for m in mem_m) + 1e-5)

        cal_sd, tau_pol, tau_val = colab_phase7_soup.calibrate_and_fold_temperatures(
            folded_sd, arch, calib_batches, torch.device("cpu"), rl_model, cardtext_path=ct4k
        )
        m_cal = rl_model.build(dict(arch, cardtext_path=ct4k)).eval()
        m_cal.load_state_dict(cal_sd, strict=False)
        with torch.no_grad():
            lg_before, v_before, _ = m_folded(calib_batches[0])[:3]
            lg_after, v_after, _ = m_cal(calib_batches[0])[:3]
        np.testing.assert_allclose(lg_after.numpy(), (lg_before / tau_pol).numpy(), atol=1e-4)
        np.testing.assert_allclose(v_after.numpy(), (v_before / tau_val).numpy(), atol=1e-4)

    def test_selfplay_and_eval_phase8_configs_and_presets(self):
        self.assertEqual(inspect.signature(colab_phase7_selfplay.wait_unix).parameters["timeout"].default, 360.0)
        self.assertEqual(inspect.signature(colab_phase7_eval.wait_unix).parameters["timeout"].default, 360.0)
        self.assertGreaterEqual(colab_phase7_selfplay.raise_nofile_limit(4096), 4096)

        # Verify `--compile-server` / `--compile` defaults to 0 (opt-in) in both runners
        sp_ap = colab_phase7_selfplay.build_arg_parser()
        self.assertEqual(sp_ap.parse_args(["--round", "r29"]).compile_server, 0)
        self.assertEqual(sp_ap.parse_args(["--round", "r29", "--compile-server"]).compile_server, 1)
        self.assertEqual(sp_ap.parse_args(["--round", "r29", "--compile-server", "1"]).compile_server, 1)
        self.assertEqual(sp_ap.parse_args(["--round", "r29", "--compile-server", "0"]).compile_server, 0)
        self.assertEqual(sp_ap.parse_args(["--round", "r29", "--no-compile-server"]).compile_server, 0)

        ev_ap = colab_phase7_eval.build_arg_parser()
        self.assertEqual(ev_ap.parse_args(["--preset", "p8_gate1"]).compile, 0)
        self.assertEqual(ev_ap.parse_args(["--preset", "p8_gate1", "--compile"]).compile, 1)
        self.assertEqual(ev_ap.parse_args(["--preset", "p8_gate1", "--compile", "1"]).compile, 1)
        self.assertEqual(ev_ap.parse_args(["--preset", "p8_gate1", "--compile-server"]).compile, 1)
        self.assertEqual(ev_ap.parse_args(["--preset", "p8_gate1", "--compile", "0"]).compile, 0)
        self.assertEqual(ev_ap.parse_args(["--preset", "p8_gate1", "--no-compile"]).compile, 0)

        cfg = colab_phase7_selfplay.build_ismcts_cfg(
            sock_path="/tmp/t.sock",
            iters=512,
            samples=8,
            cpuct=1000,
            vloss=16,
            threat_w=500,
            playout=2,
            prog_worlds=1,
            forced_k=200,
            act_q_fpu=1,
            temp=1000,
            temp_turn=12,
            dyn_iters=1,
        )
        self.assertIn("+dyn_iters=1", cfg)
        self.assertIn("+act_q_fpu=1", cfg)

        for preset in ("p8_gate1", "p8_gate2b", "p8_final_256", "p8_final_1024", "p8_stress"):
            spec = colab_phase7_eval.build_spec(preset, 16, 2, dyn_iters=1)
            self.assertGreaterEqual(len(spec), 4)
            self.assertEqual(spec[-1][0], "host@s6")
            self.assertIn("+dyn_iters=1", spec[0][2])

        self.assertEqual(math.gcd(5, 42), 1)
        self.assertEqual(math.gcd(5, 42 * 41), 1)

        with tempfile.TemporaryDirectory() as td:
            os.makedirs(os.path.join(td, "archbench", "constructed-2"), exist_ok=True)
            os.symlink(
                str(REPO_ROOT / "archbench/constructed-2/suite.json"),
                os.path.join(td, "archbench", "constructed-2", "suite.json"),
            )
            os.symlink(
                str(REPO_ROOT / "archbench/constructed-train-1200"),
                os.path.join(td, "archbench", "constructed-train-1200"),
            )
            os.symlink(str(REPO_ROOT / "Mage.Server"), os.path.join(td, "Mage.Server"))
            hdir = colab_phase7_selfplay.build_hardening_v3_suite(td)
            hsuite = json.loads(Path(hdir, "suite.json").read_text())
            self.assertEqual(hsuite["suite"], "hardening@3")
            self.assertTrue(hsuite["mulligans"])
            self.assertGreaterEqual(len(hsuite["decks"]), 25)

    def test_soup_cli_end_to_end_offline(self):
        ct4k = str(RL_DIR / "data/cardtext_v2_4k.npy")
        with tempfile.TemporaryDirectory() as td:
            m_dirs = []
            for idx, seed in enumerate((11, 22)):
                torch.manual_seed(seed)
                net = rl_model.TxV3(
                    d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
                    text_dim=1088, glob_f=129, ent_f=81, act_f=93, threat_dim=12, cardtext_path=ct4k,
                ).eval()
                mdir = os.path.join(td, f"m{idx}")
                rl_model.save_dir(net, mdir)
                m_dirs.append(mdir)

            proc = subprocess.run(
                [
                    sys.executable,
                    str(RL_DIR / "colab_phase7_soup.py"),
                    "--name",
                    "unit-txv3-soup",
                    "--members",
                    *m_dirs,
                    "--cardtext",
                    ct4k,
                    "--work-dir",
                    td,
                    "--no-upload",
                ],
                capture_output=True,
                text=True,
                check=True,
            )
            self.assertIn("SOUP verified unit-txv3-soup", proc.stdout)
            out_dir = os.path.join(td, "out", "unit-txv3-soup")
            self.assertTrue(os.path.exists(os.path.join(out_dir, "net.pt")))
            rep = json.loads(Path(out_dir, "report.json").read_text())
            self.assertTrue(rep["folded_cardtext"])
            self.assertEqual(len(rep["weights"]), 2)

    def test_cross_language_rust_archbench_and_selfplay_obsv6_smoke(self):
        ab_bin = REPO_ROOT / "rust/target/release/archbench"
        sp_bin = REPO_ROOT / "rust/target/release/selfplay"
        if not (ab_bin.exists() and sp_bin.exists()):
            self.skipTest("release archbench/selfplay binaries not built")

        ct4k = str(RL_DIR / "data/cardtext_v2_4k.npy")
        with tempfile.TemporaryDirectory() as td:
            v6_dir = os.path.join(td, "ckpt_v6")
            v5_dir = os.path.join(td, "ckpt_v5")
            torch.manual_seed(31)
            net_v6 = rl_model.TxV3(
                d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
                text_dim=1088, glob_f=129, ent_f=81, act_f=93, threat_dim=12, cardtext_path=ct4k,
            ).eval()
            rl_model.save_dir(net_v6, v6_dir)

            torch.manual_seed(32)
            net_v5 = rl_model.TxV2(
                d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
                glob_f=113, ent_f=65, act_f=77, threat_dim=8, cardtext_path=ct4k,
            ).eval()
            rl_model.save_dir(net_v5, v5_dir)

            sock_v6 = f"/tmp/pm_xl_v6_{os.getpid()}.sock"
            sock_v5 = f"/tmp/pm_xl_v5_{os.getpid()}.sock"
            for sp in (sock_v6, sock_v5):
                if os.path.exists(sp):
                    os.unlink(sp)

            srv_proc = subprocess.Popen(
                [
                    sys.executable,
                    "-u",
                    str(RL_DIR / "infer_server.py"),
                    "--models",
                    f"unix://{sock_v6}={v6_dir},unix://{sock_v5}={v5_dir}",
                    "--port",
                    "-1",
                    "--device",
                    "cpu",
                    "--max-batch",
                    "64",
                    "--wait-ms",
                    "0.2",
                ],
                cwd=str(RL_DIR),
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
            )
            try:
                self.assertTrue(colab_phase7_eval.wait_unix(sock_v6, timeout=30.0))
                self.assertTrue(colab_phase7_eval.wait_unix(sock_v5, timeout=30.0))

                ent_v6 = (
                    f"cfg:policy=ismcts+net=unix://{sock_v6}+hide=1+iters=16+samples=2+cpuct=1000"
                    f"+leaf_blend=1000+gumbel_root=1+multi_tree=1+mulligan_net=1+width=16+consider=8"
                    f"+extra_turns=1+belief_ms=1+fpu_vnode=1+solver=1+vloss=4+threat_w=500+playout=2"
                    f"+prog_worlds=1+act_q_fpu=1+dyn_iters=1"
                )
                ent_v5 = (
                    f"cfg:policy=ismcts+net=unix://{sock_v5}+hide=1+iters=16+samples=2+cpuct=1000"
                    f"+leaf_blend=1000+gumbel_root=1+multi_tree=1+mulligan_net=1+width=16+consider=8"
                    f"+extra_turns=1+belief_ms=1+fpu_vnode=1+solver=1+vloss=4+threat_w=500+playout=2"
                    f"+prog_worlds=1"
                )
                ab_res = subprocess.run(
                    [
                        str(ab_bin),
                        "--suite",
                        str(REPO_ROOT / "archbench/constructed-train-1200"),
                        "--deal-stride",
                        "5",
                        "--deal-offset",
                        "758",
                        "--deals",
                        "1",
                        "--jobs",
                        "2",
                        "--entrants",
                        f"{ent_v6},{ent_v5}",
                    ],
                    cwd=str(REPO_ROOT),
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("(0 failed)", ab_res.stdout)

                sp_out = os.path.join(td, "shards")
                os.makedirs(sp_out, exist_ok=True)
                sp_res = subprocess.run(
                    [
                        str(sp_bin),
                        "--out",
                        sp_out,
                        "--repo",
                        str(REPO_ROOT),
                        "--suite",
                        str(REPO_ROOT / "archbench/constructed-train-1200"),
                        "--learner",
                        ent_v6 + "+temp=1000+temp_turn=8",
                        "--opponents",
                        f"self*1;{ent_v5}*1",
                        "--games",
                        "4",
                        "--jobs",
                        "2",
                        "--keep",
                        "1000",
                        "--fast",
                        "ismcts:8",
                        "--seed",
                        "8000",
                        "--tag",
                        "29",
                    ],
                    cwd=str(REPO_ROOT),
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertEqual(sp_res.returncode, 0)

                # Compact live Obs-v6 shards via `data.compact_dir`, load into `Data`, and run Simplex + temp-calibrated soup CLI!
                import data as rl_data

                rl_data.compact_dir(sp_out, min_shards=0)
                ds = rl_data.Data([sp_out], target_buckets=4096)
                self.assertGreater(len(ds.game), 0)

                v6_dir_b = os.path.join(td, "ckpt_v6_b")
                torch.manual_seed(33)
                net_v6_b = rl_model.TxV3(
                    d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
                    text_dim=1088, glob_f=129, ent_f=81, act_f=93, threat_dim=12, cardtext_path=ct4k,
                ).eval()
                rl_model.save_dir(net_v6_b, v6_dir_b)

                soup_res = subprocess.run(
                    [
                        sys.executable,
                        str(RL_DIR / "colab_phase7_soup.py"),
                        "--name",
                        "xl-calibrated-soup",
                        "--members",
                        v6_dir,
                        v6_dir_b,
                        "--calibrate-rounds",
                        sp_out,
                        "--cardtext",
                        ct4k,
                        "--work-dir",
                        td,
                        "--no-upload",
                    ],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("SOUP optimal Simplex weights:", soup_res.stdout)
                self.assertIn("SOUP folded temperatures:", soup_res.stdout)
                self.assertIn("SOUP verified xl-calibrated-soup", soup_res.stdout)
            finally:
                srv_proc.terminate()
                try:
                    srv_proc.wait(timeout=5)
                except Exception:
                    srv_proc.kill()
                if srv_proc.stdout is not None:
                    srv_proc.stdout.close()
                for sp in (sock_v6, sock_v5):
                    if os.path.exists(sp):
                        os.unlink(sp)

    def test_compiled_infer_engine_zero_recompiles_and_no_warnings(self):
        from torch._dynamo.backends.common import aot_autograd

        ct4k = str(RL_DIR / "data/cardtext_v2_4k.npy")
        rng = np.random.default_rng(2026)
        torch._dynamo.reset()
        infer_server._configure_dynamo_for_server()
        self.assertGreaterEqual(torch._dynamo.config.recompile_limit, 256)
        self.assertGreaterEqual(torch._dynamo.config.cache_size_limit, 256)
        self.assertFalse(torch._dynamo.config.automatic_dynamic_shapes)

        # Count exact AOTAutograd graph compilations across 3 distinct models (TxV2 v5, TxV3 v6, Tx v4)
        # and verify `dynamic=False` (zero SymInts / zero symbolic_shapes relational guard warnings!).
        comp_cnt = {"n": 0}
        orig_compile = torch.compile

        def _fw_compiler(gm, ex):
            comp_cnt["n"] += 1
            return gm.forward

        aot_be = aot_autograd(fw_compiler=_fw_compiler)

        def _counting_compile(mod, *args, **kwargs):
            self.assertEqual(kwargs.get("mode", "default"), "default")
            self.assertIs(kwargs.get("dynamic"), False)
            return orig_compile(mod, backend=aot_be, dynamic=False)

        models = [
            rl_model.TxV2(
                d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
                glob_f=113, ent_f=65, act_f=77, threat_dim=8, cardtext_path=ct4k,
            ).eval(),
            rl_model.TxV3(
                d=64, heads=4, layers=2, ff=128, act_layers=1, buckets=4096,
                text_dim=1088, glob_f=129, ent_f=81, act_f=93, threat_dim=12, cardtext_path=ct4k,
            ).eval(),
            rl_model.Tx(
                d=64, heads=4, layers=2, ff=128, dim=32, trunk=64,
                val_mlp=1, val_bins=51, gelu=1, glob_f=97, rel=1, act_ent=1, threat_head=1,
            ).eval(),
        ]
        for m in models:
            infer_server.freeze_card_emb(m)

        engines = []
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            torch.compile = _counting_compile
            try:
                for idx, m in enumerate(models):
                    c_m, _, s_m = infer_server._prepare_model(m, torch.device("cpu"), amp=0, do_compile=True)
                    engines.append(
                        infer_server.InferEngine(
                            c_m, torch.device("cpu"), amp=False, max_batch=512, wait_ms=0.0,
                            compiled=True, label=f"cm{idx}", state_net=s_m,
                        )
                    )
            finally:
                torch.compile = orig_compile

            try:
                # 12 static graphs (TxV2 v5) + 12 static graphs (TxV3 v6) + 8 static graphs (Tx v4) = 32 warmup graphs
                self.assertEqual(comp_cnt["n"], 32)

                # 1. Sweep in-bucket B in (1..512), w_e in (1..95), w_a in (0..32) across all 3 compiled engines -> 0 new compiles!
                for eng, ver in zip(engines, (5, 6, 4)):
                    we_list = (7, 31, 63, 79) if ver == 4 else (1, 15, 31, 55, 63, 95)
                    for B in (1, 5, 16, 64, 128, 256, 512):
                        for we in we_list:
                            for wa in (0, 8, 16, 32):
                                _, p_bytes, _ = _make_wire_request(1, B, we, wa, 0, ver, rng)
                                rq = queue.Queue()
                                eng.enqueue_v2(1, B, we, wa, 0, memoryview(p_bytes), rq)
                                fr = rq.get(timeout=5.0)
                                self.assertFalse(isinstance(fr, Exception))
                                _, got_b, _ = struct.unpack("<III", fr[:12])
                                self.assertEqual(got_b, B)

                self.assertEqual(comp_cnt["n"], 32, "must incur 0 post-warmup recompiles across in-bounds B=1..512")

                # 2. Sweep OUT-OF-BUCKET outlier requests (`max_a > 32`, `raw_e > max_e`, `tot_B > 512`) on compiled TxV3:
                # must route to uncompiled `eager_net` / `eager_state_net` with 0 recompiles AND exact numerical parity!
                eng_v6 = engines[1]
                ref_v6 = models[1]
                for req_id, B, we, wa, need_h in [
                    (901, 6, 20, 40, 0),    # raw_a = 40 > 32
                    (902, 4, 31, 48, 1),    # raw_a = 48 > 32 + trunk hidden states
                    (903, 3, 120, 16, 0),   # raw_e = 120 > 111
                    (904, 3, 120, 0, 1),    # raw_e = 120 > 111 on state_only wave
                    (905, 520, 15, 8, 0),   # tot_B = 520 > 512
                    (906, 520, 15, 0, 0),   # tot_B = 520 > 512 on state_only wave
                ]:
                    _, p_bytes, b_ref = _make_wire_request(req_id, B, we, wa, need_h, 6, rng)
                    rq = queue.Queue()
                    eng_v6.enqueue_v2(req_id, B, we, wa, need_h, memoryview(p_bytes), rq)
                    fr = rq.get(timeout=5.0)
                    self.assertFalse(isinstance(fr, Exception))
                    rid_got, b_got, trk_got = struct.unpack("<III", fr[:12])
                    self.assertEqual((rid_got, b_got, trk_got), (req_id, B, 64 if need_h else 0))
                    v_got = np.frombuffer(fr, dtype="<f4", count=B, offset=12)
                    if wa > 0:
                        l_got = np.frombuffer(fr, dtype="<f4", count=B * wa, offset=12 + B * 4).reshape(B, wa)
                        with torch.no_grad():
                            l_exp, v_bins_exp, _, _ = ref_v6.forward_with_act_q(b_ref)
                            v_exp = rl_model.hl_gauss_to_logit(v_bins_exp).numpy()
                        np.testing.assert_allclose(v_got, v_exp, atol=1e-4)
                        np.testing.assert_allclose(l_got, l_exp.numpy(), atol=1e-4)
                    else:
                        b0_dummy = dict(
                            b_ref,
                            acts=torch.zeros((B, 1, 93)),
                            act_ids=torch.zeros((B, 1), dtype=torch.long),
                            act_mask=torch.ones((B, 1), dtype=torch.bool),
                            act_ent_idx=torch.full((B, 1), 255, dtype=torch.long),
                        )
                        with torch.no_grad():
                            _, v_bins_exp, _ = ref_v6(b0_dummy)[:3]
                            v_exp = rl_model.hl_gauss_to_logit(v_bins_exp).numpy()
                        np.testing.assert_allclose(v_got, v_exp, atol=1e-4)

                self.assertEqual(comp_cnt["n"], 32, "outlier shapes (max_a > 32, raw_e > 111, B > 512) must fall back to eager with 0 compiles")

                # 3. Verify coalescing cap `_pending_req`: two concurrent B=300 requests stay <= max_batch=512 (2 static B=512 batches)
                gb_before = eng_v6.gpu_batches
                _, p300_a, _ = _make_wire_request(910, 300, 15, 8, 0, 6, rng)
                _, p300_b, _ = _make_wire_request(911, 300, 15, 8, 0, 6, rng)
                qa, qb = queue.Queue(), queue.Queue()
                eng_v6.enqueue_v2(910, 300, 15, 8, 0, memoryview(p300_a), qa)
                eng_v6.enqueue_v2(911, 300, 15, 8, 0, memoryview(p300_b), qb)
                self.assertEqual(struct.unpack("<III", qa.get(timeout=5.0)[:12])[1], 300)
                self.assertEqual(struct.unpack("<III", qb.get(timeout=5.0)[:12])[1], 300)
                self.assertGreaterEqual(eng_v6.gpu_batches - gb_before, 2)
                self.assertEqual(comp_cnt["n"], 32)

                bad_warns = [
                    str(w.message)
                    for w in caught
                    if any(k in str(w.message).lower() for k in ("recompile", "_maybe_guard_rel", "symbolic_shapes"))
                ]
                self.assertEqual(bad_warns, [])
            finally:
                for eng in engines:
                    eng.stop()


if __name__ == "__main__":
    unittest.main()
