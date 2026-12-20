//! Bludgeon Brawl: "Each noncreature, non-Equipment artifact is an Equipment with equip {X} and 'Equipped creature gets
//! +X/+0,' where X is that artifact's mana value."

use super::*;
use crate::card::{Amount, Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BludgeonBrawl.BludgeonBrawlEffect",
    affects,
    Layer::Type(add_equipment),
)
.and_layers(&[Layer::Ability(grant_abilities)])];

/// Matches noncreature, non-Equipment artifacts while Bludgeon Brawl is on the battlefield.
/// Checks printed subtypes for Equipment so Layer 4 adding Equipment does not hide the artifact from Layer 6 or 7c.
fn is_target_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Artifact)
        && !game.has_type(id, CardType::Creature)
        && !game.obj(id).def.subtypes.iter().any(|s| s == "Equipment")
}

/// Applies to target artifacts (Layer 4/6) and creatures (Layer 7c, for the boost from attached target artifacts).
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && (is_target_artifact(game, cx, id) || game.has_type(id, CardType::Creature))
}

/// Adds the Equipment subtype in Layer 4.
fn add_equipment(game: &Game, cx: &StaticCx, id: ObjId) -> Vec<String> {
    if is_target_artifact(game, cx, id) {
        vec!["Equipment".into()]
    } else {
        Vec::new()
    }
}

/// Grants equip {X} and "Equipped creature gets +X/+0." in Layer 6, where X is the artifact's mana value.
fn grant_abilities(game: &Game, cx: &StaticCx, id: ObjId) -> Vec<AbilityDef> {
    if !is_target_artifact(game, cx, id) {
        return Vec::new();
    }
    let mv = game.obj(id).def.mana_value();
    let equip = AbilityDef::EquipAbility {
        effects: vec![EffectDef::EquipEffect],
        cost: vec![CostDef::ManaCost { cost: format!("{{{mv}}}") }],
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
        rule: format!("Equip {{{mv}}}"),
    };
    let boost = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::BoostEnchantedEffect {
            power: Amount::Fixed(mv as i32),
            toughness: Amount::Fixed(0),
        }],
        graveyard: false,
        rule: format!("Equipped creature gets +{mv}/+0."),
    };
    vec![boost, equip]
}
