//! Fighting Chance: "For each blocking creature, flip a coin. If you win the flip, prevent all combat damage that
//! would be dealt by that creature this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FightingChance.FightingChanceEffect", apply),
    Handler::replacement(
        "FightingChance.PreventEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    ),
];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, true) && ev.source.is_some_and(|s| cx.target_obj(game, 0) == Some(s))
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}

/// `PlayerImpl.flipCoin(source, game, true)`: asks Heads or tails, flips, runs `FlipCoins` replacements, and logs.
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
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    Some(result == chosen)
}

/// Flips a coin for each blocking creature; on each win, prevents all combat damage dealt by that creature this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let blockers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).blocking.is_empty())
        .collect();
    for blocker in blockers {
        if flip_coin_winnable(game, d, controller, src)? {
            let ts = game.timestamp();
            let zcc = game.obj(blocker).zcc;
            let effect: EffectDef = serde_json::from_value(serde_json::json!({
                "class": "CardStatic",
                "handler": "FightingChance.PreventEffect",
            }))
            .ok()?;
            game.card_statics.push(crate::state::ResolvedStatic {
                effect,
                source: src,
                controller,
                timestamp: ts,
                targets: vec![(Target::Obj(blocker), zcc)],
                until_turn_of: None,
                lasting: false,
            });
        }
    }
    Some(())
}
