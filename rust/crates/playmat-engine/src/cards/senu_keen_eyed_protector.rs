//! Senu, Keen-Eyed Protector: "When a legendary creature you control attacks and isn't blocked, if Senu is exiled,
//! put it onto the battlefield attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SenuKeenEyedProtector.SenuKeenEyedProtectorEffect", apply),
    Handler::condition("SourceInExileCondition", source_in_exile),
];

fn source_in_exile(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).zone == Zone::Exile
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    if game.obj(src).zone != Zone::Exile || game.obj(src).zcc != zcc {
        return Some(());
    }
    let defender = game.opponent(you);
    enter_battlefield(game, d, src, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(src).zone == Zone::Battlefield {
        game.obj_mut(src).attacking = Some(defender);
    }
    Some(())
}
