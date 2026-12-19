//! Dwarven Scorcher: "Sacrifice Dwarven Scorcher: Dwarven Scorcher deals 1 damage to target creature unless that
//! creature's controller has Dwarven Scorcher deal 2 damage to them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DwarvenScorcher.DwarvenScorcherEffect", apply)];

/// Asks target creature's controller whether to take 2 damage; if they decline, deals 1 damage to the creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(creature).controller;
    if choose_use(game, d, ctrl, "Have this spell deal 2 damage to you?")? {
        deal_damage(game, cx.source_id(), Target::Player(ctrl), 2, false);
    } else {
        deal_damage(game, cx.source_id(), Target::Obj(creature), 1, false);
    }
    Some(())
}
