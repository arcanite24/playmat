//! Gemcutter Buccaneer: "Whenever Gemcutter Buccaneer or another Pirate you control enters, create a tapped Treasure
//! token. Treasures you control are Equipment in addition to their other types and have \"Equipped creature gets
//! +2/+0,\" equip Pirate {1}, and equip {3}."

use super::*;
use crate::card::{Amount, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "GemcutterBuccaneer.GemcutterBuccaneerEffect",
    is_your_treasure,
    Layer::Type(add_equipment),
)
.and_layers(&[Layer::Ability(equipment_abilities)])];

/// Matches Treasure permanents controlled by Gemcutter Buccaneer's controller while Gemcutter Buccaneer is on the
/// battlefield.
fn is_your_treasure(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Battlefield && !o.phased_out && o.controller == cx.controller && game.has_subtype(id, "Treasure")
}

/// Adds the Equipment subtype in Layer 4.
fn add_equipment(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Equipment".into()]
}

/// Grants "Equipped creature gets +2/+0," equip Pirate {1}, and equip {3} in Layer 6.
fn equipment_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    let boost = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::BoostEnchantedEffect { power: Amount::Fixed(2), toughness: Amount::Fixed(0) }],
        graveyard: false,
        rule: "Equipped creature gets +2/+0.".into(),
    };
    let equip_pirate = AbilityDef::EquipAbility {
        effects: vec![EffectDef::EquipEffect],
        cost: vec![CostDef::ManaCost { cost: "{1}".into() }],
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter::of(vec![
                Pred::Type { t: CardType::Creature },
                Pred::Controller { who: "you".into() },
                Pred::Subtype { s: "Pirate".into() },
            ]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        colorless_discount: 0,
        equipment_discount: false,
        limit: 0,
        rule: "Equip Pirate {1}".into(),
    };
    let equip_three = AbilityDef::EquipAbility {
        effects: vec![EffectDef::EquipEffect],
        cost: vec![CostDef::ManaCost { cost: "{3}".into() }],
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter::of(vec![
                Pred::Type { t: CardType::Creature },
                Pred::Controller { who: "you".into() },
            ]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        colorless_discount: 0,
        equipment_discount: false,
        limit: 0,
        rule: "Equip {3} <i>({3}: Attach to target creature you control. Equip only as a sorcery.)</i>".into(),
    };
    vec![boost, equip_pirate, equip_three]
}
