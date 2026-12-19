//! The Ur-Sphinx: "Whenever one or more Sphinxes you control attack, each player mills that many cards. For each
//! player, you may cast a card that player milled this way without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheUrSphinx.TheUrSphinxEffect", apply)];

/// Counts attacking Sphinxes controlled by the ability's controller, makes each living player in range order mill
/// that many cards, then lets the controller cast up to one milled card from each player's graveyard for free.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let amount = game
        .battlefield
        .iter()
        .filter(|&&o| {
            let obj = game.obj(o);
            obj.controller == you
                && game.has_type(o, CardType::Creature)
                && game.has_subtype(o, "Sphinx")
                && (obj.attacking.is_some() || obj.attacking_pw.is_some())
        })
        .count();
    if amount < 1 {
        return Some(());
    }
    let mut milled_per_player: Vec<Vec<ObjId>> = Vec::new();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let top: Vec<ObjId> = game.player(p).library.iter().take(amount).copied().collect();
        note(game, EventKind::Milled, Some(p), None, None, top.len() as i32);
        for &c in &top {
            game.move_to(c, Zone::Graveyard);
        }
        milled_per_player.push(top);
    }
    let any_card = Filter(Vec::new());
    for cards in milled_per_player {
        let in_gy: Vec<ObjId> = cards
            .into_iter()
            .filter(|&c| game.obj(c).zone == Zone::Graveyard && !game.obj(c).token)
            .collect();
        if !in_gy.is_empty() && !cast_one_for_free_from(game, d, you, src, &any_card, &in_gy) {
            return None;
        }
    }
    Some(())
}
