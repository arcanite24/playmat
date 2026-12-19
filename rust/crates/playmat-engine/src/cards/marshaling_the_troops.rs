//! Marshaling the Troops: "Tap any number of untapped creatures you control. You gain 4 life for each creature
//! tapped this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MarshalingTheTroops.MarshalingTheTroopsEffect", apply)];

/// Chooses any number of untapped permanents you control, taps them, and gains 4 life for each one tapped.
/// Matches XMage's exact filter (`MarshalingTheTroops.filter` omits `CardType.CREATURE`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && !o.tapped
        })
        .collect();
    let chosen = choose_cards(game, d, you, &pool, &pool, 0, usize::MAX, "untapped creatures you control")?;
    if chosen.is_empty() {
        return Some(());
    }
    let mut tapped = 0i32;
    for id in chosen {
        let o = game.obj(id);
        if o.zone == Zone::Battlefield && !o.tapped {
            tap(game, id);
            tapped += 1;
        }
    }
    if tapped > 0 {
        gain_life(game, you, tapped * 4);
    }
    Some(())
}
