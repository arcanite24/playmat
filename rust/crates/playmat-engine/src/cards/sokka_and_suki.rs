//! Sokka and Suki: "Whenever Sokka and Suki or another Ally you control enters, attach up to one
//! target Equipment you control to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SokkaAndSuki.SokkaAndSukiEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.item.entering else { return Some(()) };
    let Some(equipment) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield || game.obj(equipment).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(creature).zcc;
    game.attach_to(equipment, creature, zcc);
    Some(())
}
