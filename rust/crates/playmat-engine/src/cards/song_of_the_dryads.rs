//! Song of the Dryads: "Enchant permanent. Enchanted permanent is a colorless Forest land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SongOfTheDryads.BecomesColorlessForestLandEffect",
    is_enchanted,
    Layer::SetCardTypes(land_only),
)
.and_layers(&[
    Layer::SetSubTypes(forest_only),
    Layer::Color(colorless),
    Layer::LoseAllAbilities,
    Layer::Ability(green_mana),
])];

fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

fn land_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Land])
}

fn forest_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<String>> {
    Some(vec!["Forest".into()])
}

fn colorless(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((Vec::new(), true))
}

fn green_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
