//! Aegar, the Freezing Flame: "Whenever a creature or planeswalker an opponent controls is dealt excess damage, if a
//! Giant, Wizard, or spell you controlled dealt damage to it this turn, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AegarTheFreezingFlame.AegarTheFreezingFlameTriggeredAbility",
    "new DealtDamageAnyTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_PERMANENT, SetTargetPointer.PERMANENT, false)",
    excess_damage_from_ours,
)];

/// Matches Java's `AegarTheFreezingFlameTriggeredAbility.checkTrigger` (no intervening-if recheck on resolution).
/// Verifies that the damaged permanent is a creature or planeswalker an opponent controls, that excess damage was dealt
/// to it, and that a Giant, Wizard, or spell the trigger's controller controlled dealt damage to it this turn.
fn excess_damage_from_ours(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(&Target::Obj(damaged)) = item.targets.first().and_then(|ts| ts.first()) else { return false };
    let Some(&damaged_zcc) = item.target_zcc.first().and_then(|zs| zs.first()) else { return false };
    let o = game.obj(damaged);
    if o.controller == item.controller {
        return false;
    }
    if !(game.has_type(damaged, CardType::Creature) || game.has_type(damaged, CardType::Planeswalker)) {
        return false;
    }
    let target = Target::Obj(damaged);
    let mut had_excess = false;
    let mut qualified_source = false;
    for d in &game.watch.damage {
        if d.to != target || d.to_zcc != damaged_zcc {
            continue;
        }
        if d.excess >= 1 {
            had_excess = true;
        }
        if d.source_controller == item.controller && is_giant_wizard_or_spell(game, d) {
            qualified_source = true;
        }
    }
    had_excess && qualified_source
}

/// Checks whether a `DamageSeen` source was a Giant, a Wizard, or a spell.
fn is_giant_wizard_or_spell(game: &Game, d: &crate::state::DamageSeen) -> bool {
    let o = game.obj(d.source);
    if o.zone == Zone::Battlefield && o.zcc == d.source_zcc {
        return game.has_subtype(d.source, "Giant") || game.has_subtype(d.source, "Wizard");
    }
    if o.zone == Zone::Stack && o.zcc == d.source_zcc {
        return true;
    }
    if let Some(lki) = &o.lki_def {
        if lki.subtypes.iter().any(|s| s == "Giant" || s == "Wizard")
            || lki.types.iter().any(|t| matches!(t, CardType::Instant | CardType::Sorcery))
        {
            return true;
        }
    }
    o.def.subtypes.iter().any(|s| s == "Giant" || s == "Wizard")
        || o.def.types.iter().any(|t| matches!(t, CardType::Instant | CardType::Sorcery))
}
