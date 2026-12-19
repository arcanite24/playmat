//! Tempt with Immortality: "Tempting offer - Return a creature card from your graveyard to the battlefield. Each
//! opponent may return a creature card from their graveyard to the battlefield. For each opponent who does, return a
//! creature card from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemptWithImmortality.TemptWithImmortalityEffect", apply)];

/// Resolves the tempting offer: controller returns a creature card from their graveyard, each opponent may do the
/// same, and for each opponent who does, the controller returns another creature card from their graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    return_creature_from_gy(game, d, you)?;
    let mut opponents_returned = 0;
    for k in 1..game.seats() {
        let opp = (you + k) % game.seats();
        if game.player(opp).lost {
            continue;
        }
        let opp_creatures = creature_cards_in_gy(game, opp);
        if opp_creatures.is_empty() {
            continue;
        }
        if choose_use(game, d, opp, "Return a creature card from your graveyard to the battlefield?")? {
            let chosen =
                choose_cards(game, d, opp, &opp_creatures, &opp_creatures, 1, 1, "creature card in your graveyard")?;
            if let Some(&card) = chosen.first() {
                if game.obj(card).zone == Zone::Graveyard {
                    opponents_returned += 1;
                    put_onto_battlefield(game, d, card, opp);
                    if d.stopped() {
                        return None;
                    }
                }
            }
        }
    }
    for _ in 0..opponents_returned {
        return_creature_from_gy(game, d, you)?;
    }
    Some(())
}

/// Returns all creature cards currently in `seat`'s graveyard.
fn creature_cards_in_gy(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.player(seat).graveyard.iter().copied().filter(|&c| game.obj(c).is(CardType::Creature)).collect()
}

/// Prompts `seat` to return one creature card from their graveyard to the battlefield if any exist.
fn return_creature_from_gy(game: &mut Game, d: &mut dyn Decider, seat: Seat) -> Option<()> {
    let creatures = creature_cards_in_gy(game, seat);
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, seat, &creatures, &creatures, 1, 1, "creature card in your graveyard")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, card, seat);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
