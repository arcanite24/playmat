//! Observed Stasis: "Flash. Enchant creature an opponent controls. When this Aura enters, remove enchanted creature
//! from combat. Then draw a card for each tapped creature its controller controls. Enchanted creature loses all
//! abilities and can't attack or block."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ObservedStasis.ObservedStasisEffect", apply)];

/// Removes the enchanted creature from combat if it is still on the battlefield, then draws a card for each tapped
/// creature its controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let attached = game.attached(src).or_else(|| game.obj(src).lki_attached_to.map(|(a, _)| a));
    let Some(perm) = attached else { return Some(()) };
    let on_bf = game.obj(perm).zone == Zone::Battlefield;
    if on_bf {
        remove_from_combat(game, perm);
    }
    let perm_controller = game.obj(perm).controller;
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| {
            let o = game.obj(p);
            !o.phased_out && o.controller == perm_controller && game.has_type(p, CardType::Creature) && o.tapped
        })
        .count();
    if count > 0 {
        let you = cx.controller();
        if !game.player(you).lost {
            draw(game, you, count);
        }
    }
    Some(())
}
