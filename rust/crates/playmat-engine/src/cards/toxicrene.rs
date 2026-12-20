//! Toxicrene: "Reach, deathtouch. Hypertoxic Miasma - All lands have '{T}: Add one mana of any color' and lose all
//! other abilities."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Toxicrene.ToxicreneEffect",
    all_lands,
    Layer::LoseAllAbilities,
)
.and_layers(&[Layer::Ability(any_color_mana)])];

/// Matches all lands on the battlefield while Toxicrene remains on the battlefield.
fn all_lands(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Land)
}

/// Grants "{T}: Add one mana of any color." at the same timestamp as `Layer::LoseAllAbilities` so it is not removed.
fn any_color_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::AnyColorManaAbility {
        amount: 1,
        effects: Vec::new(),
        cost: Vec::new(),
        no_tap: false,
        rule: "{T}: Add one mana of any color.".into(),
    }]
}
