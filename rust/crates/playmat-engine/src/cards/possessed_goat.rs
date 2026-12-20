//! Possessed Goat: "{3}, Discard a card: Put three +1/+1 counters on Possessed Goat and it becomes a black Demon in
//! addition to its other colors and types. Activate only once."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "PossessedGoat.PossessedGoatEffect",
    is_this,
    Layer::Type(demon),
)
.on_start(become_black)
.lasting()];

/// Captures the source permanent's zone-change count when the ability resolves and adds black via Layer 5
/// (`color_overrides`, retained alongside existing colors, persisting for as long as it stays on the battlefield).
fn become_black(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let zcc = game.obj(cx.source).zcc;
    game.color_overrides.push((cx.source, zcc, vec![Color::B], true, false));
    Some(vec![(Target::Obj(cx.source), zcc)])
}

/// Applies only while the source permanent remains the same object on the battlefield.
fn is_this(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Layer 4: adds the Demon creature subtype in addition to its other types.
fn demon(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Demon".into()]
}
