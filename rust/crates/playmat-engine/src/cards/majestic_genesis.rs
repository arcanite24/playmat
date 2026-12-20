//! Majestic Genesis: "Reveal the top X cards of your library, where X is the greatest mana value of a commander you
//! own on the battlefield or in the command zone. You may put any number of permanent cards from among them onto the
//! battlefield. Put the rest on the bottom of your library in a random order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("MajesticGenesis.MajesticGenesisEffect", apply)];

/// Greatest mana value of a commander owned by `you` on the battlefield or in the command zone.
fn greatest_commander_mv(game: &Game, you: Seat) -> usize {
    game.battlefield
        .iter()
        .chain(game.command.iter())
        .copied()
        .filter(|&c| game.obj(c).is_commander && game.obj(c).owner == you)
        .map(|c| game.obj(c).def.mana_value() as usize)
        .max()
        .unwrap_or(0)
}

/// Reveals the top X cards, lets you put any number of permanent cards among them onto the battlefield, and puts the
/// rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = greatest_commander_mv(game, you);
    if x < 1 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x).copied().collect();
    if !cards.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        let shown: Vec<(ObjId, Zone)> = cards.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    let matching: Vec<ObjId> = cards.iter().copied().filter(|&c| game.obj(c).def.is_permanent_card()).collect();
    let chosen = if cards.is_empty() {
        Vec::new()
    } else {
        let rule = item_rule(game, cx.item);
        choose_cards(game, d, you, &cards, &matching, 0, usize::MAX, &rule)?
    };
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, PutCards::Battlefield) {
        return None;
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
