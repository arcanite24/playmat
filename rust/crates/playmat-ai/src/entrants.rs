//! Named AI configurations for the benches (Archbench, the tactics suite). Names are versioned with what they play
//! like: a change to an entrant's search that changes its games gets a new name (or a new `@v`), so recorded results
//! keep meaning what they said.

use crate::decision::PolicyKind;
use crate::search::Config;

/// An entrant: a name and the seat's config (`None`: the quick answers alone)
#[derive(Clone, Debug)]
pub struct Entrant {
    pub name: String,
    pub config: Option<Config>,
}

/// The configs behind the names.
///
/// - `rust-playouts@s4`, `rust-playouts@full`, `rust-mcts@s4`, `rust-mcts@full`, `rust-quick`, `random`: the first
///   AI's (constructed@1).
/// - `host@sN`: what the Rust host plays at skill N (`skill`), whatever this build makes of it.
/// - `try:<policy>:<budget>:<width>:<extra turns>:<threads>`: tuning, on skill 4's base.
/// - `cfg:<key>=<value>+…`: any `Config` field on skill 4's first base (`budget`, `width`, `extra_turns`,
///   `playout_cap`, `policy`, `threads`, `hide`, `samples`, `playout`, `eval`, `plans`, `mulligan_sim`, `blunder`, `net`, `temp`, `eta`, `rollout`, `consider`, `cpuct`, `iters`).
///   For A/B runs: `cfg:hide=1+samples=4` against `cfg:hide=1`.
pub fn entrant(name: &str) -> Result<Entrant, String> {
    // the named entrants are the first search's settings, pinned so their recorded results keep meaning the same
    // games; `host@sN` follows what the host plays now
    let full =
        Config { threads: 4, policy: PolicyKind::Playouts, extra_turns: 0, playout: 1, eval: 1, ..Config::default() };
    // the Rust host's first skill 4: half the budget, 8 candidates
    let s4 = Config { budget: full.budget / 2, width: 8, ..full.clone() };
    let config = match name {
        "rust-playouts@s4" => Some(s4),
        "rust-playouts@full" => Some(full),
        "rust-mcts@s4" => Some(Config { policy: PolicyKind::Mcts, ..s4 }),
        "rust-mcts@full" => Some(Config { policy: PolicyKind::Mcts, ..full }),
        "rust-quick" => None,
        "random" => Some(Config { policy: PolicyKind::Random, ..full }),
        _ if name.starts_with("host@s") => {
            let n: u32 = name["host@s".len()..].parse().map_err(|_| format!("bad skill in {name}"))?;
            skill(Some(n)).map(|c| Config { threads: 4, ..c })
        }
        _ if name.starts_with("try:") => {
            let p: Vec<&str> = name.split(':').collect();
            let num = |i: usize, d: u64| p.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
            Some(Config {
                policy: p.get(1).and_then(|v| v.parse().ok()).unwrap_or_default(),
                budget: num(2, s4.budget),
                width: num(3, s4.width as u64) as usize,
                extra_turns: num(4, 0) as u32,
                threads: num(5, 4) as usize,
                ..s4
            })
        }
        _ if name.starts_with("cfg:") => Some(with(s4, &name[4..])?),
        _ if name.starts_with("ext:") => {
            let spec = name["ext:".len()..].trim();
            if spec.is_empty() {
                return Err("ext: requires an endpoint (tcp://host:port or cmd:<command>)".to_string());
            }
            Some(Config {
                policy: PolicyKind::External,
                hide: true,
                width: 24,
                external: Some(spec.to_string()),
                ..Config::default()
            })
        }
        _ => return Err(format!("unknown entrant {name}")),
    };
    Ok(Entrant { name: name.to_string(), config })
}

/// `config` with `key=value` settings joined by `+`
pub fn with(mut c: Config, settings: &str) -> Result<Config, String> {
    let mut hide_explicit = false;
    for kv in settings.split('+').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').ok_or_else(|| format!("{kv}: key=value"))?;
        let n = || v.parse::<u64>().map_err(|_| format!("{kv}: not a number"));
        let b = || Ok::<bool, String>(matches!(v, "1" | "true" | "yes" | "on"));
        match k {
            "budget" => c.budget = n()?,
            "width" => c.width = n()? as usize,
            "extra_turns" => c.extra_turns = n()? as u32,
            "playout_cap" => c.playout_cap = n()?,
            "policy" => c.policy = v.parse()?,
            "threads" => c.threads = n()? as usize,
            "hide" => {
                c.hide = b()?;
                hide_explicit = true;
            }
            "samples" => c.samples = n()?.max(1) as usize,
            "playout" => c.playout = n()? as u8,
            "eval" => c.eval = n()? as u8,
            "plans" => c.plans = b()?,
            "mulligan_sim" => c.mulligan_sim = b()?,
            "blunder" => c.blunder = n()? as u32,
            "net" => c.net = Some(v.to_string()),
            "temp" => c.temp = n()? as u32,
            "eta" => c.eta = n()? as u32,
            "rollout" => c.rollout = (v != "-").then(|| v.to_string()),
            "consider" => c.consider = n()? as usize,
            "cpuct" => c.cpuct = n()? as u32,
            "iters" => c.iters = n()? as u32,
            "playbook" => c.playbook = (v != "-").then(|| v.to_string()),
            "leaf_blend" => c.leaf_blend = n()?.min(1000) as u32,
            "gumbel_root" => c.gumbel_root = b()?,
            "temp_turn" => c.temp_turn = n()? as u32,
            "time_ms" => c.time_ms = n()? as u32,
            "c_scale" => c.c_scale = n()? as u32,
            "par" => c.par = n()?.max(1) as u32,
            "multi_tree" => c.multi_tree = b()?,
            "quiesce_net" => c.quiesce_net = b()?,
            "mulligan_net" => c.mulligan_net = b()?,
            "belief_ms" => c.belief_ms = b()?,
            "cfr_root" => c.cfr_root = n()? as u32,
            "vloss" => c.vloss = n()?.max(1) as usize,
            "rm_root" => c.rm_root = b()?,
            "external" => c.external = (v != "-").then(|| v.to_string()),
            "solver" => c.solver = b()?,
            "fpu_vnode" => c.fpu_vnode = b()?,
            "cpuct_dyn" => c.cpuct_dyn = b()?,
            "belief_pass" => c.belief_pass = b()?,
            "forced_k" => c.forced_k = n()? as u32,
            "threat_w" => c.threat_w = n()? as u32,
            "prog_worlds" => c.prog_worlds = b()?,
            "act_q_fpu" => c.act_q_fpu = b()?,
            "dyn_iters" => c.dyn_iters = b()?,
            _ => return Err(format!("unknown config key {k}")),
        }
    }
    if !hide_explicit
        && matches!(c.policy, PolicyKind::NetSearch | PolicyKind::Gumbel | PolicyKind::Ismcts | PolicyKind::External)
    {
        c.hide = true;
    }
    Ok(c)
}

/// The settings `label` names only where they differ from their defaults, in its order
pub const LATER: [&str; 24] = [
    "playbook",
    "leaf_blend",
    "gumbel_root",
    "temp_turn",
    "time_ms",
    "c_scale",
    "par",
    "multi_tree",
    "quiesce_net",
    "mulligan_net",
    "belief_ms",
    "cfr_root",
    "vloss",
    "rm_root",
    "solver",
    "fpu_vnode",
    "cpuct_dyn",
    "belief_pass",
    "forced_k",
    "threat_w",
    "prog_worlds",
    "act_q_fpu",
    "dyn_iters",
    "external",
];

/// A config as `cfg:` settings, so two builds' configs compare as text: every field up to `iters`, then the later ones
/// only where they differ from their defaults, so a config that doesn't use them keeps the label it was pinned with
/// (the ladder's bots, `ladder-calibrate`)
pub fn label(c: &Config) -> String {
    let mut s = format!(
        "budget={}+width={}+extra_turns={}+playout_cap={}+policy={}+hide={}+samples={}+playout={}+eval={}+plans={}+mulligan_sim={}+blunder={}+net={}+temp={}+eta={}+rollout={}+consider={}+cpuct={}+iters={}",
        c.budget,
        c.width,
        c.extra_turns,
        c.playout_cap,
        c.policy.name(),
        c.hide as u8,
        c.samples,
        c.playout,
        c.eval,
        c.plans as u8,
        c.mulligan_sim as u8,
        c.blunder,
        c.net.as_deref().unwrap_or("builtin"),
        c.temp,
        c.eta,
        c.rollout.as_deref().unwrap_or("-"),
        c.consider,
        c.cpuct,
        c.iters,
    );
    if let Some(pb) = c.playbook.as_deref() {
        s.push_str(&format!("+playbook={pb}"));
    }
    let later: [(u64, u64); 22] = [
        (c.leaf_blend as u64, 0),
        (c.gumbel_root as u64, 0),
        (c.temp_turn as u64, 0),
        (c.time_ms as u64, 0),
        (c.c_scale as u64, 250),
        (c.par as u64, 1),
        (c.multi_tree as u64, 0),
        (c.quiesce_net as u64, 0),
        (c.mulligan_net as u64, 0),
        (c.belief_ms as u64, 0),
        (c.cfr_root as u64, 0),
        (c.vloss as u64, 1),
        (c.rm_root as u64, 0),
        (c.solver as u64, 0),
        (c.fpu_vnode as u64, 0),
        (c.cpuct_dyn as u64, 0),
        (c.belief_pass as u64, 0),
        (c.forced_k as u64, 0),
        (c.threat_w as u64, 0),
        (c.prog_worlds as u64, 0),
        (c.act_q_fpu as u64, 0),
        (c.dyn_iters as u64, 0),
    ];
    for (k, (v, default)) in LATER[1..23].iter().zip(later) {
        if v != default {
            s.push_str(&format!("+{k}={v}"));
        }
    }
    if let Some(ext) = c.external.as_deref() {
        s.push_str(&format!("+external={ext}"));
    }
    s
}

/// The AI a table's skill plays (`TableRules.ai_skill`, 1-10 as Java's; `None`: the default, 6). Skills 0-1 play the
/// quick answers alone. Skill 8+ plays the Mythic Boss neural ISMCTS search (`net=mythic`, gracefully falling back
/// to `builtin` when offline/CI).
pub fn skill(skill: Option<u32>) -> Option<Config> {
    let full = Config::default();
    match skill.unwrap_or(6) {
        0..=1 => None,
        // a fifth of the budget, this turn only, Java's score, and a random answer one search in ten
        2..=3 => Some(Config { budget: full.budget / 5, width: 5, extra_turns: 0, eval: 1, blunder: 100, ..full }),
        // half the budget, this turn only, one random answer in fifty
        4..=5 => Some(Config { budget: full.budget / 2, width: 8, extra_turns: 0, blunder: 20, ..full }),
        6..=7 => Some(full),
        _ => Some(Config {
            budget: 10_000,
            width: 16,
            extra_turns: 1,
            policy: PolicyKind::Ismcts,
            hide: true,
            samples: 4,
            net: Some("mythic".to_string()),
            iters: 96,
            leaf_blend: 1000,
            gumbel_root: true,
            time_ms: 800,
            multi_tree: true,
            mulligan_net: true,
            belief_ms: true,
            solver: true,
            fpu_vnode: true,
            cpuct_dyn: true,
            belief_pass: true,
            act_q_fpu: true,
            ..full
        }),
    }
}

/// A config pinned by its `label` (#435): a ladder bot plays the search settings it was rated with, whatever later
/// builds make of its skill. `"quick"` is the quick answers alone. A label pins settings, not code: a change to the
/// evaluation, the built-in net or the engine still moves a pinned bot.
pub fn pinned(label: &str) -> Result<Option<Config>, String> {
    if label == "quick" {
        return Ok(None);
    }
    let mut c = with(Config::default(), label)?;
    if c.net.as_deref() == Some("builtin") {
        c.net = None;
    }
    Ok(Some(c))
}

/// What a seat plays: its pinned config when it has one, else its skill as this build plays it
pub fn seat(skill_now: Option<u32>, pin: Option<&str>) -> Option<Config> {
    match pin.map(pinned) {
        Some(Ok(config)) => config,
        // a pin this build can't read plays the skill, rather than refusing the game
        _ => skill(skill_now),
    }
}

#[cfg(test)]
mod pin_tests {
    use super::*;

    /// every skill survives its label exactly, so pinning today's ladder bots changes none of their games
    #[test]
    fn a_skill_round_trips_through_its_label() {
        for n in 0..=10 {
            let now = skill(Some(n));
            let text = now.as_ref().map(label).unwrap_or_else(|| "quick".to_string());
            let back = pinned(&text).unwrap();
            assert_eq!(format!("{now:?}"), format!("{back:?}"), "skill {n}");
        }
    }

    /// the label names every setting but the threads (the later ones where they're set), so a new `Config` field
    /// can't be left out of a pin
    #[test]
    fn the_label_names_every_setting() {
        let debug = format!("{:?}", Config::default());
        let text = label(&Config::default());
        let inner = &debug[debug.find('{').unwrap() + 1..debug.rfind('}').unwrap()];
        for field in inner.split(", ").filter_map(|kv| kv.split_once(": ").map(|(k, _)| k.trim())) {
            if field == "threads" || !field.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                continue;
            }
            assert!(text.contains(&format!("{field}=")) || LATER.contains(&field), "{field} is missing from the label");
        }
    }

    /// a later setting that's set shows, and round-trips
    #[test]
    fn a_later_setting_shows_when_set() {
        let c = with(Config::default(), "vloss=8+multi_tree=1").unwrap();
        let text = label(&c);
        assert!(text.ends_with("+multi_tree=1+vloss=8"), "{text}");
        assert_eq!(format!("{:?}", pinned(&text).unwrap()), format!("{:?}", Some(c)));
    }

    #[test]
    fn a_seat_plays_its_pin_or_its_skill() {
        let light = label(&skill(Some(3)).unwrap());
        assert_eq!(format!("{:?}", seat(Some(7), Some(&light))), format!("{:?}", skill(Some(3))));
        assert!(seat(Some(7), Some("quick")).is_none());
        assert_eq!(format!("{:?}", seat(Some(5), Some("nonsense"))), format!("{:?}", skill(Some(5))));
        assert_eq!(format!("{:?}", seat(Some(5), None)), format!("{:?}", skill(Some(5))));
    }

    #[test]
    fn ladder_hidden_info_pins_parse_and_round_trip() {
        let s1 = seat(Some(3), Some("hide=1+samples=2+mulligan_net=1")).expect("skill 1-3 pin");
        assert!(s1.hide);
        assert_eq!(s1.samples, 2);
        assert!(s1.mulligan_net);
        assert!(!s1.plans);
        assert_eq!(s1.policy, PolicyKind::Playouts);

        let s5 = seat(Some(5), Some("hide=1+samples=4+mulligan_net=1+plans=1")).expect("skill 5 pin");
        assert!(s5.hide);
        assert_eq!(s5.samples, 4);
        assert!(s5.mulligan_net);
        assert!(s5.plans);
        assert_eq!(s5.policy, PolicyKind::Playouts);

        let s7 = seat(Some(7), Some("policy=ismcts+net=builtin+hide=1+samples=4+mulligan_net=1+belief_pass=1"))
            .expect("skill 7 pin");
        assert_eq!(s7.policy, PolicyKind::Ismcts);
        assert!(s7.net.is_none());
        assert!(s7.hide);
        assert_eq!(s7.samples, 4);
        assert!(s7.mulligan_net);
        assert!(s7.belief_pass);

        // `with` also accepts `net=builtin` directly
        let via_with =
            with(Config::default(), "policy=ismcts+net=builtin+hide=1+samples=4+mulligan_net=1+belief_pass=1")
                .expect("with parses ismcts pin");
        assert_eq!(via_with.policy, PolicyKind::Ismcts);
        assert_eq!(via_with.net.as_deref(), Some("builtin"));
        assert!(via_with.hide);
        assert_eq!(via_with.samples, 4);
        assert!(via_with.mulligan_net);
        assert!(via_with.belief_pass);

        for cfg in [s1, s5, s7] {
            let lbl = label(&cfg);
            let back = pinned(&lbl).expect("round-trip pin").expect("some config");
            assert_eq!(format!("{cfg:?}"), format!("{back:?}"));
        }
    }

    #[test]
    fn hide_redeterminizes_unseen_zones_and_is_fair_across_ladder_pins() {
        use crate::decision::{Hidden, Root};
        use crate::duel::{new_duel, Deck};
        use crate::search::Table;
        use playmat_engine::decide::{Decider, Query};
        use playmat_engine::rules;
        use playmat_engine::state::{Step, Zone};

        let db = playmat_engine::cards();
        let d0 = Deck::parse("red", "22 Mountain\n19 Monastery Swiftspear\n19 Lightning Strike\n");
        let d1 = Deck::parse("white", "22 Plains\n19 Savannah Lions\n19 Serra Angel\n");

        let mut base = new_duel(&db, [&d0, &d1], 42, 0).expect("duel");
        base.turn = 2;
        base.active = Some(0);
        base.priority = Some(0);
        base.step = Some(Step::PrecombatMain);
        // Put two lands on board for seat 0 so both casting and passing are legal decisions
        for _ in 0..2 {
            let m = base.create_obj(db.get("Mountain").unwrap().clone(), 0, Zone::Battlefield);
            std::sync::Arc::make_mut(&mut base.battlefield).push(m);
        }

        // Build an alternate world with identical public/seat-0 information, but opponent's unseen
        // hand and library completely permuted and seat 0's own unseen library reversed.
        let mut alt = base.clone();
        let opp_hand_len = alt.player(1).hand.len();
        let mut opp_hidden: Vec<_> = alt.player(1).hand.iter().chain(alt.player(1).library.iter()).copied().collect();
        opp_hidden.reverse();
        let new_opp_hand = opp_hidden[..opp_hand_len].to_vec();
        let new_opp_lib = opp_hidden[opp_hand_len..].to_vec();
        for &id in &new_opp_hand {
            alt.obj_mut(id).zone = Zone::Hand;
        }
        for &id in &new_opp_lib {
            alt.obj_mut(id).zone = Zone::Library;
        }
        alt.player_mut(1).hand = new_opp_hand;
        alt.player_mut(1).library = new_opp_lib;
        alt.player_mut(0).library.reverse();

        assert_ne!(base.player(1).hand, alt.player(1).hand);
        assert_ne!(base.player(0).library, alt.player(0).library);

        // 1. Direct Root::sample verification: redeterminizes opponent hand and libraries identically for base & alt
        let mut h_base = Hidden::new(0);
        h_base.observe(&base);
        let mut h_alt = Hidden::new(0);
        h_alt.observe(&alt);
        let r_base = Root {
            snapshot: base.clone(),
            since: Vec::new(),
            hidden: Some(h_base),
            playout: 2,
            rollout: None,
            seat: 0,
            playbook: None,
        };
        let r_alt = Root {
            snapshot: alt.clone(),
            since: Vec::new(),
            hidden: Some(h_alt),
            playout: 2,
            rollout: None,
            seat: 0,
            playbook: None,
        };
        let s_base = r_base.sample(12345);
        let s_alt = r_alt.sample(12345);
        assert_eq!(s_base.player(0).hand, base.player(0).hand, "seat 0 keeps its own hand");
        assert_eq!(s_base.player(1).hand, s_alt.player(1).hand, "sampled opp hand must not depend on real opp hand");
        assert_eq!(
            s_base.player(1).library,
            s_alt.player(1).library,
            "sampled opp library must not depend on real opp library"
        );
        assert_eq!(
            s_base.player(0).library,
            s_alt.player(0).library,
            "sampled own library must not depend on real own library order"
        );
        assert_ne!(s_base.player(1).hand, base.player(1).hand, "hidden opponent hand is redeterminized");
        assert_ne!(s_base.player(0).library, base.player(0).library, "own unseen library order is shuffled");

        // 2. End-to-end decision invariance across all three ladder pins (small budgets/iters for fast test)
        let playable = rules::playable(&base, 0);
        assert!(!playable.is_empty());
        let q = Query::Priority { playable };
        let pins = [
            "hide=1+samples=2+mulligan_net=1+budget=300",
            "hide=1+samples=4+mulligan_net=1+plans=1+budget=300",
            "policy=ismcts+net=builtin+hide=1+samples=4+mulligan_net=1+belief_pass=1+iters=12+budget=300",
        ];
        for pin in pins {
            let cfg = seat(Some(7), Some(pin)).expect("valid pin");
            let _ = crate::mulligan::wants(&base, 0, 0, Some(&cfg));
            let mut t_base = Table::new(vec![Some(cfg.clone()), None]);
            let mut t_alt = Table::new(vec![Some(cfg), None]);
            let a_base = t_base.answer(&base, 0, &q);
            let a_alt = t_alt.answer(&alt, 0, &q);
            assert_eq!(a_base, a_alt, "pin {pin} leaked hidden opponent hand or library order");
        }

        // 3. Missing optional model weight path gracefully falls back to builtin without panicking
        let missing_cfg = with(
            Config::default(),
            "policy=ismcts+net=/nonexistent/missing-model.pmnet+hide=1+samples=2+mulligan_net=1+iters=8+budget=200",
        )
        .expect("missing weight pin parses");
        let _ = crate::mulligan::wants(&base, 0, 0, Some(&missing_cfg));
        let mut t_missing = Table::new(vec![Some(missing_cfg), None]);
        let ans = t_missing.answer(&base, 0, &q);
        assert!(q.accepts(&ans), "fallback decision must be a legal answer");
    }

    #[test]
    fn skill_8_mythic_boss_pin_parses_and_round_trips() {
        let s8 = skill(Some(8)).expect("skill 8 Mythic Boss config");
        assert_eq!(s8.policy, PolicyKind::Ismcts);
        assert_eq!(s8.net.as_deref(), Some("mythic"));
        assert!(s8.hide);
        assert_eq!(s8.samples, 4);
        assert!(s8.mulligan_net);
        assert!(s8.belief_pass);
        assert!(s8.belief_ms);
        assert!(s8.gumbel_root);
        assert!(s8.multi_tree);
        assert!(s8.solver);
        assert!(s8.fpu_vnode);
        assert!(s8.cpuct_dyn);
        assert!(s8.act_q_fpu);
        assert_eq!(s8.leaf_blend, 1000);
        assert_eq!(s8.iters, 96);
        assert_eq!(s8.time_ms, 800);

        let lbl = label(&s8);
        assert!(lbl.contains("net=mythic"), "label must preserve symbolic net=mythic: {lbl}");
        let back = pinned(&lbl).expect("pin parses").expect("some config");
        assert_eq!(format!("{s8:?}"), format!("{back:?}"));

        // Diamond s7 and Mythic Boss s8 short pins also parse cleanly via seat()
        let s7_pin = "policy=ismcts+net=mythic+hide=1+samples=4+mulligan_net=1+belief_pass=1+belief_ms=1+gumbel_root=1+multi_tree=1+solver=1+fpu_vnode=1+cpuct_dyn=1+act_q_fpu=1+leaf_blend=1000+iters=48+time_ms=450+width=14+budget=8000";
        let s7 = seat(Some(7), Some(s7_pin)).expect("s7 pin");
        assert_eq!(s7.net.as_deref(), Some("mythic"));
        assert_eq!(s7.iters, 48);
        assert_eq!(s7.time_ms, 450);
        assert_eq!(s7.leaf_blend, 1000);
    }
}
