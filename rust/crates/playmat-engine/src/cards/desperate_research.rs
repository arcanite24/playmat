//! Desperate Research: "Choose a card name other than a basic land card name. Reveal the top seven cards of your library and put all of them with that name into your hand. Exile the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DesperateResearch.DesperateResearchEffect", apply)];

fn same_name(obj_name: &str, target: &str) -> bool {
    if obj_name.eq_ignore_ascii_case(target) {
        return true;
    }
    obj_name.split(" // ").any(|part| part.eq_ignore_ascii_case(target))
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let card_name = game
        .names_chosen
        .iter()
        .rev()
        .find(|(o, _)| *o == src)
        .map(|(_, n)| n.clone())
        .or_else(|| game.obj(src).chosen_name.clone());
    let Some(card_name) = card_name else {
        return Some(());
    };
    let top: Vec<ObjId> = game.player(controller).library.iter().take(7).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    let cards = top.iter().map(|&c| (c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards,
    });
    let mut to_hand = Vec::new();
    let mut to_exile = Vec::new();
    for c in top {
        if same_name(game.obj(c).name(), &card_name) {
            to_hand.push(c);
        } else {
            to_exile.push(c);
        }
    }
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    for c in to_exile {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}
