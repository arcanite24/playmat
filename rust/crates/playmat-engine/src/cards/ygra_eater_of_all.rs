//! Ygra, Eater of All: "Ward: Sacrifice a Food. Other creatures are Food artifacts in addition to their other types and
//! have \"{2}, {T}, Sacrifice this permanent: You gain 3 life.\" Whenever a Food is put into a graveyard from the
//! battlefield, put two +1/+1 counters on Ygra, Eater of All."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "YgraEaterOfAll.YgraEaterOfAllEffect",
    other_creature,
    Layer::CardType(add_artifact),
)
.abilities(&["new FoodAbility()"])
.and_layers(&[Layer::Type(add_food), Layer::Ability(food_ability)])];

/// Matches every other creature on the battlefield while Ygra remains on the battlefield.
fn other_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id != cx.source
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
}

/// Adds the Artifact card type in Layer 4.
fn add_artifact(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact]
}

/// Adds the Food subtype in Layer 4.
fn add_food(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Food".into()]
}

/// Grants `FoodAbility` in Layer 6.
fn food_ability(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<crate::card::AbilityDef> {
    cx.abilities.to_vec()
}
