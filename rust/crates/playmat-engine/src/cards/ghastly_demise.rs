//! Ghastly Demise: "Destroy target nonblack creature if its toughness is less than or equal to the number of cards in
//! your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GhastlyDemise.GhastlyDemiseEffect", apply)];

/// Destroys the target creature if its toughness is at most the number of cards in your graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    let you = cx.controller();
    if game.obj(perm).zone == Zone::Battlefield
        && game.power_toughness(perm).1 <= game.player(you).graveyard.len() as i32
    {
        destroy(game, perm);
    }
    Some(())
}
