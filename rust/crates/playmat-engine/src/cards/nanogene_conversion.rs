//! Nanogene Conversion: "Choose target creature you control. Each other creature becomes a copy of that creature
//! until end of turn, except it isn't legendary."

use super::*;
use std::sync::Arc;

pub const HANDLERS: &[Handler] = &[Handler::effect("NanogeneConversion.NanogeneConversionEffect", apply)];

/// Makes each other active creature on the battlefield become a copy of the targeted creature until end of turn,
/// except it isn't legendary.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    let mut copy = (*game.obj(of).copiable()).clone();
    copy.supertypes.retain(|s| s != "LEGENDARY");
    let copy = Arc::new(copy);
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != of && !game.obj(o).phased_out && game.has_type(o, CardType::Creature))
        .collect();
    for o in others {
        become_copy_until_end_of_turn(game, o, copy.clone());
    }
    Some(())
}
