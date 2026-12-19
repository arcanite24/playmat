//! Goblin Bomb: "At the beginning of your upkeep, you may flip a coin. If you win the flip, put a fuse counter on
//! Goblin Bomb. If you lose the flip, remove a fuse counter from Goblin Bomb. Remove five fuse counters from Goblin
//! Bomb, Sacrifice Goblin Bomb: Goblin Bomb deals 20 damage to target player or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinBomb.GoblinBombEffect", apply)];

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

/// Flips a coin; adds a fuse counter on a win or removes one on a loss.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    if flip_winnable(game, d, you, src)? {
        if log::kept(game) {
            log::inform(game, "Goblin Bomb: Won flip. Put a fuse counter on Goblin Bomb.".to_string());
        }
        add_counters_by(game, src, "fuse", 1, Some(you));
    } else {
        if log::kept(game) {
            log::inform(game, "Goblin Bomb: Lost flip. Remove a fuse counter from Goblin Bomb.".to_string());
        }
        if game.obj(src).counter("fuse") > 0 {
            let o = game.obj_mut(src);
            o.add_counters("fuse", -1);
            o.counters.retain(|(_, k)| *k > 0);
        }
    }
    Some(())
}
