//! Skittish Valesk: "At the beginning of your upkeep, flip a coin. If you lose the flip, turn Skittish Valesk face
//! down. Morph {5}{R}"

use super::*;
use crate::card::FaceDown;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkittishValesk.SkittishValeskEffect", apply)];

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

/// Flips a coin; if you lose, turns this creature face down as a 2/2 colorless creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if flip_coin_winnable(game, d, cx.controller(), src)? {
        return Some(());
    }
    let o = game.obj(src);
    if o.face_down || o.token || o.def.transform_back.is_some() || o.front.is_some() {
        return Some(());
    }
    let full = o.def.clone();
    let def = full.face_down(FaceDown::Morph);
    let o = game.obj_mut(src);
    if o.face_up.is_none() {
        o.face_up = Some(full);
    }
    o.face_down = true;
    o.face_down_as = None;
    o.def = Arc::new(def);
    Some(())
}
