//! All Is Dust: "Each player sacrifices all permanents they control that are one or more colors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AllIsDust.AllIsDustEffect", apply)];

/// Every active permanent on the battlefield that is one or more colors is sacrificed.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let permanents: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for p in permanents {
        if game.obj(p).zone == Zone::Battlefield && !game.colors(p).is_empty() {
            sacrifice(game, p);
        }
    }
    Some(())
}
