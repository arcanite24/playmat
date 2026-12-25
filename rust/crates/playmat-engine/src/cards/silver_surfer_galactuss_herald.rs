//! Silver Surfer, Galactus's Herald: "Flying. When Silver Surfer enters, you may search your library for a card named
//! Galactus, Devourer of Worlds, reveal it, put it into your hand, then shuffle. Whenever Silver Surfer deals combat
//! damage to a player, until the end of your next turn, target creature attacks that player each combat if able."

use super::*;
use crate::state::ResolvedStatic;

const REQ: &str = "SilverSurferGalactussHerald.SilverSurferGalactussHeraldRequirementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SilverSurferGalactussHerald.SilverSurferGalactussHeraldEffect", apply),
    Handler::requirement(
        REQ,
        applies,
        &[Require::MustAttack(always_true), Require::MustAttackPlayer(must_attack_defender)],
    )
    .lasting(),
];

/// Adds a requirement lasting until the end of your next turn forcing the targeted creature to attack the player
/// dealt combat damage by Silver Surfer.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let Some(defender) =
        game.combat_damaged_players.iter().rev().find(|&&(s, _)| s == src).map(|&(_, p)| p)
    else {
        return Some(());
    };
    let you = cx.controller();
    let seats = game.seats();
    let until = match game.active {
        Some(active) if active == you => game.turn + seats as u32,
        Some(active) => game.turn + ((you + seats - active) % seats) as u32,
        None => game.turn + 1,
    };
    let zcc = game.obj(target).zcc;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": REQ
    }))
    .ok()?;
    let timestamp = game.timestamp();
    game.static_amounts.push((src, timestamp, until as i32));
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(target), zcc), (Target::Player(defender), 0)],
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let until = cx.left(game, 0) as u32;
    game.turn <= until && cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn must_attack_defender(_game: &Game, cx: &StaticCx, _id: ObjId) -> Option<Seat> {
    cx.target_player(1)
}
