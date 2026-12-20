//! Harmony of Nature: "Tap any number of untapped creatures you control. You gain 4 life for each creature tapped
//! this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HarmonyOfNature.HarmonyOfNatureEffect", apply)];

/// Chooses any number of untapped permanents you control, taps them, and gains 4 life for each tapped this way.
/// Matches XMage's HarmonyOfNature.filter, which omits CardType.CREATURE and accepts any untapped permanent you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let o = game.obj(*id);
            !o.phased_out && o.controller == controller && !o.tapped
        })
        .collect();
    let chosen = choose_cards_rounds(game, d, controller, &possible, 0, usize::MAX)?;
    if chosen.is_empty() {
        return Some(());
    }
    let mut tapped_amount = 0;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield && !game.obj(id).tapped {
            tap(game, id);
            tapped_amount += 1;
        }
    }
    if tapped_amount > 0 {
        gain_life(game, controller, tapped_amount * 4);
    }
    Some(())
}
