//! Denied!: "Choose a card name, then target spell's controller reveals their hand. If a card with the chosen name is revealed this way, counter that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Denied.DeniedEffect", apply)];

fn same_name(obj_name: &str, target: &str) -> bool {
    if obj_name.eq_ignore_ascii_case(target) {
        return true;
    }
    obj_name.split(" // ").any(|part| part.eq_ignore_ascii_case(target))
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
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
    let target_controller = game.obj(spell).controller;
    let hand: Vec<ObjId> = game.player(target_controller).hand.clone();
    let zcc = game.obj(src).zcc;
    if !hand.is_empty() {
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: true,
            cards,
        });
    }
    let found = hand.iter().any(|&c| same_name(game.obj(c).name(), &card_name));
    if found && !cant_be_countered(game, spell) {
        note_countered(game, spell, src, cx.controller());
        Arc::make_mut(&mut game.stack)
            .retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
