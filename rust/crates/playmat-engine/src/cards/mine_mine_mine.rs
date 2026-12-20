//! Mine, Mine, Mine!: "When Mine, Mine, Mine enters, each player puts their library into their hand. Players have no
//! maximum hand size and don't lose the game for drawing from an empty library. Each player can't cast more than one
//! spell each turn. When Mine, Mine, Mine leaves the battlefield, each player shuffles their hand and graveyard into
//! their library."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MineMineMine.MineMineMineDrawEffect", apply),
    Handler::replacement(
        "MineMineMine.MineMineMineDontLoseEffect",
        &[EventType::DrawCard],
        dont_lose_applies,
        dont_lose_replace,
    ),
];

/// Each living player, in turn order starting with the controller, puts their entire library into their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let lib = game.player(p).library.clone();
        if !lib.is_empty() && !put_cards(game, d, p, &lib, crate::card::PutCards::Hand) {
            return None;
        }
    }
    Some(())
}

/// Replaces drawing a card from an empty library so players do not lose that way.
fn dont_lose_applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    game.player(ev.player).library.is_empty()
}

fn dont_lose_replace(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    true
}
