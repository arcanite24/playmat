import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import mana_phase8_campaign as campaign
import phase8_eval as evaluation
import phase8_replay as replay
import swarm


class Window:
    def __init__(self, sizes):
        self.run = np.repeat(np.arange(len(sizes)), sizes)
        self.game = np.concatenate(
            [
                np.arange(n) % 320 + (r + 54) * 100_000 + np.where(np.arange(n) < 0.6 * n, 29_000_000, 40_000_000)
                for r, n in enumerate(sizes)
            ]
        )

    def __len__(self):
        return len(self.run)


class Phase8(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.dirs = [self.root / f"r{i:03}" for i in range(54, 66)]
        self.data = Window([29677, 27583, 26863, 29286, 27945, 26879, 28495, 25309, 32121, 26901, 26231, 26608])

    def pick(self, budget, seed=65):
        ranges, audit = replay.sample(self.data, self.dirs, budget, 8, np.random.default_rng(seed))
        chosen = np.concatenate([np.arange(a, b) for a, b in ranges])
        self.assertEqual(len(chosen), min(budget, len(self.data)))
        self.assertEqual(len(chosen), len(np.unique(chosen)))
        self.assertEqual(audit["unique"], int(np.sum((self.data.game[chosen] // 2) % 10 != 0)))
        for a, b in ranges:
            self.assertTrue(0 < b - a <= 512)
            self.assertEqual(self.data.run[a], self.data.run[b - 1])
            self.assertEqual(self.data.game[a] // 10_000_000, self.data.game[b - 1] // 10_000_000)
        return chosen, audit

    def test_full_r65_window(self):
        ids, audit = self.pick(200000)
        self.assertTrue(np.isin(np.flatnonzero(self.data.run >= 8), ids).all())
        self.assertEqual(set(self.data.run[ids]), set(range(12)))
        self.assertEqual(len(audit["groups"]), 24)
        self.assertTrue(all(s["unique"] for s in audit["groups"]))

    def test_oversubscribed_with_newest_tail_and_fixed_seed(self):
        a, audit = self.pick(25000)
        b, _ = self.pick(25000)
        c, _ = self.pick(25000, 66)
        np.testing.assert_array_equal(a, b)
        self.assertFalse(np.array_equal(np.sort(a), np.sort(c)))
        self.assertTrue(all(x["unique"] for x in audit["groups"] if x["round"] >= "r062"))
        self.assertEqual(set(self.data.run[a]), set(range(8, 12)))

    def test_min_history_frac_reserves_older_rounds(self):
        ranges, audit = replay.sample(self.data, self.dirs, 60000, 8, np.random.default_rng(7), min_history_frac=0.30)
        chosen = np.concatenate([np.arange(a, b) for a, b in ranges])
        self.assertEqual(len(chosen), 60000)
        old_n = int((self.data.run[chosen] < 8).sum())
        self.assertGreaterEqual(old_n, 18000)
        self.assertEqual(audit["selected"], 60000)

    def test_no_replacement_when_underfull(self):
        self.pick(500000)

    def test_metadata_validation(self):
        self.dirs[-1].mkdir()
        path = self.dirs[-1] / "replay_units.json"
        path.write_text(json.dumps([dict(seed=0, games=20, suite="broad", learner="A")]))
        with self.assertRaises(ValueError):
            self.pick(200000)
        path.write_text(
            json.dumps(
                [
                    dict(seed=base + 6500000, games=320, suite=label, learner=label + "-model")
                    for base, label in [(29000000, "broad"), (40000000, "hard")]
                ]
            )
        )
        _, audit = self.pick(200000)
        self.assertEqual({s["learner"] for s in audit["groups"][-2:]}, {"broad-model", "hard-model"})

    def test_daytime_split_maintains_holdout_and_totals(self):
        us = [dict(id=f"u{i}", seed=20 * i, games=20, learner=i % 2, cost=2.5) for i in range(40)]
        parts = list(campaign.split_units(us, 10))
        self.assertEqual(len(parts), 80)
        self.assertEqual(sum(u["cost"] for u in parts), 100)
        self.assertEqual([u["seed"] for u in parts], list(range(0, 800, 10)))
        self.assertEqual([u["learner"] for u in parts if u["seed"] % 20 == 0], [0, 1] * 20)
        args = campaign.parse_args(["--work-dir", str(self.root), "--full-power-hours", "1-9"])
        with patch.object(campaign, "_in_full_power_window", return_value=False):
            self.assertEqual(campaign.scheduled_unit_games(args), 10)
        self.assertEqual(list(campaign.split_units(us, 20)), us)
        with self.assertRaises(ValueError):
            list(campaign.split_units(us, 5))

    def test_denial_and_retry(self):
        client = Mock()
        file = self.root / "bundle.pmnet"
        file.write_bytes(b"test")
        sha = swarm.sha256_file(file)
        gate = dict(id=77, status="inconclusive", candidate_sha=sha, baseline_sha="baseline")
        state = dict(cand_bundle=file, best_sha="baseline", active_gate_id=77)
        self.assertFalse(campaign.confirmed_promotion(client, gate, state))
        client.call.assert_not_called()
        gate["status"] = "promoted"
        client.call.side_effect = [
            RuntimeError("403"),
            [{"status": "promoted", "sha256": "baseline"}],
            [{"status": "promoted", "sha256": sha}],
        ]
        for _ in range(2):
            with self.assertRaises(RuntimeError):
                campaign.confirmed_promotion(client, gate, state)
        self.assertTrue(campaign.confirmed_promotion(client, gate, state))
        self.assertEqual(state["best_sha"], "baseline")
        file.write_bytes(b"changed")
        with self.assertRaises(RuntimeError):
            campaign.confirmed_promotion(client, gate, state)

    def test_trajectory_stops_at_reset(self):
        for i in range(65, 68):
            d = self.root / f"r{i}"
            d.mkdir()
            (d / "arch.json").write_text("{}")
            (d / "net.pt").write_bytes(str(i).encode())
        a, b = self.root / "r66", self.root / "r67"
        campaign.save_state(a / "lineage.json", dict(parent="r61_soup", parent_sha256="champion"))
        campaign.save_state(b / "lineage.json", dict(parent="r66", parent_sha256=swarm.sha256_file(a / "net.pt")))
        self.assertEqual(campaign.trajectory_parents(self.root, b, {}, 2), [str(a)])
        (a / "net.pt").write_bytes(b"changed")
        self.assertEqual(campaign.trajectory_parents(self.root, b, {}, 2), [])

    def test_paired_results(self):
        games = [dict(deal=i, learner=i % 2, winner=w) for i, w in enumerate([0, 1, None, 0])]
        scores = evaluation.paired_scores([dict(games=games)])
        self.assertEqual(scores, {0: 1.0, 1: 0.25})
        self.assertEqual(evaluation.interval(scores.values())["mean"], 0.625)
        for invalid in (games[:-1], games * 2):
            with self.assertRaises(ValueError):
                evaluation.paired_scores([dict(games=invalid)])

    def test_match_screen_is_not_a_gate(self):
        client = Mock()
        client.upload_net.side_effect = ["a" * 64, "b" * 64]
        (self.root / "suite.json").write_text("{}")
        units = evaluation.match_units(client, "replay", "b-a", 1, "a", "b", str(self.root), 400, 600, 10, "", 256)
        self.assertEqual(len(units), 40)
        self.assertTrue(all(u["kind"] == "match" and u["pins"]["gpu"] for u in units))
        self.assertEqual(sum(u["games"] for u in units), 400)
        client.call.return_value = [dict(project="replay", run="b-a", round=1, id=5)]
        self.assertEqual(evaluation.publish_once(client, units, 30), 5)
        client.call.assert_called_once_with("GET", "/rounds")

    def test_generic_repeat_oversubscription_only_clips_for_control(self):
        from train import _select_epoch_blocks

        def pick(control):
            return _select_epoch_blocks(
                self.data, 200000, 8, np.random.default_rng(65), recent_repeat=2, legacy_control=control
            )

        self.assertEqual(len(set(pick(True))), 196)
        ids = pick(False)
        self.assertEqual(len(set(ids)), 391)
        self.assertEqual(set(self.data.run[ids]), set(range(12)))
        self.assertEqual(ids[-1], len(self.data) // 512 * 512)

    def test_live_command_enables_corrected_sampler(self):
        args = campaign.parse_args(["--work-dir", str(self.root)])
        self.assertEqual(args.replay_mode, "balanced")
        with patch.object(campaign.subprocess, "run", side_effect=InterruptedError) as run:
            with self.assertRaises(InterruptedError):
                campaign.train_phase8_candidate(args, "parent", ["data"], str(self.root), "cardtext")
        command = run.call_args[0][0]
        self.assertIn("--balanced-replay", command)
        self.assertNotIn("--legacy-replay-control", command)

    def test_no_promotion_from_screen_even_when_promising(self):
        from phase8_screen import screen_decision

        scores = {
            f"{suite}-balanced-{opp}": {"score": {"mean": 0.54}}
            for suite in ("constructed-2", "constructed-ood-1")
            for opp in ("g61", "control")
        }
        scores["constructed-2-delta"] = {"mean": 0.03}
        self.assertEqual(screen_decision(scores), "confirm")
        scores["confirm-balanced-g61"] = {"score": {"lower": 0.49}}
        self.assertEqual(screen_decision(scores), "retain-champion")
        scores["confirm-balanced-g61"]["score"]["lower"] = 0.51
        self.assertEqual(screen_decision(scores), "review")
        scores["constructed-ood-1-balanced-g61"]["score"]["mean"] = 0.48
        self.assertEqual(screen_decision(scores), "retain-champion")

    def test_evaluation_rejects_wrong_deals(self):
        client = Mock()
        unit = dict(id="u", seed=10, games=2, pins={}, learner="a", opponents=[])
        client.call.return_value = [dict(work=dict(unit, seed=12))]
        with self.assertRaises(ValueError):
            evaluation.results(client, 1, games=2, expected_units=[unit])

    def test_league_ignores_mirrors_and_unpaired_games(self):
        from phase8_league_report import summarize

        work = dict(
            kind="selfplay-gpu",
            pins=dict(suite="s"),
            learner="cfg:net=@abc",
            opponents=[dict(config="self"), dict(config="cfg:net=@def")],
        )
        games = [dict(deal=i, learner=i % 2, opponent=int(i >= 2), winner=0) for i in range(7)]
        report = summarize([dict(work=work, manifest=dict(games=games, elapsed_ms=3600000))])
        self.assertEqual(report["counts"]["mirror_games"], 2)
        self.assertEqual(report["counts"]["unpaired_games"], 1)
        self.assertEqual(report["by_matchup"][0]["pairs"], 2)
        self.assertEqual(report["by_matchup"][0]["mean"], 0.5)
        self.assertEqual(report["games_per_accepted_worker_hour"], 7)

    def test_league_selects_only_recent_verified_weakness(self):
        import phase8_league as league

        champ, rival = [self.root / "checkpoints" / name for name in ("r61_soup", "r64")]
        for folder in (champ, rival):
            folder.mkdir(parents=True)
            (folder / "arch.json").write_text('{"arch":"txv3"}')
            (folder / "bundle.pmnet").write_bytes(folder.name.encode())
        sha = swarm.sha256_file(rival / "bundle.pmnet")
        data = self.root / "data/r065"
        data.mkdir(parents=True)
        row = dict(learner="champ", suite="broad", opponent=sha, pairs=40, mean=.38125, upper=.484)
        campaign.save_state(data / "league.json", dict(by_matchup=[
            row, dict(row, suite="focused", pairs=25), dict(row, suite="new", upper=.51)]))
        def choose(gen):
            return league.choose(self.root, gen, champ / "bundle.pmnet", "champ")
        picks = choose(66)
        self.assertEqual(list(picks), ["broad"])
        opponents = [dict(config=c, weight=w) for c, w in
                     [("self", 6), ("net=@prev", 2), ("net=@old", 1), ("host@s6", 1)]]
        unit = dict(kind="selfplay-gpu", pins=dict(suite="broad"), learner="net=@champ", opponents=opponents)
        other = dict(unit, learner="net=@new")
        client = Mock()
        client.upload_net.return_value = sha
        league.allocate(client, [unit, other], picks, "champ", dict(a="champ", b="prev", c="old"), 256, "")
        self.assertEqual(other["opponents"], opponents)
        self.assertEqual([o["weight"] for o in unit["opponents"]], [6, 2, 1, 1])
        self.assertEqual({n["sha256"] for n in unit["nets"]}, {"champ", "prev", sha})
        self.assertEqual(choose(72), {})
        (rival / "QUARANTINED").touch()
        self.assertEqual(choose(66), {})

    def test_sweep_requires_complete_screen(self):
        from phase8_sweep import ARMS, ready
        self.assertEqual(len(ARMS), 6)
        scores = {f"{s}-{p}": {"score": {"mean": .5}} for s in ("constructed-2", "constructed-ood-1")
                  for p in ("balanced-control", "balanced-g61", "control-g61")}
        self.assertFalse(ready(dict(scores, decision="confirm")))
        self.assertFalse(ready(dict(scores, decision="review")))
        self.assertTrue(ready(dict(scores, decision="retain-champion")))
        del scores["constructed-2-balanced-control"]
        self.assertFalse(ready(dict(scores, decision="retain-champion")))

    def test_confirmation_keeps_its_turn_and_omits_download_links(self):
        import phase8_screen as screen

        campaign.save_state(self.root / "scores.json", {"decision": "confirm"})
        first = {str(i): {} for i in range(6)}
        plan = dict(rounds=first, hashes=dict(balanced="sha", g61="sha"))
        unit = dict(id="u", games=10, seed=12, pins={}, learner="a", opponents=[], nets=[{"url": "private"}])
        with patch.object(swarm, "sha256_file", return_value="sha"), \
                patch.object(evaluation, "match_units", return_value=[unit]), \
                patch.object(evaluation, "publish_once", return_value=7) as publish:
            self.assertTrue(screen.extend_once(None, self.root, self.root, self.root, plan))
            publish.assert_called_once_with(None, [unit], 25)
            self.assertFalse(screen.extend_once(None, self.root, self.root, self.root, plan))
        self.assertNotIn("private", (self.root / "screen.json").read_text())

    def test_public_training_snapshot_omits_host_and_log_data(self):
        import phase8_public as public

        (self.root / "state").mkdir()
        campaign.save_state(self.root / "state/state.json", dict(gen=65, best_gen=61, phase="wait_eval",
                                                                active_gate_id=77, best_dir="private"))
        log = self.root / "worker.log"
        log.write_bytes(("PLAY private (4 jobs)\nRUN private: 20 games (0 failed) in 400.0 s\n"
                         "DONE private\nRELEASE private\nFAIL private\n").encode("utf-16-le"))
        with patch.object(public.subprocess, "check_output", return_value="35,4096,16384,55.0"):
            report = public.snapshot(self.root, log)
        self.assertNotIn("private", json.dumps(report))
        self.assertEqual(report["worker"]["releases"], 1)
        self.assertEqual(report["worker"]["failures"], 1)
        self.assertEqual(report["worker"]["rate"], 180)
        self.assertEqual(report["worker"]["jobs"], 4)

    def test_sweep_pauses_for_live_training_and_low_gpu_headroom(self):
        import phase8_sweep as sweep

        campaign.save_state(self.root / "state.json", {"phase": "train"})
        with patch.object(sweep.subprocess, "check_output", return_value="55, 12000, 45") as check:
            self.assertFalse(sweep.available(self.root))
            check.assert_not_called()
            campaign.save_state(self.root / "state.json", {"phase": "wait_eval"})
            self.assertTrue(sweep.available(self.root))
            for value in ("78, 10000, 20", "60, 7000, 25", "60, 10000, 84", "N/A"):
                check.return_value = value
                self.assertFalse(sweep.available(self.root))
