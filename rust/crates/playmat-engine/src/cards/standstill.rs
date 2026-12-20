//! Standstill: "When a player casts a spell, sacrifice Standstill. If you do, each of that player's opponents draws
//! three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Standstill.StandstillEffect", apply)];

/// Sacrifices Standstill; if it was sacrificed, each opponent of the player who cast the triggering spell draws
/// three cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    sacrifice(game, src);
    let sacrificed = game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != cx.source.1;
    if sacrificed {
        if let Some(caster) = cx.player(0) {
            for opp in game.opponents_of(caster) {
                draw(game, opp, 3);
            }
        }
    }
    Some(())
}
