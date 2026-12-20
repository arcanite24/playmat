//! Soul Nova: "Exile target attacking creature and all Equipment attached to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulNova.SoulNovaEffect", apply)];

/// Exiles all Equipment attached to the targeted attacking creature, then exiles the creature itself.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let equipment: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.attached(p) == Some(target) && game.has_subtype(p, "Equipment"))
        .collect();
    for eq in equipment {
        if game.obj(eq).zone == Zone::Battlefield {
            game.move_to(eq, Zone::Exile);
        }
    }
    if game.obj(target).zone == Zone::Battlefield {
        game.move_to(target, Zone::Exile);
    }
    Some(())
}
