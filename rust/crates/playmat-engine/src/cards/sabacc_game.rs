//! Sabacc Game: "Choose target permanent an opponent controls. That opponent chooses a permanent you control. Flip a
//! coin. If you win the flip, gain control of the permanent you chose. If you lose the flip, your opponent gains
//! control of the permanent they chose."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SabaccGame.SabaccGameEffect", apply)];

/// Mirrors `PlayerImpl.flipCoins` for a single winnable coin flip.
fn flip_coin(game: &mut Game, d: &mut dyn Decider, seat: Seat, source: ObjId) -> Option<bool> {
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
        let from = log::source(game)
            .map(|s| format!(" (source: {})", log::object(game, s)))
            .unwrap_or_default();
        let p = log::player(seat);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    Some(result == chosen)
}

fn gain_control_forever(game: &mut Game, target: ObjId, to: Seat) {
    if game.obj(target).zone != Zone::Battlefield || game.player(to).lost {
        return;
    }
    let before = game.obj(target).controller;
    let zcc = game.obj(target).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target,
        zcc,
        to,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != to {
        set_controller(game, target, to);
    }
    refresh_control(game);
}

/// Has the target permanent's controller choose a permanent the caster controls, flips a coin, and gives control of
/// the corresponding permanent permanently.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let opp = game.obj(target).controller;
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you)
        .collect();
    let chosen = if possible.is_empty() {
        None
    } else {
        let rule = item_rule(game, cx.item);
        choose_cards(game, d, opp, &possible, &possible, 1, 1, &rule)?.first().copied()
    };
    let won = flip_coin(game, d, you, cx.source_id())?;
    if won {
        gain_control_forever(game, target, you);
    } else if let Some(perm) = chosen {
        gain_control_forever(game, perm, opp);
    }
    Some(())
}
