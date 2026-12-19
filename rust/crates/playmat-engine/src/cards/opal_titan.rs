//! Opal Titan: "When an opponent casts a creature spell, if Opal Titan is an enchantment, Opal Titan becomes a 4/4
//! Giant creature with protection from each of that spell's colors."

use super::*;
use crate::card::{AbilityDef, Color};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "OpalTitan.OpalTitanBecomesCreatureEffect",
    is_this,
    Layer::SetCardTypes(creature_only),
)
.and_layers(&[
    Layer::SetSubTypes(giant_only),
    Layer::SetPt(four_four),
    Layer::Ability(protection_from_recorded_colors),
])
.on_start(record_colors)
.lasting()];

/// Records the triggering spell's colors as a WUBRG bitmask in `static_amounts` and anchors the effect to Opal Titan.
fn record_colors(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let mut mask: i32 = 0;
    if let Some(spell) = cx.target_obj(game, 0) {
        for c in game.colors(spell) {
            mask |= 1 << c.index();
        }
    }
    cx.set_left(game, mask);
    Some(vec![(Target::Obj(cx.source), game.obj(cx.source).zcc)])
}

/// Applies only to Opal Titan while it remains the same permanent on the battlefield.
fn is_this(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Replaces all card types with Creature (layer 4).
fn creature_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Creature])
}

/// Replaces all subtypes with Giant (layer 4).
fn giant_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<String>> {
    Some(vec!["Giant".into()])
}

/// Sets base power and toughness to 4/4 (layer 7b).
fn four_four(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (4, 4)
}

/// Grants protection from each color recorded from the triggering creature spell (layer 6).
fn protection_from_recorded_colors(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    let mask = cx.left(game, 0);
    Color::ALL
        .into_iter()
        .filter(|c| mask & (1 << c.index()) != 0)
        .map(|c| AbilityDef::ProtectionFromColorAbility { c })
        .collect()
}
