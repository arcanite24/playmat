//! Crabomination: "When this creature enters, target opponent exiles the top card of their library, a card at random
//! from their graveyard, and a card at random from their hand. You may cast a spell from among cards exiled this way
//! without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Crabomination.CrabominationEffect", apply)];

/// Picks one card at random from `pool`, matching `RandomUtil.randomFromCollection` (no RNG draw for length 1).
fn pick_random(game: &mut Game, pool: &[ObjId]) -> Option<ObjId> {
    match pool.len() {
        0 => None,
        1 => Some(pool[0]),
        n => {
            let i = game.rng.next_int_bound(n as i32) as usize;
            Some(pool[i])
        }
    }
}

/// Exiles the top card of target opponent's library, a random card from their graveyard, and a random card from their
/// hand, then lets the controller cast one nonland card from among them without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    if game.player(opponent).lost {
        return Some(());
    }
    let mut cards = Vec::new();
    if let Some(c) = game.player(opponent).library.first().copied() {
        cards.push(c);
    }
    let gy = game.player(opponent).graveyard.clone();
    if let Some(c) = pick_random(game, &gy) {
        cards.push(c);
    }
    let hand = game.player(opponent).hand.clone();
    if let Some(c) = pick_random(game, &hand) {
        cards.push(c);
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    let options: Vec<ObjId> = cards
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Exile && !game.obj(c).is(CardType::Land))
        .collect();
    let card = match options.len() {
        0 => return Some(()),
        1 => options[0],
        _ => {
            let rule = item_rule(game, cx.item);
            let Some(&c) = choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first() else {
                return Some(());
            };
            c
        }
    };
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if choose_use(game, d, you, &message)? {
        cast_free(game, d, you, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
