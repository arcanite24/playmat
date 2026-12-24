//! Ral, Monsoon Mage // Ral, Leyline Prodigy:
//! - "Whenever you cast an instant or sorcery spell during your turn, flip a coin. If you lose the flip, Ral deals 1
//!   damage to you. If you win the flip, you may exile Ral. If you do, return him to the battlefield transformed under
//!   his owner's control."
//! - "+1: Until your next turn, instant and sorcery spells you cast cost {1} less to cast."
//! - "-8: Exile the top eight cards of your library. You may cast instant and sorcery spells from among them this turn
//!   without paying their mana costs."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const CAST_EXILED_HANDLER: &str = "RalMonsoonMage.RalLeylineProdigyCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RalMonsoonMage.RalMonsoonMageTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new RalMonsoonMageEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false)",
        during_your_turn,
    ),
    Handler::effect("RalMonsoonMage.RalMonsoonMageEffect", flip_and_transform),
    Handler::cost(
        "RalMonsoonMage.RalLeylineProdigyCostReductionEffect",
        CostKind::Reduce,
        applies_cost_reduction,
        reduce_one,
    )
    .until_your_next_turn(),
    Handler::effect("RalMonsoonMage.RalLeylineProdigyMinusEightEffect", exile_top_eight),
    Handler::as_though("RalMonsoonMage.RalLeylineProdigyCastEffect", AsThough::Play(play_exiled_free)),
];

/// Triggers only during your turn.
fn during_your_turn(game: &Game, item: &StackItem) -> bool {
    game.active == Some(item.controller)
}

/// Winnable coin flip matching XMage's `PlayerImpl.flipCoin(source, game, true)`.
fn flip_coin_winnable(game: &mut Game, d: &mut dyn Decider, controller: Seat, source: ObjId) -> Option<bool> {
    let chosen = choose_use(game, d, controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(controller);
        log::inform(game, format!("{p} chose {}", name(chosen)));
        log::inform(game, format!("{p} flipped {}{from}", name(result)));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{p} {outcome} the flip{from}"));
    }
    Some(result == chosen)
}

/// Flips a coin: on a loss deals 1 damage to you; on a win you may exile Ral and return him transformed.
fn flip_and_transform(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let won = flip_coin_winnable(game, d, you, src)?;
    if won {
        if choose_use(game, d, you, "Exile Ral and return him transformed?")? {
            let e = EffectDef::ExileAndReturnSourceEffect {
                your_control: false,
                tapped: false,
                transformed: true,
            };
            cx.run(game, d, &[e]);
            if d.stopped() {
                return None;
            }
        }
    } else {
        deal_damage(game, src, Target::Player(you), 1, false);
    }
    Some(())
}

/// Applies to instant and sorcery spells you cast.
fn applies_cost_reduction(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.seat == cx.controller
        && of.ability.is_none()
        && (of.face.is(CardType::Instant) || of.face.is(CardType::Sorcery))
}

/// Reduces the spell's generic mana cost by {1}.
fn reduce_one(_game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(1);
}

/// Exiles the top eight cards of your library and lets you cast instant and sorcery spells from among them free this
/// turn.
fn exile_top_eight(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(8).copied().collect();
    for c in &cards {
        game.move_to(*c, Zone::Exile);
    }
    let targets: Vec<(Target, u32)> = cards
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Exile)
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(CAST_EXILED_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets,
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

/// Lets you cast exiled instant or sorcery cards from this activation without paying their mana costs.
fn play_exiled_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    if !face.is(CardType::Instant) && !face.is(CardType::Sorcery) {
        return None;
    }
    let zcc = game.obj(id).zcc;
    if cx.targets.iter().any(|&(t, z)| t == Target::Obj(id) && z == zcc) {
        Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
    } else {
        None
    }
}
