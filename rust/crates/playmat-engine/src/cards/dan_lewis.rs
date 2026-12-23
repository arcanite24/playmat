//! Dan Lewis: "Noncreature, non-Equipment artifacts you control are Equipment in addition to their other types and
//! have \"Equipped creature gets +1/+0\" and equip {1}. Doctor's companion."

use super::*;
use crate::card::{Amount, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "DanLewis.DanLewisEffect",
    on_battlefield,
    Layer::Type(add_equipment),
)
.and_layers(&[Layer::Ability(equipment_abilities)])];

fn on_battlefield(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.obj(id).zone == Zone::Battlefield
}

/// Matches noncreature, non-Equipment artifacts on the battlefield controlled by Dan Lewis's controller,
/// checking Equipment status before Dan Lewis's own Layer 4 timestamp so earlier Layer 4 effects (e.g. Bludgeon Brawl)
/// still exclude them while Dan Lewis's own Layer 4 addition does not hide them from Layer 6.
fn qualifies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Artifact)
        && !game.has_type(id, CardType::Creature)
        && !has_subtype_before(game, id, "Equipment", cx.timestamp)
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
