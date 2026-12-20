//! LookAtTopCardOfLibraryAnyTimeEffect: "you may look at the top card of your library any time" (views only).
//! Handles the `Duration.EndOfTurn` overload (The Belligerent) not matched directly by `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LookAtTopCardOfLibraryAnyTimeEffect", apply)
        .args(&["one_of:Duration.EndOfTurn|Duration.WhileOnBattlefield"]),
];

fn apply(_: &mut Game, _: &mut dyn Decider, _: &EffectCx) -> Option<()> {
    Some(())
}
