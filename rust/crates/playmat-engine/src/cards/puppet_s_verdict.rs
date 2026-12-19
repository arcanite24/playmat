//! Puppet's Verdict: "Flip a coin. If you win the flip, destroy all creatures with power 2 or less. If you lose the
//! flip, destroy all creatures with power 3 or greater."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PuppetsVerdict.PuppetsVerdictEffect", apply)];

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

/// Flips a coin; destroys creatures with power 2 or less on a win, or power 3 or greater on a loss.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let won = flip_coin_winnable(game, d, cx.controller(), cx.source_id())?;
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.has_type(id, CardType::Creature)
                && if won { game.power_toughness(id).0 <= 2 } else { game.power_toughness(id).0 >= 3 }
        })
        .collect();
    for id in targets {
        destroy(game, id);
    }
    Some(())
}
