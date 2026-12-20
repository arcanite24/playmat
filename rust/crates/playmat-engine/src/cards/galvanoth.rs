//! Galvanoth: "At the beginning of your upkeep, you may look at the top card of your library. If it's an instant or
//! sorcery card, you may cast it without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Galvanoth.GalvanothEffect", apply)];

/// Looks at the top card of the controller's library; if it is an instant or sorcery card, offers to cast it without
/// paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    if game.obj(card).def.is(CardType::Instant) || game.obj(card).def.is(CardType::Sorcery) {
        let message = format!("Cast {}?", game.obj(card).def.name);
        if choose_use(game, d, you, &message)? {
            cast_allowed_with(game, d, you, card, true);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
