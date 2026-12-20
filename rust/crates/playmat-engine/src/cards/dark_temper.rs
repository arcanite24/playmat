//! Dark Temper: "Dark Temper deals 2 damage to target creature. If you control a black permanent, destroy the creature
//! instead."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("DarkTemper.DarkTemperEffect", apply)];

/// Destroys target creature if the controller controls a black permanent, otherwise deals 2 damage to it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let has_black = game
        .battlefield
        .iter()
        .copied()
        .any(|p| game.obj(p).controller == you && game.colors(p).contains(&Color::B));
    if has_black {
        destroy(game, target);
    } else {
        deal_damage(game, cx.source_id(), Target::Obj(target), 2, false);
    }
    Some(())
}
