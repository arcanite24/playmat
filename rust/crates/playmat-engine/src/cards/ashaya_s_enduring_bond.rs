//! Ashaya's Enduring Bond: "Discover X, where X is the amount of mana spent to cast this spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AshayasEnduringBond.AshayasEnduringBondEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = game.obj(cx.source_id()).mana_spent as i32;
    if !discover(game, d, cx.controller(), x) {
        return None;
    }
    Some(())
}
