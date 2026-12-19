//! Genesis Storm: "Reveal cards from the top of your library until you reveal a nonland permanent card. You may put
//! that card onto the battlefield. Then put all cards revealed this way that weren't put onto the battlefield on the
//! bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GenesisStorm.GenesisStormEffect", apply)];

/// Reveals cards from the top of the controller's library until a nonland permanent card is revealed, optionally puts
/// that card onto the battlefield, and puts the rest on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut to_reveal = Vec::new();
    let mut found = None;
    for c in game.player(you).library.clone() {
        to_reveal.push(c);
        let def = &game.obj(c).def;
        if def.is_permanent_card() && !def.is(CardType::Land) {
            found = Some(c);
            break;
        }
    }
    if !to_reveal.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: to_reveal.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    if let Some(card) = found {
        let message = format!("Put {} onto the battlefield?", game.obj(card).def.name);
        if choose_use(game, d, you, &message)? {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
            to_reveal.retain(|&x| x != card);
        }
    }
    if !put_on_library(game, d, you, &to_reveal, false, false) {
        return None;
    }
    Some(())
}
