//! Animal Magnetism: "Reveal the top five cards of your library. An opponent chooses a creature card from among
//! them. Put that card onto the battlefield and the rest into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AnimalMagnetism.AnimalMagnetismEffect", apply)];

/// Reveals the top five cards. When only one card is revealed, Java takes it via `cards.getRandom(game)` without
/// checking card type or consuming RNG; otherwise an opponent chooses a creature card from among them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let to_battlefield = if cards.len() == 1 {
        Some(cards[0])
    } else {
        let rule = item_rule(game, cx.item);
        let opponents: Vec<Seat> = (0..game.seats()).filter(|p| *p != you && !game.player(*p).lost).collect();
        let opp = if opponents.len() == 1 {
            Some(opponents[0])
        } else if opponents.is_empty() {
            None
        } else {
            let chosen = choose_target(
                game,
                d,
                you,
                &crate::card::TargetDef::TargetOpponent,
                Some(cx.source_id()),
                &rule,
                false,
            );
            if d.stopped() {
                return None;
            }
            match chosen.and_then(|c| c.first().copied()) {
                Some(Target::Player(p)) => Some(p),
                _ => None,
            }
        };
        if let Some(opp) = opp {
            let creatures: Vec<ObjId> =
                cards.iter().copied().filter(|c| game.obj(*c).is(CardType::Creature)).collect();
            if creatures.is_empty() {
                None
            } else {
                choose_cards(game, d, opp, &cards, &creatures, 1, 1, &rule)?.first().copied()
            }
        } else {
            None
        }
    };
    if let Some(c) = to_battlefield {
        put_onto_battlefield(game, d, c, you);
        if d.stopped() {
            return None;
        }
        cards.retain(|x| *x != c);
    }
    for c in cards {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
