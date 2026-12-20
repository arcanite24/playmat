//! `FatesealEffect(n)`: look at the top `n` cards of an opponent's library, then put any number of them on the bottom
//! of that library in any order and the rest on top in any order (Mesmeric Sliver, Spin into Myth).

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FatesealEffect", apply).args(&["int"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let n = cx.arg_int(0)?.max(0) as usize;
    let chosen = if target_possible(game, you, &TargetDef::TargetOpponent, Some(src)) {
        choose_target(game, d, you, &TargetDef::TargetOpponent, Some(src), "", false)
    } else {
        None
    };
    if d.stopped() {
        return None;
    }
    let Some(Target::Player(opp)) = chosen.as_ref().and_then(|c| c.first()).copied() else {
        return Some(());
    };
    let cards: Vec<ObjId> = game.player(opp).library.iter().take(n).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: src,
        zcc,
        bare: false,
        cards: cards.clone(),
    });
    let msg = if cards.len() == 1 {
        "Select card to put on the bottom of opponent's library (Fateseal)"
    } else {
        "Select cards to put on the bottom of opponent's library (Fateseal)"
    };
    game.set_card_prompt(msg, &cards);
    let bottom = choose_cards(game, d, you, &cards, &cards, 0, cards.len(), "fateseal");
    game.card_prompt = None;
    let bottom = bottom?;
    let top: Vec<ObjId> = cards.iter().copied().filter(|c| !bottom.contains(c)).collect();
    if !put_on_library(game, d, you, &bottom, false, true) || !put_on_library(game, d, you, &top, true, true) {
        return None;
    }
    Some(())
}
