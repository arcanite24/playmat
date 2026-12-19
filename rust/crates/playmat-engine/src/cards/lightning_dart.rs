//! Lightning Dart: "Lightning Dart deals 1 damage to target creature. If that creature is white or blue, Lightning Dart
//! deals 4 damage to it instead."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("LightningDart.LightningDartEffect", apply)];

/// Deals 4 damage if the target creature is white or blue, otherwise 1 damage.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    let damage = if colors.contains(&Color::W) || colors.contains(&Color::U) { 4 } else { 1 };
    deal_damage(game, cx.source_id(), Target::Obj(target), damage, false);
    Some(())
}
