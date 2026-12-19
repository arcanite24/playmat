//! Too Greedily, Too Deep: "Put target creature card from a graveyard onto the battlefield under your control. That
//! creature deals damage equal to its power to each other creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TooGreedilyTooDeep.TooGreedilyTooDeepEffect", apply)];

/// Returns the targeted creature card from a graveyard to the battlefield under the controller's control, then has it
/// deal damage equal to its power to each other creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(card).0;
    if power > 0 {
        let others: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| id != card && !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
            .collect();
        for creature in others {
            if game.obj(creature).zone == Zone::Battlefield {
                deal_damage(game, card, Target::Obj(creature), power, false);
            }
        }
    }
    Some(())
}
