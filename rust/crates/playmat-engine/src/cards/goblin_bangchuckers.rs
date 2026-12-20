//! Goblin Bangchuckers: "{T}: Flip a coin. If you win the flip, Goblin Bangchuckers deals 2 damage to any target. If
//! you lose the flip, Goblin Bangchuckers deals 2 damage to itself."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinBangchuckers.GoblinBangchuckersEffect", apply)];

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

/// Flips a coin; on a win deals 2 damage to the target, on a loss deals 2 damage to itself.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if flip_winnable(game, d, cx.controller(), src)? {
        if let Some(t) = cx.target(0) {
            deal_damage(game, src, t, 2, false);
        }
    } else if cx.source_on_battlefield(game) {
        deal_damage(game, src, Target::Obj(src), 2, false);
    }
    Some(())
}
