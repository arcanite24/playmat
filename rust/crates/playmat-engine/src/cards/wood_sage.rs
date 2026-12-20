//! Wood Sage: "{T}: Choose a creature card name. Reveal the top four cards of your library and put all of them
//! with that name into your hand. Put the rest into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WoodSage.WoodSageEffect", apply)];

/// Prompts for a creature card name, reveals the top four cards of the controller's library, puts all creature
/// cards with that name into hand, and puts the rest into the graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature card name".into(), choices: Vec::new() };
    let card_name = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let cards: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = cards.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: shown,
        });
    }
    for card in cards {
        let matches = !card_name.is_empty()
            && game.has_type(card, CardType::Creature)
            && game.obj(card).def.name.eq_ignore_ascii_case(&card_name);
        if matches {
            game.move_to(card, Zone::Hand);
        } else {
            game.move_to(card, Zone::Graveyard);
        }
    }
    Some(())
}
