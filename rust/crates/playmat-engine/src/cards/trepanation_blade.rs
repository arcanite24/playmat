//! Trepanation Blade: "Whenever equipped creature attacks, defending player reveals cards from the top of their
//! library until they reveal a land card. The creature gets +1/+0 until end of turn for each card revealed this way.
//! That player puts the revealed cards into their graveyard."

use super::*;
use crate::state::{Boost, Revealed};

pub const HANDLERS: &[Handler] = &[Handler::effect("TrepanationBlade.TrepanationBladeDiscardEffect", apply)];

/// Reveals from the defending player's library until a land card is revealed, moves them to the graveyard, and boosts
/// the equipped creature by +1/+0 per revealed card until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((creature, creature_zcc)) = game.obj(src).attached_to else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield || game.obj(creature).zcc != creature_zcc {
        return Some(());
    }
    if game.obj(creature).attacking_pw.is_some() {
        return Some(());
    }
    let Some(defender) = game.obj(creature).attacking else {
        return Some(());
    };
    let mut revealed = Vec::new();
    for card in game.player(defender).library.iter().copied() {
        revealed.push(card);
        if game.has_type(card, CardType::Land) {
            break;
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(Revealed {
            source: src,
            zcc,
            paren: false,
            cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
        });
        for &c in &revealed {
            game.move_to(c, Zone::Graveyard);
        }
        let creature_zcc = game.obj(creature).zcc;
        Arc::make_mut(&mut game.boosts).push(Boost {
            target: creature,
            zcc: creature_zcc,
            power: revealed.len() as i32,
            toughness: 0,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: true,
            switch: false,
        });
    }
    Some(())
}
