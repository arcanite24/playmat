//! Fiery Gambit: "Flip a coin until you lose a flip or choose to stop flipping. If you lose a flip, Fiery Gambit has
//! no effect. If you win one or more flips, Fiery Gambit deals 3 damage to target creature. If you win two or more
//! flips, Fiery Gambit deals 6 damage to each opponent. If you win three or more flips, draw nine cards and untap all
//! lands you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FieryGambit.FieryGambitEffect", apply)];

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

/// Flips coins until losing or choosing to stop, applying the cumulative rewards only if the controller stopped.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let mut flips_won = 0;
    let mut controller_stopped = false;
    while flip_coin_winnable(game, d, controller, src)? {
        flips_won += 1;
        let word = if flips_won == 1 { "flip." } else { "flips." };
        let msg = format!("You won {} {} Flip another coin?", flips_won, word);
        if !choose_use(game, d, controller, &msg)? {
            controller_stopped = true;
            break;
        }
    }
    if controller_stopped {
        if let Some(c) = cx.obj(0) {
            if game.obj(c).zone == Zone::Battlefield {
                deal_damage(game, src, Target::Obj(c), 3, false);
            }
        }
        if flips_won > 1 {
            for s in 0..game.seats() {
                if s != controller {
                    deal_damage(game, src, Target::Player(s), 6, false);
                }
            }
        }
        if flips_won > 2 {
            dredge_or_draw(game, d, controller, 9);
            if d.stopped() {
                return None;
            }
            for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
                if game.obj(p).controller == controller && game.has_type(p, CardType::Land) {
                    untap_permanent(game, p);
                }
            }
        }
    } else if log::kept(game) {
        let name = log::object(game, src);
        log::inform(game, format!("{} had no effect", name));
    }
    Some(())
}
