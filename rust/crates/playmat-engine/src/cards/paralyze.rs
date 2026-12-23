//! Paralyze: "At the beginning of the upkeep of enchanted creature's controller, that player may pay {4}. If they do,
//! untap the creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Paralyze.ParalyzeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attached) = game.attached(cx.source_id()) else {
        return Some(());
    };
    if game.obj(attached).zone != Zone::Battlefield {
        return Some(());
    }
    let paying = game.obj(attached).controller;
    let Ok(cost) = ManaCost::parse("{4}") else {
        return Some(());
    };
    let name = game.obj(attached).name().to_string();
    if choose_use(game, d, paying, &format!("Pay {{4}} to untap {name}?"))? && pay_mana(game, d, paying, &cost) {
        untap(game.obj_mut(attached));
    }
    Some(())
}
