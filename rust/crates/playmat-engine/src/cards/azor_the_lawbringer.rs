//! Azor, the Lawbringer: "When Azor, the Lawbringer enters the battlefield, each opponent can't cast instant or
//! sorcery spells during that player's next turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AzorTheLawbringer.AzorTheLawbringerEntersBattlefieldEffect", apply)];

/// For each living opponent, forbid instant and sorcery spells during that player's next turn (same pattern as
/// Sphinx's Decree: the turn after this one when it is not theirs, or after their current turn otherwise).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for p in 0..game.seats() {
        if p == cx.controller() || game.player(p).lost {
            continue;
        }
        let next = if game.active == Some(p) { game.turn + game.seats() as u32 } else { game.turn + 1 };
        game.player_mut(p).no_instants_sorceries_turn = Some(next);
    }
    Some(())
}
