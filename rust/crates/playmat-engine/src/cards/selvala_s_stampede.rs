//! Selvala's Stampede: "Council's dilemma -- Starting with you, each player votes for wild or free. Reveal cards from
//! the top of your library until you reveal a creature card for each wild vote. Put those creature cards onto the
//! battlefield, then shuffle the rest into your library. You may put a permanent card from your hand onto the
//! battlefield for each free vote."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SelvalasStampede.SelvalasStampedeEffect", apply)];

/// Runs the wild/free vote starting with you, puts revealed creature cards onto the battlefield for each wild vote
/// then shuffles, and lets you put up to one permanent card from hand onto the battlefield per free vote.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut wild_count = 0usize;
    let mut free_count = 0usize;
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let vote_wild = choose_use(
            game,
            d,
            p,
            "Vote for wild (from library to battlefield) or free (from hand to battlefield)?",
        )?;
        if vote_wild {
            wild_count += 1;
            log::inform(game, format!("{} voted for Wild (from library to battlefield)", log::player(p)));
        } else {
            free_count += 1;
            log::inform(game, format!("{} voted for Free (from hand to battlefield)", log::player(p)));
        }
    }

    let mut to_reveal = Vec::new();
    let mut creature_cards = Vec::new();
    let lib = game.player(you).library.clone();
    for c in lib {
        if creature_cards.len() >= wild_count {
            break;
        }
        if game.has_type(c, CardType::Creature) {
            creature_cards.push(c);
        }
        to_reveal.push(c);
    }
    if !to_reveal.is_empty() {
        let cards = to_reveal.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    for c in creature_cards {
        if game.obj(c).zone == Zone::Library {
            enter_battlefield(game, d, c, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;

    if free_count > 0 {
        let hand = game.player(you).hand.clone();
        if !hand.is_empty() {
            let permanents: Vec<ObjId> = hand
                .iter()
                .copied()
                .filter(|&c| {
                    let def = &game.obj(c).def;
                    def.is(CardType::Artifact)
                        || def.is(CardType::Battle)
                        || def.is(CardType::Creature)
                        || def.is(CardType::Enchantment)
                        || def.is(CardType::Land)
                        || def.is(CardType::Planeswalker)
                })
                .collect();
            let chosen = choose_cards(game, d, you, &hand, &permanents, 0, free_count, "")?;
            for c in chosen {
                if game.obj(c).zone == Zone::Hand {
                    enter_battlefield(game, d, c, you, false);
                    if d.stopped() {
                        return None;
                    }
                }
            }
        }
    }
    Some(())
}
