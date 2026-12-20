//! Force Drain: "Force Drain deals 2 damage to any target. If a player was dealt damage this way, you gain 2 life.
//! Scry 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForceDrain.ForceDrainEffect", apply)];

/// Deals 2 damage to the targeted permanent or player; if a player is dealt damage this way, gains 2 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else { return Some(()) };
    match target {
        Target::Obj(o) => {
            if game.obj(o).zone == Zone::Battlefield {
                deal_damage(game, cx.source_id(), Target::Obj(o), 2, false);
            }
        }
        Target::Player(p) => {
            if deal_damage(game, cx.source_id(), Target::Player(p), 2, false) > 0 {
                gain_life(game, cx.controller(), 2);
            }
        }
    }
    Some(())
}
