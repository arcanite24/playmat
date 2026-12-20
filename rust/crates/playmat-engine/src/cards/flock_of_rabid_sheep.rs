//! Flock of Rabid Sheep: "Flip X coins. For each flip you win, create a 2/2 green Sheep creature token named Rabid
//! Sheep."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FlockOfRabidSheep.FlockOfRabidSheepEffect", apply).tokens(&["RabidSheepToken"])];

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

/// Flips X coins and creates one Rabid Sheep token for each win.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let repeat = cx.item.x.max(0);
    let mut won_count = 0;
    for _ in 0..repeat {
        if flip_coin_winnable(game, d, controller, src)? {
            won_count += 1;
        }
    }
    if let Some(token) = cx.tokens.first() {
        if won_count > 0 {
            cx.create_tokens(game, d, token, won_count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
