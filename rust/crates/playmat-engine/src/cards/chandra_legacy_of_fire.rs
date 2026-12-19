//! Chandra, Legacy of Fire: "+1: Add {R} for each planeswalker you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChandraLegacyOfFire.ChandraLegacyOfFireManaEffect", apply)];

/// Adds {R} to the controller's mana pool for each planeswalker they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == you
                && game.has_type(id, CardType::Planeswalker)
        })
        .count() as u32;
    if count > 0 {
        let snow = game.is_snow(cx.source_id());
        let mana = Mana::of(Color::R, count);
        game.player_mut(you).add_pool_mana(mana, snow, false);
    }
    Some(())
}
