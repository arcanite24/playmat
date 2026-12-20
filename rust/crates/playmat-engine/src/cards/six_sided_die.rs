//! Six-Sided Die: "Choose target creature. Roll a six-sided die.
//! 1: It has base toughness 1 until end of turn.
//! 2: Put two -1/-1 counters on it.
//! 3: Six-Sided Die deals 3 damage to it and you gain 3 life.
//! 4: It gets -4/-4 until end of turn.
//! 5: Destroy it.
//! 6: Exile it."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("SixSidedDie.SixSidedDieEffect", apply)];

/// Rolls a d6 and applies the matching result to the targeted creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let roll = roll_die(game, you, 6, cx.source_id());
    match roll {
        1 => {
            let zcc = game.obj(target).zcc;
            let at = game.timestamp();
            game.base_pt_sets.push(crate::state::BasePtSet {
                id: target,
                zcc,
                power: None,
                toughness: Some(Amount::Fixed(1)),
                source: cx.source_id(),
                controller: you,
                x: cx.item.x,
                at,
                until_eot: true,
            });
        }
        2 => {
            add_counters_by(game, target, "-1/-1", 2, Some(you));
        }
        3 => {
            deal_damage(game, cx.source_id(), Target::Obj(target), 3, false);
            gain_life(game, you, 3);
        }
        4 => {
            boost(game, target, -4, -4, Duration::EndOfTurn);
        }
        5 => {
            destroy(game, target);
        }
        6 => {
            game.move_to(target, Zone::Exile);
        }
        _ => {}
    }
    Some(())
}
