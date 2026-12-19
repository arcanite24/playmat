//! Dan Lewis: "Noncreature, non-Equipment artifacts you control are Equipment in addition to their other types and
//! have \"Equipped creature gets +1/+0\" and equip {1}. Doctor's companion."

use super::*;
use crate::card::{Amount, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "DanLewis.DanLewisEffect",
    on_battlefield,
    Layer::Type(add_equipment),
)
.and_layers(&[Layer::Ability(equipment_abilities), Layer::ModifyPt(equipped_bonus)])];

fn on_battlefield(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.obj(id).zone == Zone::Battlefield
}

/// Checks whether `id` is already an Equipment without querying Layer 4 `card_statics::has_subtype`,
/// so Dan Lewis's own Layer 4 addition does not prevent its Layer 6 or Layer 7c contributions from applying.
fn is_already_equipment(game: &Game, id: ObjId) -> bool {
    game.obj(id).def.subtypes.iter().any(|s| s == "Equipment") || game.added_subtypes(id).contains(&"Equipment")
}

/// Matches noncreature, non-Equipment artifacts on the battlefield controlled by Dan Lewis's controller.
fn qualifies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Artifact)
        && !game.has_type(id, CardType::Creature)
        && !is_already_equipment(game, id)
}

/// Adds the Equipment subtype in Layer 4.
fn add_equipment(game: &Game, cx: &StaticCx, id: ObjId) -> Vec<String> {
    if qualifies(game, cx, id) {
        vec!["Equipment".into()]
    } else {
        Vec::new()
    }
}

/// Grants `"Equipped creature gets +1/+0."` and `Equip {1}` in Layer 6.
fn equipment_abilities(game: &Game, cx: &StaticCx, id: ObjId) -> Vec<AbilityDef> {
    if !qualifies(game, cx, id) {
        return Vec::new();
    }
    let boost = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::BoostEnchantedEffect { power: Amount::Fixed(1), toughness: Amount::Fixed(0) }],
        graveyard: false,
        rule: "Equipped creature gets +1/+0.".into(),
    };
    let equip = AbilityDef::EquipAbility {
        effects: vec![EffectDef::EquipEffect],
        cost: vec![CostDef::ManaCost { cost: "{1}".into() }],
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
        rule: "Equip {1}".into(),
    };
    vec![boost, equip]
}

/// Applies the +1/+0 boost from each artifact Dan Lewis turns into an Equipment attached to `id`.
/// Handled directly in Layer 7c because `state.rs::power_toughness` scans printed `BoostEnchantedEffect`
/// statics rather than ones granted through Layer 6.
fn equipped_bonus(game: &Game, cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let count = game
        .attachments(id)
        .filter(|&att| qualifies(game, cx, att))
        .count() as i32;
    (count, 0)
}
