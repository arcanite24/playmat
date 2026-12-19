//! March of the Machines: "Each noncreature artifact is an artifact creature with power and toughness each equal to
//! its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "MarchOfTheMachines.MarchOfTheMachinesEffect",
    noncreature_artifact,
    Layer::CardType(add_creature),
)
.and_layers(&[Layer::SetPt(mana_value_pt)])];

/// Matches noncreature artifacts on the battlefield while March of the Machines remains on the battlefield.
/// Uses `!o.is(CardType::Creature)` rather than `game.has_type` so Layer 7b (`SetPt`) still applies
/// after Layer 4 adds `CardType::Creature`.
fn noncreature_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && game.has_type(id, CardType::Artifact)
        && !o.is(CardType::Creature)
}

fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

fn mana_value_pt(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
