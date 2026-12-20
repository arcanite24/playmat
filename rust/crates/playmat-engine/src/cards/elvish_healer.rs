//! Elvish Healer: "{T}: Prevent the next 1 damage that would be dealt to any target this turn. If it's a green
//! creature, prevent the next 2 damage instead."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElvishHealer.ElvishHealerEffect", apply)];

/// Adds a prevention shield for 1 damage, or 2 if the target is a green creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else { return Some(()) };
    let (zcc, amount) = match target {
        Target::Obj(id) => {
            let amt = if game.obj(id).zone == Zone::Battlefield
                && game.has_type(id, CardType::Creature)
                && game.colors(id).contains(&Color::G)
            {
                2
            } else {
                1
            };
            (game.obj(id).zcc, amt)
        }
        Target::Player(_) => (0, 1),
    };
    game.prevent_to_target.push((target, zcc, amount, false, cx.source_id()));
    Some(())
}
