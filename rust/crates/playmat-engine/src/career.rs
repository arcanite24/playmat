//! Career twists (docs/rust/GameHost.md, "Career tables"): a side's edge (Java's `CareerSetup.edge`), an emblem
//! with a card's abilities (`EmblemOfCard`), and the timed twists that come in during a game
//! (`CareerTimedTwists`): triggered abilities of an "Emblem Twist" in the command zone, each once each game.
//!
//! The host makes them from the setup Java sends (`CareerSetup.hostSetup`), with the rule text and log lines Java
//! writes, so the engine only plays them.

use crate::card::{AbilityDef, CardDef, CardType, Duration, EffectDef, Filter, Pred, TokenDef, Trigger};
use crate::decide::Decider;
use crate::log;
use crate::rules;
use crate::state::{Delayed, Game, ObjId, Seat, StackItem, Target, Zone};
use std::sync::Arc;

/// A side's edge: its life set, then a life bonus, extra cards, permanents, tokens, and an emblem, and its log line
/// (`CareerSetup.edge`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edge {
    pub life: Option<i32>,
    pub life_bonus: i32,
    pub cards: u32,
    /// each permanent's card, and whether it enters tapped
    pub permanents: Vec<(Arc<CardDef>, bool)>,
    /// tokens created for this side (token definition, count)
    pub tokens: Vec<(TokenDef, usize)>,
    /// the card whose abilities the side gets as an emblem
    pub emblem: Option<Arc<CardDef>>,
    /// the log line after the player's name (" gets an edge: 2 extra cards.")
    pub log: Option<String>,
}

/// What a timed twist does as it resolves (`CareerTimedTwists.TwistEffect`): its message in the log, its edge, then
/// its life (gained, or lost when negative)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Twist {
    pub message: Option<String>,
    pub then: Option<Edge>,
    pub gain_life: i32,
}

/// A timed twist as the host makes it: what it triggers on, its rule (Java's `getRule()`) and what it does
#[derive(Clone, Debug, PartialEq)]
pub struct Timed {
    pub on: Trigger,
    pub rule: String,
    pub twist: Arc<Twist>,
}

/// `CareerSetup.edge`: `seat`'s life set, its life bonus (never below 1), the extra cards drawn, the permanents put
/// onto the battlefield, the emblem, then the log line
pub fn edge(game: &mut Game, d: &mut dyn Decider, seat: Seat, edge: &Edge) {
    if let Some(life) = edge.life {
        game.player_mut(seat).life = life;
    }
    if edge.life_bonus != 0 {
        let p = game.player_mut(seat);
        p.life = (p.life + edge.life_bonus).max(1);
    }
    if edge.cards > 0 {
        rules::draw(game, seat, edge.cards as usize);
    }
    for (def, tapped) in &edge.permanents {
        let id = game.create_obj(def.clone(), seat, Zone::Exile);
        rules::put_onto_battlefield(game, d, id, seat);
        if *tapped && game.battlefield.contains(&id) {
            game.obj_mut(id).tapped = true;
        }
    }
    for (tok, count) in &edge.tokens {
        for _ in 0..*count {
            let id = game.create_obj(Arc::new(tok.card()), seat, Zone::Exile);
            game.obj_mut(id).token = true;
            rules::put_onto_battlefield(game, d, id, seat);
        }
    }
    if let Some(card) = &edge.emblem {
        emblem_of_card(game, seat, card);
    }
    if let Some(line) = &edge.log {
        log::inform(game, format!("{}{line}", log::player(seat)));
    }
}

/// `EmblemOfCard`: an emblem named for the card, with its static and triggered abilities (the battlefield ones Java
/// copies to the command zone, covering anthems, haste/vigilance, and ETB triggers like Impact Tremors and Garruk's Uprising)
pub fn emblem_of_card(game: &mut Game, seat: Seat, card: &CardDef) -> ObjId {
    let abilities: Vec<AbilityDef> = card
        .abilities
        .iter()
        .filter(|a| matches!(a, AbilityDef::SimpleStaticAbility { .. } | AbilityDef::TriggeredAbility { .. }))
        .cloned()
        .collect();
    let def = CardDef {
        set: card.set.clone(),
        ..TokenDef { name: card.name.clone(), abilities, ..Default::default() }.card()
    };
    let id = command_object(game, seat, def);
    let o = game.obj_mut(id);
    o.card_emblem = true;
    o.mode_banner = false;
    id
}

/// What a Career mode emblem or objective trigger performs when it resolves (`EffectDef::CareerModeEffect`)
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ModeAction {
    #[default]
    Noop,
    HordeFlip {
        survive: i32,
        flip: i32,
        ramp_every: i32,
    },
    ArchenemyScheme {
        schemes: Vec<SchemeSpec>,
    },
    PuzzleWin {
        human: Seat,
    },
    PuzzleLose {
        human: Seat,
    },
    PuzzleProtect {
        human: Seat,
        card_name: String,
    },
    ThgCheck {
        human: Seat,
    },
}

/// One side of a fixed Career Puzzle/Trial board position
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PuzzleSide {
    pub life: Option<i32>,
    pub hand: Vec<Arc<CardDef>>,
    /// exact library order, top card first
    pub library: Vec<Arc<CardDef>>,
    /// (card, tapped)
    pub battlefield: Vec<(Arc<CardDef>, bool)>,
    pub graveyard: Vec<Arc<CardDef>>,
}

/// Objective of a Career Puzzle or Trial
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PuzzleGoal {
    /// Win before the end of the first turn, or lose at its end step
    #[default]
    WinThisTurn,
    /// Survive the opponent's turn and reach your own upkeep alive
    Survive,
    /// Reach your next upkeep while still controlling a permanent with this name
    Protect(String),
}

/// Full Career Puzzle/Trial setup (`CareerSetup.Puzzle`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PuzzleSpec {
    pub name: Option<String>,
    pub text: Option<String>,
    pub opponent_first: bool,
    pub goal: PuzzleGoal,
    pub you: PuzzleSide,
    pub opponent: PuzzleSide,
}

/// Career Horde rules (`CareerSetup.HordeRules`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HordeSpec {
    pub name: Option<String>,
    pub survive: i32,
    pub flip: i32,
    pub ramp_every: i32,
    pub life: Option<i32>,
    pub player_life: Option<i32>,
}

/// One Archenemy scheme (`CareerSetup.SchemeSpec`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SchemeSpec {
    pub name: String,
    pub text: String,
    pub damage_opponents: i32,
    pub life_loss_opponents: i32,
    pub gain_life: i32,
    pub draw_cards: i32,
    pub opponents_discard: i32,
    pub permanents: Vec<(Arc<CardDef>, bool)>,
    pub emblem: Option<Arc<CardDef>>,
}

/// Career Archenemy rules (`CareerSetup.ArchenemyRules`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArchenemySpec {
    pub name: Option<String>,
    pub player_is_archenemy: bool,
    pub archenemy_life: i32,
    pub challenger_life: i32,
    pub schemes: Vec<SchemeSpec>,
}

/// Career Two-Headed Giant rules (`CareerSetup.TwoHeadedGiantSpec`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThgSpec {
    pub name: Option<String>,
    pub partner_name: Option<String>,
    pub team_life: i32,
    pub commander: bool,
}

fn triggered_mode_ability(on: Trigger, rule: &str, action: ModeAction) -> AbilityDef {
    let mut a: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility", "on": {"e": "enters"}, "effects": [], "rule": rule
    }))
    .expect("triggered ability");
    if let AbilityDef::TriggeredAbility { on: trig, effects, .. } = &mut a {
        *trig = on;
        *effects = vec![EffectDef::CareerModeEffect { action: Arc::new(action) }];
    }
    a
}

/// Sets a player's exact board position for a Puzzle/Trial (`CareerSetup.side`)
fn apply_puzzle_side(game: &mut Game, d: &mut dyn Decider, seat: Seat, side: &PuzzleSide) {
    game.player_mut(seat).hand.clear();
    game.player_mut(seat).library.clear();
    game.player_mut(seat).graveyard.clear();
    if let Some(life) = side.life {
        game.player_mut(seat).life = life;
    }
    for def in &side.library {
        let id = game.create_obj(def.clone(), seat, Zone::Library);
        game.player_mut(seat).library.push(id);
    }
    for def in &side.hand {
        let id = game.create_obj(def.clone(), seat, Zone::Hand);
        game.player_mut(seat).hand.push(id);
    }
    for def in &side.graveyard {
        let id = game.create_obj(def.clone(), seat, Zone::Graveyard);
        game.player_mut(seat).graveyard.push(id);
    }
    for (def, tapped) in &side.battlefield {
        let id = game.create_obj(def.clone(), seat, Zone::Exile);
        rules::put_onto_battlefield(game, d, id, seat);
        if game.battlefield.contains(&id) {
            let o = game.obj_mut(id);
            o.sick = false;
            if *tapped {
                o.tapped = true;
            }
        }
    }
}

/// Applies a Career Puzzle or Trial setup (`CareerSetup.apply` for `puzzle != null`)
pub fn apply_puzzle(game: &mut Game, d: &mut dyn Decider, human: Seat, opponent: Seat, spec: &PuzzleSpec) {
    let pending_before = game.pending.len();
    let batch_before = game.batch_pending.len();
    apply_puzzle_side(game, d, human, &spec.you);
    apply_puzzle_side(game, d, opponent, &spec.opponent);
    // Starting puzzle permanents are already on the battlefield before turn 1 begins; discard any ETB triggers
    // (such as Garruk's Uprising drawing from an empty puzzle library) queued while placing the initial board.
    game.pending.truncate(pending_before);
    game.batch_pending.truncate(batch_before);
    game.watch = Default::default();
    let holder = command_object(game, human, TokenDef { name: "Trial Objective".into(), ..Default::default() }.card());
    let prefix = spec.name.as_deref().map(|n| format!("{n}. ")).unwrap_or_default();
    match &spec.goal {
        PuzzleGoal::Protect(card_name) => {
            let rule = format!("At the beginning of your next upkeep, win if you still control {card_name}.");
            let delayed = Delayed {
                rule,
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::CareerModeEffect {
                    action: Arc::new(ModeAction::PuzzleProtect { human, card_name: card_name.clone() }),
                }],
                source_zcc: game.obj(holder).zcc,
                fixed: Vec::new(),
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_upkeep.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(holder, human) });
            let text = spec.text.clone().unwrap_or_else(|| format!("Keep {card_name} until your next turn."));
            log::inform(game, format!("Trial: {prefix}{text}"));
        }
        PuzzleGoal::Survive => {
            let delayed = Delayed {
                rule: "At the beginning of your next upkeep, you win the game.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::CareerModeEffect { action: Arc::new(ModeAction::PuzzleWin { human }) }],
                source_zcc: game.obj(holder).zcc,
                fixed: Vec::new(),
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_upkeep.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(holder, human) });
            let text = spec.text.clone().unwrap_or_else(|| "Survive their turn.".into());
            log::inform(game, format!("Trial: {prefix}{text}"));
        }
        PuzzleGoal::WinThisTurn => {
            let delayed = Delayed {
                rule: "At the beginning of the next end step, you lose the game.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::CareerModeEffect { action: Arc::new(ModeAction::PuzzleLose { human }) }],
                source_zcc: game.obj(holder).zcc,
                fixed: Vec::new(),
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(holder, human) });
            let text = spec.text.clone().unwrap_or_else(|| "Win this turn.".into());
            log::inform(game, format!("Puzzle: {prefix}{text}"));
        }
    }
}

/// Applies Career Horde rules (`CareerSetup.HordeEmblem`): sets lives, clears horde hand, adds Horde emblem
pub fn apply_horde(game: &mut Game, human: Seat, horde_seat: Seat, spec: &HordeSpec) {
    if let Some(pl) = spec.player_life {
        game.player_mut(human).life = pl;
    }
    if let Some(hl) = spec.life {
        game.player_mut(horde_seat).life = hl;
    }
    game.player_mut(horde_seat).hand.clear();
    let creature_filter = Filter(vec![Pred::Type { t: CardType::Creature }]);
    let my_creatures = Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Controller { who: "you".into() }]);
    let flip_trigger = triggered_mode_ability(
        Trigger::StepBegins {
            step: "upkeep".into(),
            who: "you".into(),
            graveyard: false,
            suspended: false,
            command: true,
        },
        "At the beginning of your upkeep, flip the horde's cards.",
        ModeAction::HordeFlip { survive: spec.survive, flip: spec.flip.max(1), ramp_every: spec.ramp_every.max(1) },
    );
    let haste_static = AbilityDef::SimpleStaticAbility {
        graveyard: false,
        rule: "Creatures you control have haste.".into(),
        effects: vec![EffectDef::GainAbilityControlledEffect {
            ability: Box::new(AbilityDef::HasteAbility),
            filter: creature_filter,
            duration: Duration::WhileOnBattlefield,
            exclude_source: false,
        }],
    };
    let attack_static = AbilityDef::SimpleStaticAbility {
        graveyard: false,
        rule: "Creatures you control attack each combat if able.".into(),
        effects: vec![EffectDef::AttacksIfAbleAllEffect { filter: my_creatures, this_turn: false }],
    };
    let def = TokenDef {
        name: "Horde".into(),
        abilities: vec![flip_trigger, haste_static, attack_static],
        ..Default::default()
    }
    .card();
    command_object(game, horde_seat, def);
    let goal = if spec.survive > 0 {
        format!("Live through {} of its turns.", spec.survive)
    } else {
        "Endless Waves: survive as many waves as you can.".into()
    };
    let title = spec.name.as_deref().unwrap_or("the horde");
    log::inform(
        game,
        format!("Horde: {title} flips its cards onto the battlefield each turn, and its creatures have haste and attack every combat. {goal}"),
    );
}

/// Applies Career Archenemy rules (`CareerSetup.ArchenemyEmblem`)
pub fn apply_archenemy(game: &mut Game, human: Seat, spec: &ArchenemySpec) {
    if spec.schemes.is_empty() {
        return;
    }
    let mut holder: Option<Seat> = None;
    for seat in 0..game.seats() {
        let is_holder = if spec.player_is_archenemy { seat == human } else { seat != human && holder.is_none() };
        if is_holder {
            holder = Some(seat);
            game.player_mut(seat).life = spec.archenemy_life;
        } else {
            game.player_mut(seat).life = spec.challenger_life;
        }
    }
    if let Some(holder_seat) = holder {
        let trigger = triggered_mode_ability(
            Trigger::StepBegins {
                step: "upkeep".into(),
                who: "you".into(),
                graveyard: false,
                suspended: false,
                command: true,
            },
            "At the beginning of your upkeep, set the next Scheme in motion.",
            ModeAction::ArchenemyScheme { schemes: spec.schemes.clone() },
        );
        let name = spec.name.clone().unwrap_or_else(|| "Archenemy Scheme Deck".into());
        let def = TokenDef { name: name.clone(), abilities: vec![trigger], ..Default::default() }.card();
        command_object(game, holder_seat, def);
        log::inform(
            game,
            format!("Archenemy: {name} is active. A Scheme is set in motion at the start of the Archenemy's upkeep."),
        );
    }
}

/// Applies Career Two-Headed Giant rules (`CareerSetup.TwoHeadedGiantEmblem`)
pub fn apply_thg(game: &mut Game, human: Seat, names: &[String], spec: &ThgSpec) {
    let mut teams = vec![1u8; game.seats()];
    teams[human] = 0;
    let mut partner_found = false;
    let mut enemy_names = Vec::new();
    for (s, team) in teams.iter_mut().enumerate() {
        game.player_mut(s).life = spec.team_life;
        if s == human {
            continue;
        }
        let matches_partner = spec.partner_name.as_deref().is_none_or(|pn| names.get(s).is_some_and(|n| n == pn));
        if !partner_found && matches_partner {
            *team = 0;
            partner_found = true;
        } else {
            *team = 1;
            if let Some(n) = names.get(s) {
                enemy_names.push(n.clone());
            }
        }
    }
    game.ally_teams = teams;
    game.ends_when_humans_out = true;
    let partner_label = spec.partner_name.as_deref().unwrap_or("AI Partner");
    let trigger = triggered_mode_ability(
        Trigger::StepBegins {
            step: "upkeep".into(),
            who: "any".into(),
            graveyard: false,
            suspended: false,
            command: true,
        },
        "When both opposing heads are eliminated, your team wins the game.",
        ModeAction::ThgCheck { human },
    );
    let def = TokenDef {
        name: format!("Two-Headed Giant ({partner_label})"),
        abilities: vec![trigger],
        ..Default::default()
    }
    .card();
    command_object(game, human, def);
    log::inform(
        game,
        format!(
            "Two-Headed Giant: You and {partner_label} battle {} ({} life each).",
            enemy_names.join(" & "),
            spec.team_life
        ),
    );
}

/// Resolves a Career mode emblem/objective effect (`EffectDef::CareerModeEffect`)
pub fn resolve_mode(game: &mut Game, d: &mut dyn Decider, controller: Seat, source: ObjId, action: &ModeAction) {
    match action {
        ModeAction::Noop => {}
        ModeAction::HordeFlip { survive, flip, ramp_every } => {
            game.horde_turns += 1;
            let turn = game.horde_turns;
            if *survive > 0 && turn > *survive {
                log::inform(game, format!("The horde is spent: you lived through {survive} of its turns."));
                game.player_mut(controller).lost = true;
                for s in 0..game.seats() {
                    if s != controller && !game.player(s).lost {
                        game.player_mut(s).won = true;
                    }
                }
                game.over = true;
                return;
            }
            let count = (*flip + (turn - 1) / (*ramp_every).max(1)).max(1) as usize;
            if *survive <= 0
                && game.player(controller).library.len() < count
                && !game.player(controller).graveyard.is_empty()
            {
                let gy = std::mem::take(&mut game.player_mut(controller).graveyard);
                for id in &gy {
                    game.obj_mut(*id).zone = Zone::Library;
                    game.obj_mut(*id).zcc += 1;
                }
                let mut lib = std::mem::take(&mut game.player_mut(controller).library);
                lib.extend(gy);
                game.rng.shuffle(&mut lib);
                game.player_mut(controller).library = lib;
                log::inform(game, format!("Endless Horde: wave {turn} reshuffles the fallen back into the tide."));
            }
            let flipped: Vec<ObjId> = {
                let lib = &game.player(controller).library;
                lib.iter().take(count).copied().collect()
            };
            for id in flipped {
                let is_perm = game.obj(id).def.is_permanent_card();
                if is_perm {
                    rules::put_onto_battlefield(game, d, id, controller);
                } else {
                    game.move_to(id, Zone::Graveyard);
                }
            }
        }
        ModeAction::ArchenemyScheme { schemes } => {
            if schemes.is_empty() {
                return;
            }
            let idx = game.archenemy_index;
            game.archenemy_index += 1;
            let scheme = &schemes[idx % schemes.len()];
            let prev_scheme = game.active_scheme.replace((scheme.name.clone(), scheme.text.clone()));
            log::inform(game, format!("Scheme in motion: {}: {}", scheme.name, scheme.text));
            if scheme.gain_life > 0 {
                rules::gain_life(game, controller, scheme.gain_life);
            }
            if scheme.draw_cards > 0 {
                rules::draw(game, controller, scheme.draw_cards as usize);
            }
            for opp in game.opponents_of(controller) {
                if scheme.damage_opponents > 0 {
                    rules::deal_damage(game, source, Target::Player(opp), scheme.damage_opponents, false);
                }
                if scheme.life_loss_opponents > 0 {
                    rules::lose_life(game, opp, scheme.life_loss_opponents);
                }
                if scheme.opponents_discard > 0 {
                    rules::discard(game, d, opp, scheme.opponents_discard);
                }
            }
            for (def, tapped) in &scheme.permanents {
                let id = game.create_obj(def.clone(), controller, Zone::Exile);
                rules::put_onto_battlefield(game, d, id, controller);
                if *tapped && game.battlefield.contains(&id) {
                    game.obj_mut(id).tapped = true;
                }
            }
            if let Some(emblem_def) = &scheme.emblem {
                emblem_of_card(game, controller, emblem_def);
            }
            game.active_scheme = prev_scheme;
        }
        ModeAction::PuzzleWin { human } => {
            if !game.player(*human).lost {
                for s in 0..game.seats() {
                    if s != *human {
                        game.player_mut(s).lost = true;
                    }
                }
                game.player_mut(*human).won = true;
                game.over = true;
            }
        }
        ModeAction::PuzzleLose { human } => {
            if !game.over && !game.player(*human).lost {
                game.player_mut(*human).lost = true;
                game.over = true;
            }
        }
        ModeAction::PuzzleProtect { human, card_name } => {
            if game.over || game.player(*human).lost {
                return;
            }
            let kept = game
                .battlefield
                .iter()
                .any(|&id| game.obj(id).controller == *human && game.obj(id).def.name.eq_ignore_ascii_case(card_name));
            if kept {
                for s in 0..game.seats() {
                    if s != *human {
                        game.player_mut(s).lost = true;
                    }
                }
                game.player_mut(*human).won = true;
            } else {
                game.player_mut(*human).lost = true;
            }
            game.over = true;
        }
        ModeAction::ThgCheck { human } => {
            if game.over || game.player(*human).lost {
                return;
            }
            if game.opponents_of(*human).is_empty() {
                log::inform(game, "Two-Headed Giant: Both opposing heads have fallen, your team wins!".into());
                game.player_mut(*human).won = true;
                game.over = true;
            }
        }
    }
}

/// `CareerTimedTwists.add`: an "Emblem Twist" holding the timed twists, as triggered abilities; none without twists
pub fn twists_emblem(game: &mut Game, seat: Seat, twists: &[Timed]) -> Option<ObjId> {
    if twists.is_empty() {
        return None;
    }
    let abilities = twists
        .iter()
        .map(|t| {
            let mut a: AbilityDef = serde_json::from_value(serde_json::json!({
                "class": "TriggeredAbility", "on": {"e": "enters"}, "effects": [], "rule": t.rule}))
            .expect("a triggered ability");
            if let AbilityDef::TriggeredAbility { on, effects, .. } = &mut a {
                *on = t.on.clone();
                *effects = vec![EffectDef::CareerTwistEffect { twist: t.twist.clone() }];
            }
            a
        })
        .collect();
    let def = TokenDef { name: "Emblem Twist".into(), abilities, ..Default::default() }.card();
    Some(command_object(game, seat, def))
}

/// An emblem `seat` gets (`Game.addEmblem`), registered as it's made, after every card's abilities
fn command_object(game: &mut Game, seat: Seat, def: CardDef) -> ObjId {
    let id = game.create_obj(Arc::new(def), seat, Zone::Library);
    game.obj_mut(id).trigger_order = (1 << 32) + id.0 as u64;
    game.obj_mut(id).mode_banner = true;
    game.move_to(id, Zone::Command);
    id
}

/// `TwistEffect.apply`: the message, the edge (" gets an edge"), then the life, gained or lost (`loseLife`, not damage)
pub fn resolve(game: &mut Game, d: &mut dyn Decider, controller: Seat, twist: &Twist) {
    if let Some(m) = &twist.message {
        log::inform(game, m.clone());
    }
    if let Some(then) = &twist.then {
        edge(game, d, controller, then);
    }
    if twist.gain_life > 0 {
        rules::gain_life(game, controller, twist.gain_life);
    } else if twist.gain_life < 0 {
        rules::lose_life(game, controller, -twist.gain_life);
    }
}

/// Whether a trigger is a Career timed twist's, which triggers once each game
pub fn is_timed(t: &Trigger) -> bool {
    matches!(t, Trigger::CareerTurn { .. } | Trigger::CareerLife { .. } | Trigger::CareerCast { .. })
}

/// `StateTriggeredAbility` for the life twists: in the order the emblem has them, the first whose player is in the
/// game at or below its life triggers, unless one of the emblem's is already waiting or on the stack (Java keeps
/// that flag by source, not by ability); one that has triggered once doesn't again
pub fn life_triggers(game: &mut Game) {
    if game.command.is_empty() {
        return;
    }
    let sources: Vec<ObjId> = game.command.to_vec();
    for src in sources {
        let held = game.pending.iter().chain(game.stack.iter()).any(|t| {
            t.card == src && t.ability.is_some() && matches!(game.trigger_of(t), Some(Trigger::CareerLife { .. }))
        });
        if held {
            continue;
        }
        let o = game.obj(src);
        let fired = o.def.abilities.iter().enumerate().find(|(i, a)| match a.trigger() {
            Some(Trigger::CareerLife { seat, life }) => {
                let p = game.player(*seat);
                !game.career_fired.contains(&(src, *i)) && !p.lost && !p.won && p.life <= *life
            }
            _ => false,
        });
        if let Some((i, _)) = fired {
            let t = StackItem { ability: Some((i, o.zcc)), ..StackItem::spell(src, o.controller) };
            game.pending.push(t);
        }
    }
}

/// The timed twists among triggers about to go on the stack that have triggered before are gone; the others count
/// (`TriggeredAbilityImpl.setTriggersLimitEachGame(1)`)
pub fn once_each_game(game: &mut Game, pending: &mut Vec<StackItem>) {
    pending.retain(|t| {
        let Some((i, _)) = t.ability else { return true };
        if !game.trigger_of(t).is_some_and(is_timed) {
            return true;
        }
        if game.career_fired.contains(&(t.card, i)) {
            return false;
        }
        game.career_fired.push((t.card, i));
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decide::{Answer, Query};
    use crate::state::Step;

    struct Pass;
    impl Decider for Pass {
        fn answer(&mut self, _game: &Game, _seat: Seat, _q: &Query) -> Answer {
            Answer::Bool(false)
        }
    }

    #[test]
    fn card_emblem_copies_triggered_abilities() {
        let db = crate::cards();
        let Some(tremors) = db.get("Impact Tremors") else { return };
        let mut game = Game::new(2, 1);
        let id = emblem_of_card(&mut game, 0, &tremors);
        assert!(game.obj(id).card_emblem);
        assert!(
            game.obj(id).def.abilities.iter().any(|a| matches!(a, AbilityDef::TriggeredAbility { .. })),
            "Impact Tremors emblem must keep its ETB triggered ability"
        );
    }

    #[test]
    fn puzzle_horde_archenemy_and_thg_modes_apply_and_resolve() {
        let db = crate::cards();
        let forest = db.get("Forest").unwrap().clone();
        let bears = db.get("Grizzly Bears").unwrap().clone();
        let mut d = Pass;

        // 1. Puzzle with protect objective
        let mut g = Game::new(2, 1);
        let pz = PuzzleSpec {
            name: Some("Hold the Line".into()),
            text: None,
            opponent_first: false,
            goal: PuzzleGoal::Protect("Grizzly Bears".into()),
            you: PuzzleSide {
                life: Some(5),
                hand: vec![forest.clone()],
                library: vec![forest.clone()],
                battlefield: vec![(bears.clone(), false)],
                graveyard: vec![],
            },
            opponent: PuzzleSide { life: Some(20), ..PuzzleSide::default() },
        };
        apply_puzzle(&mut g, &mut d, 0, 1, &pz);
        assert_eq!(g.player(0).life, 5);
        assert_eq!(g.player(0).hand.len(), 1);
        assert_eq!(g.at_next_upkeep.len(), 1);
        resolve_mode(
            &mut g,
            &mut d,
            0,
            ObjId(0),
            &ModeAction::PuzzleProtect { human: 0, card_name: "Grizzly Bears".into() },
        );
        assert!(g.over && g.player(0).won && g.player(1).lost);

        // 2. Horde flip puts permanents onto battlefield and wins when waves exceed survive
        let mut hg = Game::new(2, 7);
        for _ in 0..4 {
            let id = hg.create_obj(bears.clone(), 1, Zone::Library);
            hg.player_mut(1).library.push(id);
        }
        apply_horde(
            &mut hg,
            0,
            1,
            &HordeSpec {
                name: Some("Beast Tide".into()),
                survive: 2,
                flip: 1,
                ramp_every: 1,
                life: Some(30),
                player_life: Some(25),
            },
        );
        assert_eq!(hg.player(0).life, 25);
        assert_eq!(hg.player(1).life, 30);
        let flip = ModeAction::HordeFlip { survive: 2, flip: 1, ramp_every: 1 };
        resolve_mode(&mut hg, &mut d, 1, ObjId(0), &flip);
        assert_eq!(hg.battlefield.len(), 1);
        resolve_mode(&mut hg, &mut d, 1, ObjId(0), &flip);
        assert_eq!(hg.battlefield.len(), 3); // wave 2 flips 2
        resolve_mode(&mut hg, &mut d, 1, ObjId(0), &flip);
        assert!(hg.over && hg.player(1).lost);

        // 3. Archenemy scheme deals damage and draws cards
        let mut ag = Game::new(4, 3);
        for s in 0..4 {
            let id = ag.create_obj(forest.clone(), s, Zone::Library);
            ag.player_mut(s).library.push(id);
        }
        let schemes = vec![SchemeSpec {
            name: "All Shall Smolder".into(),
            text: "Deal 3 damage to each opponent and draw a card.".into(),
            damage_opponents: 3,
            draw_cards: 1,
            gain_life: 2,
            ..SchemeSpec::default()
        }];
        apply_archenemy(
            &mut ag,
            0,
            &ArchenemySpec {
                name: None,
                player_is_archenemy: false,
                archenemy_life: 60,
                challenger_life: 20,
                schemes: schemes.clone(),
            },
        );
        assert_eq!(ag.player(1).life, 60);
        assert_eq!(ag.player(0).life, 20);
        let cmd = ag.command[0];
        resolve_mode(&mut ag, &mut d, 1, cmd, &ModeAction::ArchenemyScheme { schemes });
        assert_eq!(ag.player(1).life, 62);
        assert_eq!(ag.player(1).hand.len(), 1);
        assert_eq!(ag.player(0).life, 17);

        // 4. Two-Headed Giant sets ally teams and wins when enemies fall
        let mut tg = Game::new(4, 9);
        let names = vec!["Hero".into(), "Partner".into(), "Foe1".into(), "Foe2".into()];
        apply_thg(
            &mut tg,
            0,
            &names,
            &ThgSpec { name: None, partner_name: Some("Partner".into()), team_life: 30, commander: false },
        );
        assert!(tg.is_ally(0, 1));
        assert!(!tg.is_ally(0, 2));
        assert_eq!(tg.player(0).life, 30);
        tg.player_mut(2).lost = true;
        tg.player_mut(3).lost = true;
        tg.step = Some(Step::Upkeep);
        let thg_emblem = tg.command[0];
        resolve_mode(&mut tg, &mut d, 0, thg_emblem, &ModeAction::ThgCheck { human: 0 });
        assert!(tg.over && tg.player(0).won);
    }

    #[test]
    fn puzzle_setup_does_not_trigger_garruks_uprising_etb() {
        let db = crate::cards();
        let craw = db.get("Craw Wurm").expect("Craw Wurm");
        let uprising = db.get("Garruk's Uprising").expect("Garruk's Uprising");
        let forest = db.get("Forest").expect("Forest");
        let growth = db.get("Giant Growth").expect("Giant Growth");
        let elves = db.get("Llanowar Elves").expect("Llanowar Elves");

        let mut g = Game::new(2, 11);
        let mut d = Pass;
        let pz = PuzzleSpec {
            name: Some("Trample Overkill".into()),
            text: Some("Your opponent is at 6 life with two 1/1 blockers. Win this turn.".into()),
            opponent_first: false,
            goal: PuzzleGoal::WinThisTurn,
            you: PuzzleSide {
                life: Some(20),
                hand: vec![growth],
                library: vec![],
                battlefield: vec![(craw, false), (uprising, false), (forest, false)],
                graveyard: vec![],
            },
            opponent: PuzzleSide {
                life: Some(6),
                hand: vec![],
                library: vec![],
                battlefield: vec![(elves.clone(), false), (elves, false)],
                graveyard: vec![],
            },
        };
        apply_puzzle(&mut g, &mut d, 0, 1, &pz);
        assert!(g.pending.is_empty(), "puzzle setup must not queue ETB triggers: {:?}", g.pending);
        assert!(g.batch_pending.is_empty(), "puzzle setup must not queue batch ETB triggers");
        assert!(g.stack.is_empty());
        assert!(!g.over && !g.player(0).lost);

        // Advancing through upkeep into precombat main with an empty library must not trigger Garruk's Uprising
        // or cause a draw-step loss (turn 1 skips starting player's draw step in 2P).
        g.turn = 1;
        g.active = Some(0);
        g.priority = Some(0);
        g.step = Some(Step::Upkeep);
        struct StopAtMain;
        impl Decider for StopAtMain {
            fn answer(&mut self, _game: &Game, _seat: Seat, _q: &Query) -> Answer {
                Answer::Bool(false)
            }
            fn stop_after(&mut self, _game: &Game, step: Step) -> bool {
                step == Step::PrecombatMain
            }
        }
        let mut stop = StopAtMain;
        rules::play_from_priority(&mut g, &mut stop, 2);
        assert!(!g.over && !g.player(0).lost, "player must still be alive in main phase");
        assert!(g.stack.is_empty(), "Garruk's Uprising must not be on the stack");
    }

    #[test]
    fn horde_and_archenemy_and_thg_command_upkeep_triggers_fire_in_game_loop() {
        let db = crate::cards();
        let forest = db.get("Forest").expect("Forest");
        let corpse = db.get("Walking Corpse").expect("Walking Corpse");

        struct StopAfterTurn(u32);
        impl Decider for StopAfterTurn {
            fn answer(&mut self, _game: &Game, _seat: Seat, _q: &Query) -> Answer {
                Answer::Bool(false)
            }
            fn stop_after(&mut self, game: &Game, step: Step) -> bool {
                game.turn >= self.0 && step == Step::PrecombatMain
            }
        }

        // 1. Horde (#684): The Shambling Tide flips creatures onto the battlefield on its upkeep with haste.
        let mut hg = Game::new(2, 17);
        for _ in 0..10 {
            let f = hg.create_obj(forest.clone(), 0, Zone::Library);
            hg.player_mut(0).library.push(f);
            let z = hg.create_obj(corpse.clone(), 1, Zone::Library);
            hg.player_mut(1).library.push(z);
        }
        apply_horde(
            &mut hg,
            0,
            1,
            &HordeSpec {
                name: Some("The Shambling Tide".into()),
                survive: 8,
                flip: 1,
                ramp_every: 2,
                life: Some(20),
                player_life: Some(20),
            },
        );
        hg.turn = 1;
        hg.active = Some(0);
        hg.priority = Some(0);
        hg.step = Some(Step::Untap);
        let mut stop = StopAfterTurn(2);
        rules::play_from_priority(&mut hg, &mut stop, 3);
        assert_eq!(hg.horde_turns, 1, "Horde upkeep trigger must fire on Horde's first turn");
        assert!(
            hg.battlefield.iter().any(|&id| hg.obj(id).controller == 1 && hg.obj(id).def.name == "Walking Corpse"),
            "Horde must flip Walking Corpse onto the battlefield"
        );

        // 2. Archenemy (#686): schemes trigger on the Archenemy's upkeep (including turn 1 when Archenemy goes first).
        let schemes = vec![SchemeSpec {
            name: "All Shall Smolder in My Wake".into(),
            text: "Deal 3 damage to each opponent.".into(),
            damage_opponents: 3,
            ..SchemeSpec::default()
        }];
        let mut ag = Game::new(4, 19);
        ag.log = Some(Vec::new());
        for s in 0..4 {
            for _ in 0..5 {
                let f = ag.create_obj(forest.clone(), s, Zone::Library);
                ag.player_mut(s).library.push(f);
            }
        }
        apply_archenemy(
            &mut ag,
            0,
            &ArchenemySpec {
                name: Some("Hunt the Dread Tyrant".into()),
                player_is_archenemy: false,
                archenemy_life: 60,
                challenger_life: 20,
                schemes: schemes.clone(),
            },
        );
        ag.turn = 1;
        ag.active = Some(0);
        ag.priority = Some(0);
        ag.step = Some(Step::Untap);
        let mut stop_ae = StopAfterTurn(2);
        rules::play_from_priority(&mut ag, &mut stop_ae, 3);
        assert_eq!(ag.archenemy_index, 1, "Archenemy scheme must fire on Archenemy's upkeep (seat 1, turn 2)");
        assert_eq!(ag.player(0).life, 17, "Scheme must deal 3 damage to challengers");
        assert!(
            ag.log.as_ref().unwrap().iter().any(|l| l.contains("Scheme in motion: All Shall Smolder")),
            "Archenemy scheme log must appear"
        );

        // Turn 1 when Archenemy goes first (player_is_archenemy = true) must also fire on Turn 1 upkeep.
        let mut ag1 = Game::new(4, 21);
        for s in 0..4 {
            let f = ag1.create_obj(forest.clone(), s, Zone::Library);
            ag1.player_mut(s).library.push(f);
        }
        apply_archenemy(
            &mut ag1,
            0,
            &ArchenemySpec {
                name: Some("Become the Archenemy".into()),
                player_is_archenemy: true,
                archenemy_life: 50,
                challenger_life: 20,
                schemes,
            },
        );
        ag1.turn = 1;
        ag1.active = Some(0);
        ag1.priority = Some(0);
        ag1.step = Some(Step::Untap);
        let mut stop_t1 = StopAfterTurn(1);
        rules::play_from_priority(&mut ag1, &mut stop_t1, 2);
        assert_eq!(ag1.archenemy_index, 1, "Archenemy scheme must fire on Turn 1 upkeep when Archenemy goes first");
        assert_eq!(ag1.player(1).life, 17);

        // 3. THG upkeep trigger fires from command zone on upkeep (and SBA ends game immediately once enemies fall).
        let mut tg = Game::new(4, 23);
        tg.log = Some(Vec::new());
        for s in 0..4 {
            let f = tg.create_obj(forest.clone(), s, Zone::Library);
            tg.player_mut(s).library.push(f);
        }
        let names = vec!["Hero".into(), "Partner".into(), "Foe1".into(), "Foe2".into()];
        apply_thg(
            &mut tg,
            0,
            &names,
            &ThgSpec { name: None, partner_name: Some("Partner".into()), team_life: 30, commander: false },
        );
        tg.turn = 1;
        tg.active = Some(0);
        tg.priority = Some(0);
        tg.step = Some(Step::Untap);
        let mut stop_thg = StopAfterTurn(1);
        rules::play_from_priority(&mut tg, &mut stop_thg, 2);
        assert!(
            tg.log.as_ref().unwrap().iter().any(|l| l.contains("When both opposing heads are eliminated")),
            "THG command upkeep trigger must fire on upkeep: {:?}",
            tg.log
        );
        // Eliminating both opposing heads ends the game immediately with team 0 alive.
        tg.player_mut(2).lost = true;
        tg.player_mut(3).lost = true;
        let mut pass = Pass;
        rules::play_from_priority(&mut tg, &mut pass, 2);
        assert!(tg.over && !tg.player(0).lost && !tg.player(1).lost);
    }

    #[test]
    fn horde_turns_survived_counts_only_horde_turns() {
        let db = crate::cards();
        let bears = db.get("Grizzly Bears").unwrap().clone();
        let mut d = Pass;
        let mut hg = Game::new(2, 11);
        for _ in 0..40 {
            let id = hg.create_obj(bears.clone(), 1, Zone::Library);
            hg.player_mut(1).library.push(id);
        }
        apply_horde(
            &mut hg,
            0,
            1,
            &HordeSpec {
                name: Some("Goblin Rush".into()),
                survive: 7,
                flip: 2,
                ramp_every: 3,
                life: Some(20),
                player_life: Some(20),
            },
        );
        let flip = ModeAction::HordeFlip { survive: 7, flip: 2, ramp_every: 3 };

        // Turn 8 (Horde's 4th turn): total turns = 8 > 7, but Horde only took 4 turns (3 completed).
        for horde_turn in 1..=4 {
            hg.turn = horde_turn * 2;
            hg.active = Some(1);
            resolve_mode(&mut hg, &mut d, 1, ObjId(0), &flip);
        }
        assert!(!hg.over, "Goblin Rush must not end on Horde's 4th turn (Turn 8)");
        assert_eq!(hg.horde_turns, 4);
        assert_eq!(hg.horde_turns_survived(1), 3, "dying during Horde's 4th turn means 3 completed Horde turns");

        // After Horde's 7th turn ends and control returns to human (Turn 15): 7 Horde turns survived.
        for horde_turn in 5..=7 {
            hg.turn = horde_turn * 2;
            hg.active = Some(1);
            resolve_mode(&mut hg, &mut d, 1, ObjId(0), &flip);
        }
        assert!(!hg.over);
        hg.turn = 15;
        hg.active = Some(0);
        assert_eq!(hg.horde_turns_survived(1), 7);

        // Horde's 8th upkeep: Horde is spent and human wins with 7 Horde turns survived.
        hg.turn = 16;
        hg.active = Some(1);
        resolve_mode(&mut hg, &mut d, 1, ObjId(0), &flip);
        assert!(hg.over && hg.player(1).lost && hg.player(0).won);
        assert_eq!(hg.horde_turns_survived(1), 7);
    }

    #[test]
    fn archenemy_discard_scheme_exposes_active_scheme_and_discard_context() {
        let db = crate::cards();
        let forest = db.get("Forest").unwrap().clone();
        let mut ag = Game::new(2, 5);
        ag.log = Some(Vec::new());
        for _ in 0..2 {
            let f = ag.create_obj(forest.clone(), 0, Zone::Hand);
            ag.player_mut(0).hand.push(f);
        }
        struct CaptureDiscard {
            seen_scheme: Option<(String, String)>,
            seen_action: Option<&'static str>,
            seen_view_scheme: Option<serde_json::Value>,
        }
        impl Decider for CaptureDiscard {
            fn answer(&mut self, game: &Game, _seat: Seat, q: &Query) -> Answer {
                if let Query::Cards { objs, .. } = q {
                    self.seen_scheme = game.active_scheme.clone();
                    self.seen_action = game.hand_action;
                    let view = crate::view::game_view(game, 0, &["Hero", "Tyrant"]);
                    self.seen_view_scheme = view.get("activeScheme").cloned();
                    return Answer::Obj(objs[0]);
                }
                Answer::Bool(false)
            }
        }
        let mut dec = CaptureDiscard { seen_scheme: None, seen_action: None, seen_view_scheme: None };
        let schemes = vec![SchemeSpec {
            name: "Your Fate Is Thrice Sealed".into(),
            text: "Each opponent discards a card.".into(),
            opponents_discard: 1,
            ..SchemeSpec::default()
        }];
        resolve_mode(&mut ag, &mut dec, 1, ObjId(0), &ModeAction::ArchenemyScheme { schemes });
        assert_eq!(
            dec.seen_scheme,
            Some(("Your Fate Is Thrice Sealed".into(), "Each opponent discards a card.".into()))
        );
        assert_eq!(dec.seen_action, Some("discard"));
        assert_eq!(
            dec.seen_view_scheme,
            Some(serde_json::json!({
                "name": "Your Fate Is Thrice Sealed",
                "text": "Each opponent discards a card."
            }))
        );
        assert!(ag.active_scheme.is_none(), "active_scheme must clear after scheme resolves");
        assert!(ag.hand_action.is_none(), "hand_action must clear after discard finishes");
    }
}
