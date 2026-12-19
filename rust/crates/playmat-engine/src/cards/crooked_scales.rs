//! Crooked Scales: "{4}, {T}: Flip a coin. If you win the flip, destroy target creature an opponent controls. If you
//! lose the flip, destroy target creature you control unless you pay {3} and repeat this process."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrookedScales.CrookedScalesEffect", apply)];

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

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let your_guy = cx.obj(0);
    let their_guy = cx.obj(1);
    let cost = ManaCost { generic: 3, text: "{3}".into(), ..ManaCost::default() };
    let msg = "You lost the flip. Pay {3} to prevent your creature from being destroyed?";
    loop {
        if flip_coin_winnable(game, d, controller, cx.source_id())? {
            if let Some(their) = their_guy {
                destroy(game, their);
            }
            break;
        }
        let want_pay = choose_use(game, d, controller, msg)?;
        let paid = if want_pay {
            let ok = pay_mana(game, d, controller, &cost);
            if d.stopped() {
                return None;
            }
            ok
        } else {
            false
        };
        if !paid {
            if let Some(your) = your_guy {
                destroy(game, your);
            }
            break;
        }
        if game.player(controller).lost {
            break;
        }
    }
    Some(())
}
