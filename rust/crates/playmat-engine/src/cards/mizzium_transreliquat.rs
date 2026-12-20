//! Mizzium Transreliquat: "{3}: Mizzium Transreliquat becomes a copy of target artifact until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MizziumTransreliquat.MizziumTransreliquatCopyEffect", apply)];

/// Makes Mizzium Transreliquat a copy of the targeted artifact until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let copy = game.obj(of).copiable();
    become_copy_until_end_of_turn(game, src, copy);
    Some(())
}
