//! Sword of the Meek: "Equipped creature gets +1/+2. Equip {2}. Whenever a 1/1 creature you control enters, you
//! may return Sword of the Meek from your graveyard to the battlefield, then attach it to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SwordOfTheMeek.SwordOfTheMeekEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Graveyard || game.obj(src).zcc != cx.source.1 {
        return Some(());
    }
    let you = cx.controller();
    put_onto_battlefield(game, d, src, you);
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    if let Some(creature) = cx.obj(0) {
        if game.obj(creature).zone == Zone::Battlefield {
            let zcc = game.obj(creature).zcc;
            game.attach_to(src, creature, zcc);
        }
    }
    Some(())
}
