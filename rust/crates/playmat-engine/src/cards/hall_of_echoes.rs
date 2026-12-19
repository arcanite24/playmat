//! Hall of Echoes: "{T}: Add {C}. {5}: This land becomes a copy of target creature you control until end of turn.
//! The \"legend rule\" doesn't apply to permanents you control this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HallOfEchoes.HallOfEchoesCopyEffect", apply)];

/// Makes Hall of Echoes a copy of target creature you control until end of turn.
fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let copy = game.obj(of).copiable();
    become_copy_until_end_of_turn(game, src, copy);
    Some(())
}
