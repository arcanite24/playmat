//! Blinkmoth Urn: "At the beginning of each player's precombat main phase, if Blinkmoth Urn is untapped, that player
//! adds {C} for each artifact they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlinkmothUrn.BlinkmothUrnEffect", apply)];

/// While the source is still on the battlefield (and phased in), the active player adds {C} for each artifact they
/// control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || game.obj(src).phased_out {
        return Some(());
    }
    let Some(active) = game.active else {
        return Some(());
    };
    if game.player(active).lost {
        return Some(());
    }
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| {
            let obj = game.obj(o);
            !obj.phased_out && obj.controller == active && game.has_type(o, CardType::Artifact)
        })
        .count() as u32;
    if count > 0 {
        let snow = game.is_snow(src);
        game.player_mut(active).add_pool_mana(Mana { colorless: count, ..Mana::default() }, snow, false);
    }
    Some(())
}
