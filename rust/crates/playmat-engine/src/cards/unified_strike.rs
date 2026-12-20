//! Unified Strike: "Exile target attacking creature if its power is less than or equal to the number of Soldiers on
//! the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnifiedStrike.UnifiedStrikeEffect", apply)];

/// Exiles the targeted attacking creature if its power is at most the number of Soldier permanents on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let soldiers = game.battlefield.iter().filter(|&&p| game.has_subtype(p, "Soldier")).count() as i32;
    if game.power_toughness(creature).0 <= soldiers {
        game.move_to(creature, Zone::Exile);
    }
    Some(())
}
