//! Lantern of Revealing: "{4}, {T}: Look at the top card of your library. If it's a land card, you may put it onto
//! the battlefield tapped. If you don't put the card onto the battlefield, you may put it on the bottom of your
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LanternOfRevealing.LanternOfRevealingEffect", apply)];

/// Looks at the top card of the controller's library, optionally puts it onto the battlefield tapped if it's a land,
/// and if it's still in the library optionally puts it on the bottom.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else { return Some(()) };
    let zcc = game.obj(cx.source_id()).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: cx.source_id(),
        zcc,
        bare: false,
        cards: vec![card],
    });
    let name = game.obj(card).def.name.clone();
    if game.has_type(card, CardType::Land)
        && choose_use(game, d, you, &format!("Put {name} onto the battlefield tapped?"))?
        && !put_cards(game, d, you, &[card], crate::card::PutCards::BattlefieldTapped)
    {
        return None;
    }
    if game.obj(card).zone == Zone::Library
        && choose_use(game, d, you, &format!("Put {name} on the bottom of your library?"))?
    {
        to_library(game, card, false);
    }
    Some(())
}
