//! Goblin Festival: "{2}: Goblin Festival deals 1 damage to any target. Flip a coin. If you lose the flip, choose
//! one of your opponents. That player gains control of Goblin Festival."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinFestival.GoblinFestivalChangeControlEffect", apply)];

/// Winnable coin flip (`PlayerImpl.flipCoin(source, game, true)`).
fn flip_winnable(game: &mut Game, d: &mut dyn Decider, seat: Seat, source: ObjId) -> Option<bool> {
    let chosen = choose_use(game, d, seat, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, seat)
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
        let p = log::player(seat);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    Some(result == chosen)
}

/// Flips a coin; on a loss, gives control of Goblin Festival indefinitely to a chosen opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if flip_winnable(game, d, you, src)? {
        return Some(());
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_target(game, d, you, &crate::card::TargetDef::TargetOpponent, Some(src), &rule, false);
    if d.stopped() {
        return None;
    }
    let Some(Target::Player(opp)) = chosen.and_then(|c| c.first().copied()) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: opp,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != opp {
        set_controller(game, src, opp);
    }
    refresh_control(game);
    if log::kept(game) {
        let line = format!("{} has gained control of {}", log::player(opp), log::object(game, src));
        log::inform(game, line);
    }
    Some(())
}
