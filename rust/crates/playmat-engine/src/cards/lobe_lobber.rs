//! Lobe Lobber: "Equipped creature has '{T}: This creature deals 1 damage to target player or planeswalker. Roll a
//! six-sided die. On a 5 or higher, untap it.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LobeLobber.LobeLobberEffect", apply)];

/// Rolls a d6; on a 5 or higher, untaps the source permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let roll = roll_die(game, cx.controller(), 6, cx.source_id());
    if roll >= 5 && cx.source_on_battlefield(game) {
        untap_permanent(game, cx.source_id());
    }
    Some(())
}
