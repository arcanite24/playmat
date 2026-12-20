//! Agadeem Occultist: "{T}: Put target creature card from an opponent's graveyard onto the battlefield under your
//! control if its mana value is less than or equal to the number of Allies you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AgadeemOccultist.AgadeemOccultistEffect", apply)];

/// Put the targeted creature card onto the battlefield under your control if its mana value is at most the number of
/// Allies you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let allies = game
        .battlefield
        .iter()
        .filter(|&&o| {
            let p = game.obj(o);
            !p.phased_out && p.controller == you && game.has_subtype(o, "Ally")
        })
        .count() as i32;
    if game.obj(card).def.mana_value() as i32 <= allies {
        put_onto_battlefield(game, d, card, you);
    }
    Some(())
}
