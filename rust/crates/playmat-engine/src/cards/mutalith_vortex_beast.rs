//! Mutalith Vortex Beast: "Trample. Warp Vortex - When Mutalith Vortex Beast enters the battlefield, flip a coin for
//! each opponent you have. For each flip you win, draw a card. For each flip you lose, Mutalith Vortex Beast deals 3
//! damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MutalithVortexBeast.MutalithVortexBeastEffect", apply)];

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

/// Flips a coin for each living opponent; draws a card on a win, or deals 3 damage to that opponent on a loss.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    for opp in game.opponents_of(you) {
        if flip_coin_winnable(game, d, you, src)? {
            dredge_or_draw(game, d, you, 1);
            if d.stopped() {
                return None;
            }
        } else if !game.player(opp).lost {
            deal_damage(game, src, Target::Player(opp), 3, false);
        }
    }
    Some(())
}
