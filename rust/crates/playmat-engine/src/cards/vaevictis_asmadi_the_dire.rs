//! Vaevictis Asmadi, the Dire: "Flying. Whenever Vaevictis Asmadi, the Dire attacks, for each player, choose target
//! permanent that player controls. Those players sacrifice those permanents. Each player who sacrificed a permanent
//! this way reveals the top card of their library, then puts it onto the battlefield if it's a permanent card."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("VaevictisAsmadiTheDire.VaevictisAsmadiTheDireEffect", apply)];

/// Sacrifices each targeted permanent, then has each player who sacrificed one reveal the top card of their library
/// and put it onto the battlefield if it is a permanent card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> =
        cx.legal.iter().flatten().filter_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }).collect();
    let mut players_to_flip: Vec<Seat> = Vec::new();
    for perm in perms {
        if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).phased_out {
            continue;
        }
        let ctrl = game.obj(perm).controller;
        sacrifice(game, perm);
        if game.obj(perm).zone != Zone::Battlefield {
            players_to_flip.push(ctrl);
        }
    }
    for player in players_to_flip {
        let Some(&card) = game.player(player).library.first() else {
            continue;
        };
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        let is_perm = {
            let def = &game.obj(card).def;
            def.is(CardType::Artifact)
                || def.is(CardType::Battle)
                || def.is(CardType::Creature)
                || def.is(CardType::Enchantment)
                || def.is(CardType::Land)
                || def.is(CardType::Planeswalker)
        };
        if is_perm && !put_cards(game, d, player, &[card], PutCards::Battlefield) {
            return None;
        }
    }
    Some(())
}
