//! Animate Artifact: "Enchant artifact. As long as enchanted artifact isn't a creature, it's an artifact creature
//! with power and toughness each equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AnimateArtifact.AnimateArtifactContinuousEffect",
    enchanted_noncreature_artifact,
    Layer::CardType(add_creature),
)
.args(&["duration"])
.and_layers(&[Layer::SetPt(mana_value_pt)])];

/// Matches the enchanted permanent while it is not a printed creature.
/// Uses `o.is(CardType::Creature)` rather than `game.has_type` so Layer 7b (`SetPt`) still applies
/// after Layer 4 adds `CardType::Creature`.
fn enchanted_noncreature_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
        && o.zone == Zone::Battlefield
        && !o.is(CardType::Creature)
}

fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

fn mana_value_pt(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
