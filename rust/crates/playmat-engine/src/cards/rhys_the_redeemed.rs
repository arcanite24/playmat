//! Rhys the Redeemed: "{4}{G/W}{G/W}, {T}: For each creature token you control, create a token that's a copy of that
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RhysTheRedeemed.RhysTheRedeemedEffect", apply)];

/// Creates a token copy of each creature token the controller currently controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).token && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    for perm in tokens {
        token_copy_with(game, d, perm, you, None, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
