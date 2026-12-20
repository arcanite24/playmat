//! For the Ancestors: "Choose a creature type. Look at the top six cards of your library. You may reveal any number
//! of cards of the chosen type from among them and put the revealed cards into your hand. Put the rest on the bottom
//! of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForTheAncestors.ForTheAncestorsEffect", apply)];

/// Chooses a creature type, looks at the top six cards, reveals and puts any chosen cards of that type into hand,
/// and puts the rest on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen_type = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!("{} chosen type: {}", log::object(game, cx.source_id()), chosen_type);
        log::inform(game, line);
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    let matching: Vec<ObjId> = top.iter().copied().filter(|c| game.has_subtype(*c, &chosen_type)).collect();
    let to_hand = if !top.is_empty() {
        let rule = item_rule(game, cx.item);
        choose_cards(game, d, you, &top, &matching, 0, usize::MAX, &rule)?
    } else {
        Vec::new()
    };
    if !to_hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: to_hand.iter().copied().map(|c| (c, Zone::Library)).collect(),
        });
        for c in &to_hand {
            if game.obj(*c).zone == Zone::Library {
                game.move_to(*c, Zone::Hand);
            }
        }
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() {
        put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
