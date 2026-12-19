//! Nylea's Presence: "Enchanted land is every basic land type in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "NyleasPresence.NyleasPresenceLandTypeEffect",
    affects,
    Layer::Type(basic_land_types),
)
.and_layers(&[Layer::Ability(basic_mana_abilities)])];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

fn basic_land_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec![
        "Plains".into(),
        "Island".into(),
        "Swamp".into(),
        "Mountain".into(),
        "Forest".into(),
    ]
}

fn basic_mana_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![
        AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::BlackManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::RedManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() },
    ]
}
