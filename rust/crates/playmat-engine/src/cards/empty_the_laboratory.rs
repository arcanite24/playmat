//! Empty the Laboratory: "Sacrifice X Zombies, then reveal cards from the top of your library until you reveal a
//! number of Zombie creature cards equal to the number of Zombies sacrificed this way. Put those cards onto the
//! battlefield and the rest on the bottom of your library in a random order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmptyTheLaboratory.EmptyTheLaboratoryEffect", apply)];

/// Sacrifices X Zombies you control, reveals from the top of your library until that many Zombie creature cards are
/// revealed, puts them onto the battlefield, and puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    let zombies: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_subtype(p, "Zombie"))
        .collect();
    let to_sac = x.min(zombies.len());
    if to_sac < 1 {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &zombies, &zombies, to_sac, to_sac, "Zombie to sacrifice")?;
    let mut sacrificed = 0usize;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield {
            sacrifice(game, p);
            if game.obj(p).zone != Zone::Battlefield {
                sacrificed += 1;
            }
        }
    }
    if sacrificed == 0 {
        return Some(());
    }
    let mut revealed = Vec::new();
    let mut zombie_cards = Vec::new();
    let library = game.player(you).library.clone();
    for card in library {
        revealed.push(card);
        if game.has_type(card, CardType::Creature) && game.has_subtype(card, "Zombie") {
            zombie_cards.push(card);
        }
        if zombie_cards.len() >= sacrificed {
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: revealed.iter().copied().map(|c| (c, Zone::Library)).collect(),
        });
    }
    if !zombie_cards.is_empty() && !put_cards(game, d, you, &zombie_cards, PutCards::Battlefield) {
        return None;
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
