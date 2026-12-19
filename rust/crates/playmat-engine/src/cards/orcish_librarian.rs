//! Orcish Librarian: "{R}, {T}: Look at the top eight cards of your library. Exile four of them at random, then put
//! the rest on top of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OrcishLibrarian.OrcishLibrarianEffect", apply)];

/// Looks at the top eight cards of your library, exiles four of them at random, then puts the rest on top in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(8).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut exiled = Vec::new();
    for _ in 0..4 {
        if cards.is_empty() {
            break;
        }
        let idx = if cards.len() > 1 { game.rng.next_int_bound(cards.len() as i32) as usize } else { 0 };
        exiled.push(cards.remove(idx));
    }
    for c in exiled {
        game.move_to(c, Zone::Exile);
    }
    if !cards.is_empty() {
        let zcc = game.obj(src).zcc;
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: src,
            zcc,
            bare: false,
            cards: cards.clone(),
        });
        if !put_cards(game, d, you, &cards, crate::card::PutCards::TopAny) {
            return None;
        }
    }
    Some(())
}
