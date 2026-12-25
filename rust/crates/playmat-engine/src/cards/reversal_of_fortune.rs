//! Reversal of Fortune: "Target opponent reveals their hand. You may copy an instant or sorcery card in it. If you
//! do, you may cast the copy without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReversalOfFortune.ReversalOfFortuneEffect", apply)];

/// Reveals the targeted opponent's hand, optionally lets the controller copy an instant or sorcery card in it,
/// and optionally lets the controller cast the copy without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let revealed: Vec<ObjId> = game.player(opponent).hand.clone();
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: revealed.iter().map(|c| (*c, Zone::Hand)).collect(),
    });
    if revealed.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = revealed
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Instant) || game.has_type(*c, CardType::Sorcery))
        .collect();
    let chosen = choose_cards(game, d, you, &revealed, &possible, 0, 1, "")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if !revealed.contains(&card) {
        return Some(());
    }
    let copy_def = game.obj(card).copiable();
    let copy = game.create_obj(copy_def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if choose_use(game, d, you, "Cast the copied card without paying mana cost?")? {
        cast_free_face(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    if game.obj(copy).zone == Zone::Exile {
        Arc::make_mut(&mut game.exile).retain(|&id| id != copy);
        game.obj_mut(copy).zone = Zone::Outside;
    }
    Some(())
}
