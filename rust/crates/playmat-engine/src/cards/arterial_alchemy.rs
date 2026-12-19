//! Arterial Alchemy: "When Arterial Alchemy enters, create a Blood token for each opponent you have. Blood tokens you
//! control are Equipment in addition to their other types and have \"Equipped creature gets +2/+0\" and equip {2}."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ArterialAlchemy.ArterialAlchemyEffect",
    controlled_blood_token,
    Layer::Type(add_equipment),
)
.abilities(&["new SimpleStaticAbility(new BoostEquippedEffect(2, 0))", "new EquipAbility(2)"])
.and_layers(&[Layer::Ability(grant_equipment_abilities)])];

/// Matches Blood tokens you control on the battlefield while Arterial Alchemy remains on the battlefield.
fn controlled_blood_token(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && o.token
        && game.has_subtype(id, "Blood")
}

/// Adds the Equipment subtype in Layer 4.
fn add_equipment(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Equipment".into()]
}

/// Grants "Equipped creature gets +2/+0" and equip {2} in Layer 6.
fn grant_equipment_abilities(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    cx.abilities
        .iter()
        .cloned()
        .map(|mut a| {
            if let AbilityDef::EquipAbility { ref mut rule, .. } = a {
                if rule.is_empty() {
                    *rule = "Equip {2} <i>({2}: Attach to target creature you control. Equip only as a sorcery.)</i>"
                        .into();
                }
            }
            a
        })
        .collect()
}
