//! Covenant of Minds: "Reveal the top three cards of your library. Target opponent may choose to put those cards into
//! your hand. If they don't, put those cards into your graveyard and draw five cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CovenantOfMinds.CovenantOfMindsEffect", apply)];

/// Reveals the top three cards of the controller's library and lets target opponent choose whether they go to hand,
/// or else to the graveyard and the controller draws five cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let cards: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: cards.iter().copied().map(|c| (c, Zone::Library)).collect(),
        });
        let msg = format!(
            "Put the revealed cards into {}'s hand? If you don't, those cards are put into their graveyard and they will draw five cards.",
            log::player(you)
        );
        if choose_use(game, d, opponent, &msg)? {
            for c in cards {
                game.move_to(c, Zone::Hand);
            }
        } else {
            for c in cards {
                game.move_to(c, Zone::Graveyard);
            }
            draw(game, you, 5);
        }
    } else {
        // Match XMage Java's inverted chooseUse check when the library is empty.
        let msg = format!("{}'s library is empty? Do you want them to draw five cards?", log::player(you));
        if !choose_use(game, d, opponent, &msg)? {
            draw(game, you, 5);
        }
    }
    Some(())
}
