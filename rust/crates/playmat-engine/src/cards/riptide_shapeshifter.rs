//! Riptide Shapeshifter: "{2}{U}{U}, Sacrifice Riptide Shapeshifter: Choose a creature type. Reveal cards from the
//! top of your library until you reveal a creature card of that type. Put that card onto the battlefield and shuffle
//! the rest into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiptideShapeshifter.RiptideShapeshifterEffect", apply)];

/// Chooses a creature type, reveals cards from the top of the library until finding a creature card of that type,
/// puts that card onto the battlefield, reveals the preceding cards, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let library: Vec<ObjId> = game.player(you).library.clone();
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut found: Option<ObjId> = None;
    for card in library {
        if game.has_type(card, CardType::Creature) && game.has_subtype(card, &chosen) {
            found = Some(card);
            break;
        }
        revealed.push(card);
    }
    if let Some(card) = found {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: revealed.iter().map(|c| (*c, Zone::Library)).collect(),
        });
        for c in revealed {
            if game.obj(c).zone == Zone::Library {
                to_library(game, c, true);
            }
        }
    }
    let mut lib = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
