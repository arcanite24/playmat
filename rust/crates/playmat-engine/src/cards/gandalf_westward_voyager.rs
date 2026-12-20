//! Gandalf, Westward Voyager: "Whenever you cast a spell with mana value 5 or greater, each opponent reveals the top
//! card of their library. If any of those cards shares a card type with that spell, copy that spell, you may choose
//! new targets for the copy, and each opponent draws a card. Otherwise, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GandalfWestwardVoyager.GandalfWestwardVoyagerEffect", apply)];

/// Uses the target pointer directly (including LKI if the spell left the stack), has each opponent reveal the top
/// card of their library, and either copies the spell and has each opponent draw or has you draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spell_id = cx
        .item
        .targets
        .first()
        .and_then(|ts| ts.first())
        .and_then(|t| match t {
            Target::Obj(o) => Some(*o),
            _ => None,
        });
    let original = spell_id.and_then(|id| game.stack.iter().rev().find(|i| i.card == id).cloned());
    let types_spell: Vec<CardType> = match spell_id {
        Some(id) => {
            let o = game.obj(id);
            if o.zone == Zone::Stack {
                o.def.types.clone()
            } else if let Some(lki) = &o.lki_def {
                lki.types.clone()
            } else {
                o.def.types.clone()
            }
        }
        None => Vec::new(),
    };
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let opps = game.opponents_of(you);
    let mut found_card = false;
    for opp in &opps {
        let Some(card) = game.player(*opp).library.first().copied() else {
            continue;
        };
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        let card_types = &game.obj(card).def.types;
        if card_types.iter().any(|t| types_spell.contains(t)) {
            found_card = true;
        }
    }
    if found_card {
        if let Some(orig) = original {
            copy_spell_with(game, d, &orig, you, true, false)?;
        }
        for opp in opps {
            draw(game, opp, 1);
        }
    } else {
        draw(game, you, 1);
    }
    Some(())
}
