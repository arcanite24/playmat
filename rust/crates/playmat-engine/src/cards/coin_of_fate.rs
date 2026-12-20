//! Coin of Fate: "{3}{W}, {T}, Exile two creature cards from your graveyard, Sacrifice this artifact: An opponent
//! chooses one of the exiled cards. You put that card on the bottom of your library and return the other to the
//! battlefield tapped. You become the monarch."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CoinOfFate.CoinOfFateEffect", apply)];

/// An opponent chooses one of the cards exiled as the cost to go on the bottom of your library; the other returns to
/// the battlefield tapped under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = cx
        .item
        .cost_exiled
        .iter()
        .copied()
        .filter(|&c| game.obj(c).zone == Zone::Exile)
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let opponents: Vec<Seat> = (0..game.seats())
        .map(|i| (you + i) % game.seats())
        .filter(|&s| s != you && !game.player(s).lost)
        .collect();
    let opp = match opponents.len() {
        0 => return Some(()),
        1 => opponents[0],
        _ => {
            let rule = item_rule(game, cx.item);
            match choose_target(
                game,
                d,
                you,
                &crate::card::TargetDef::TargetOpponent,
                Some(cx.source_id()),
                &rule,
                false,
            )?
            .first()
            .copied()
            {
                Some(Target::Player(p)) => p,
                _ => return Some(()),
            }
        }
    };
    let creatures: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature))
        .collect();
    if !creatures.is_empty() {
        let chosen = choose_cards(
            game,
            d,
            opp,
            &cards,
            &creatures,
            1,
            1,
            "card to put on the bottom of opponent's library, the other is put onto the battlefield tapped",
        )?;
        if let Some(&to_bottom) = chosen.first() {
            to_library(game, to_bottom, false);
            cards.retain(|&c| c != to_bottom);
        }
    }
    if let Some(&to_bf) = cards.first() {
        if !put_cards(game, d, you, &[to_bf], crate::card::PutCards::BattlefieldTapped) {
            return None;
        }
    }
    Some(())
}
