//! The Flesh Is Weak: "When The Flesh Is Weak enters, put a +1/+1 counter on each creature you control. Creatures you
//! control with +1/+1 counters on them are artifacts in addition to their other types. Nonartifact creatures get
//! -1/-1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "TheFleshIsWeak.TheFleshIsWeakEffect",
    controlled_creature_with_p1p1,
    Layer::CardType(add_artifact),
)];

/// Matches creatures you control with at least one +1/+1 counter on them while The Flesh Is Weak is on the battlefield.
fn controlled_creature_with_p1p1(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && o.counter("+1/+1") > 0
}

/// Adds the Artifact card type (layer 4).
fn add_artifact(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact]
}
