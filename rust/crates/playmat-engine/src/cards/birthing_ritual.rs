//! Birthing Ritual: "At the beginning of your end step, if you control a creature, look at the top seven cards of
//! your library. Then you may sacrifice a creature. If you do, you may put a creature card with mana value X or less
//! from among those cards onto the battlefield, where X is 1 plus the sacrificed creature's mana value. Put the rest on
//! the bottom of your library in a random order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("BirthingRitual.BirthingRitualEffect", apply)];

/// Looks at the top seven cards, optionally sacrifices a creature, optionally puts a creature card with mana value
/// at most 1 plus the sacrificed creature's mana value onto the battlefield, and puts the rest on the bottom at random.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(7).copied().collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: cx.source_id(),
            zcc,
            bare: false,
            cards: cards.clone(),
        });
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == you && game.has_type(*p, CardType::Creature))
        .collect();
    let sac_choice = choose_cards(game, d, you, &creatures, &creatures, 0, 1, "sacrifice a creature")?;
    if let Some(&sac) = sac_choice.first() {
        if game.obj(sac).zone == Zone::Battlefield {
            let mv = game.obj(sac).def.mana_value() as i32 + 1;
            sacrifice(game, sac);
            if game.obj(sac).zone != Zone::Battlefield {
                let fitting: Vec<ObjId> = cards
                    .iter()
                    .copied()
                    .filter(|c| game.has_type(*c, CardType::Creature) && game.obj(*c).def.mana_value() as i32 <= mv)
                    .collect();
                let chosen = choose_cards(
                    game,
                    d,
                    you,
                    &cards,
                    &fitting,
                    0,
                    1,
                    &format!("creature card with mana value {mv} or less"),
                )?;
                if let Some(&card) = chosen.first() {
                    if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
                        return None;
                    }
                }
            }
        }
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !put_cards(game, d, you, &rest, PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
