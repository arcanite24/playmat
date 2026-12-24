//! Mjolnir, Storm Hammer: "When Mjolnir enters, attach it to target legendary creature you control. Whenever
//! equipped creature attacks, tap target creature defending player controls and put a stun counter on it. Then
//! Mjolnir deals damage to each opponent equal to the number of tapped creatures that opponent controls. Equip {4}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "MjolnirStormHammer.TappedCreaturesControlledByTargetsControllerCount",
    tapped_creatures_count,
)];

/// Counts tapped creatures controlled by the first target creature's controller.
fn tapped_creatures_count(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Obj(target)) = game
        .resolving_item
        .as_ref()
        .and_then(|i| i.targets.first()?.first().copied())
    else {
        return 0;
    };
    let ctrl = game.obj(target).controller;
    game.battlefield
        .iter()
        .filter(|&&p| {
            let o = game.obj(p);
            !o.phased_out && o.controller == ctrl && game.has_type(p, CardType::Creature) && o.tapped
        })
        .count() as i32
}
