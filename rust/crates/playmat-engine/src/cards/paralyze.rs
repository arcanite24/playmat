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
    if !can_pay(game, paying, &cost) {
        return Some(());
    }
    if choose_use(game, d, paying, &format!("Pay {{4}} to untap {name}?"))? {
        let before = game.clone();
        let paid = pay_mana(game, d, paying, &cost);
        if d.stopped() {
            return None;
        }
        if paid {
            if game.obj(attached).zone == Zone::Battlefield {
                untap(game.obj_mut(attached));
            }
        } else {
            *game = before;
        }
    }
    Some(())
}
