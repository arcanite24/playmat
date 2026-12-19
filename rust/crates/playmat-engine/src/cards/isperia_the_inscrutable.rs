//! Isperia the Inscrutable: "Flying. Whenever Isperia the Inscrutable deals combat damage to a player, name a card.
//! That player reveals their hand. If they reveal the named card, search your library for a creature card with flying,
//! reveal it, put it into your hand, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("IsperiaTheInscrutable.IsperiaTheInscrutableEffect", apply)];

/// Reveals the target player's hand; if a card with the chosen name is revealed, searches the controller's library for
/// a creature card with flying, reveals it, puts it into their hand, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let name = game
        .obj(src)
        .chosen_name
        .clone()
        .or_else(|| game.names_chosen.iter().rev().find(|(s, _)| *s == src).map(|(_, n)| n.clone()));
    let Some(name) = name else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    let zcc = game.obj(src).zcc;
    if !hand.is_empty() {
        let shown: Vec<(ObjId, Zone)> = hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    if name.is_empty() || !hand.iter().any(|&c| game.obj(c).name() == name) {
        return Some(());
    }
    let you = cx.controller();
    let filter = Filter(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Ability { a: Box::new(AbilityDef::FlyingAbility) },
    ]);
    let found = search_library(game, d, you, &filter, 1, 1, src)?;
    if let Some(&card) = found.first() {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        game.move_to(card, Zone::Hand);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
