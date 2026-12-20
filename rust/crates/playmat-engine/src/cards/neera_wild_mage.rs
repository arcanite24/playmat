//! Neera, Wild Mage: "Whenever you cast a spell, you may put it on the bottom of its owner's library. If you do,
//! reveal cards from the top of your library until you reveal a nonland card. You may cast that card without paying
//! its mana cost. Then put the rest on the bottom of your library in a random order. This ability triggers only once
//! each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NeeraWildMage.NeeraWildMageEffect", apply)];

/// Puts the cast spell on the bottom of its owner's library; if successful, reveals cards from the top of the
/// controller's library until a nonland card, offers to cast it for free, and puts the remaining revealed cards on
/// the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spell = cx
        .item
        .cast_spell
        .or_else(|| cx.item.targets.iter().flatten().find_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }));
    let Some(spell) = spell else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    to_library(game, spell, false);
    if game.obj(spell).zone != Zone::Library {
        return Some(());
    }
    if game.player(you).library.is_empty() {
        return Some(());
    }
    let mut to_reveal = Vec::new();
    let mut eligible = None;
    for &c in &game.player(you).library {
        to_reveal.push(c);
        if !game.has_type(c, CardType::Land) {
            eligible = Some(c);
            break;
        }
    }
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: to_reveal.iter().map(|&c| (c, Zone::Library)).collect(),
    });
    if let Some(card) = eligible {
        let message = format!("Cast {} without paying its mana cost?", log::object(game, card));
        if choose_use(game, d, you, &message)? {
            let cast = cast_free(game, d, you, card);
            if d.stopped() {
                return None;
            }
            if cast {
                to_reveal.retain(|&c| c != card);
            }
        }
    }
    if !to_reveal.is_empty() && !put_on_library(game, d, you, &to_reveal, false, false) {
        return None;
    }
    Some(())
}
