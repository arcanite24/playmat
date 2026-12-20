//! Gourmand's Talent: "During your turn, artifacts you control are Foods in addition to their other types and have
//! \"{2}, {T}, Sacrifice this artifact: You gain 3 life.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "GourmandsTalent.GourmandsTalentEffect",
    other_controlled_artifact,
    Layer::Type(add_food),
)
.abilities(&["new FoodAbility()"])
.and_layers(&[Layer::Ability(food_ability)])];

/// Matches other artifacts controlled by Gourmand's Talent's controller on the battlefield.
/// Java skips `source.getSourceId()` inside `GourmandsTalentEffect.apply` and wraps this effect
/// in `ConditionalContinuousEffect(..., MyTurnCondition.instance, ...)`.
fn other_controlled_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    id != cx.source
        && game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Artifact)
}

/// Adds the Food subtype in Layer 4.
fn add_food(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Food".into()]
}

/// Grants `FoodAbility` in Layer 6.
fn food_ability(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    cx.abilities.to_vec()
}
