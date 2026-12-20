//! Divining Witch: "{1}{B}, {T}, Discard a card: Choose a card name. Exile the top six cards of your library, then reveal cards from the top of your library until you reveal a card with the chosen name. Put that card into your hand and exile all other cards revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiviningWitch.DiviningWitchEffect", apply)];

fn same_name(obj_name: &str, target: &str) -> bool {
    if obj_name.eq_ignore_ascii_case(target) {
        return true;
    }
    obj_name.split(" // ").any(|part| part.eq_ignore_ascii_case(target))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let q = Query::Choice { message: "Card name".into(), choices: Vec::new() };
    let card_name = loop {
        match ask(game, d, controller, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let top_six: Vec<ObjId> = game.player(controller).library.iter().take(6).copied().collect();
    for c in top_six {
        game.move_to(c, Zone::Exile);
    }
    let remaining: Vec<ObjId> = game.player(controller).library.clone();
    let mut revealed = Vec::new();
    let mut card_to_hand = None;
    for c in remaining {
        revealed.push(c);
        if !card_name.is_empty() && same_name(game.obj(c).name(), &card_name) {
            card_to_hand = Some(c);
            break;
        }
    }
    if let Some(c) = card_to_hand {
        game.move_to(c, Zone::Hand);
    }
    if !revealed.is_empty() {
        let cards = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards,
        });
    }
    for c in revealed {
        if Some(c) != card_to_hand {
            game.move_to(c, Zone::Exile);
        }
    }
    Some(())
}
