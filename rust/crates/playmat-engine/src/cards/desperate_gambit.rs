//! Desperate Gambit: "Choose a source you control and flip a coin. If you win the flip, the next time that source
//! would deal damage this turn, it deals double that damage instead. If you lose the flip, the next time it would
//! deal damage this turn, prevent that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DesperateGambit.DesperateGambitEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// Winnable coin flip matching XMage's `PlayerImpl.flipCoin(source, game, true)`.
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
        log::inform(game, format!("{p} chose {}", name(chosen)));
        log::inform(game, format!("{p} flipped {}{from}", name(result)));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{p} {outcome} the flip{from}"));
    }
    Some(result == chosen)
}

fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let you = cx.controller;
    let mut can: Vec<ObjId> = game
        .stack
        .iter()
        .filter(|i| i.ability.is_none() && i.controller == you)
        .map(|i| i.card)
        .collect();
    // In Java, the resolving spell is still on the stack during `TargetSource.possibleTargets`.
    can.push(cx.source);
    can.extend(game.battlefield.iter().copied().filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you));
    for &c in &game.player(you).graveyard {
        can.push(c);
    }
    for &c in game.exile.iter() {
        if game.obj(c).owner == you {
            can.push(c);
        }
    }
    can.dedup();
    if can.is_empty() {
        return Some(Vec::new());
    }
    let chosen = choose_cards(game, d, you, &can, &can, 1, 1, "source you control")?;
    let Some(&src) = chosen.first() else {
        return Some(Vec::new());
    };
    let won = flip_coin_winnable(game, d, you, cx.source)?;
    let zcc = game.obj(src).zcc;
    cx.set_left(game, if won { 2 } else { 1 });
    Some(vec![(Target::Obj(src), zcc)])
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let state = cx.left(game, 0);
    if state == 0 {
        return false;
    }
    if ev.amount <= 0 || !matches!(ev.kind, EventType::DamagePlayer | EventType::DamagePermanent) {
        return false;
    }
    let Some(chosen) = cx.target_obj(game, 0) else {
        return false;
    };
    ev.source == Some(chosen)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let state = cx.left(game, 0);
    if state == 0 {
        return false;
    }
    if state == 2 {
        ev.amount = ev.amount.saturating_mul(2);
    } else if !ev.preventable {
        return false;
    } else {
        cx.prevent(ev, i32::MAX);
    }
    cx.set_left(game, 0);
    false
}
