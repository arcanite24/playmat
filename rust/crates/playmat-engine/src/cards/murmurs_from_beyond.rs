//! Murmurs from Beyond: "Reveal the top three cards of your library. An opponent chooses one of them. Put that card
//! into your graveyard and the rest into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MurmursFromBeyond.MurmursFromBeyondEffect", apply)];

/// Reveals the top three cards of the controller's library, has an opponent (chosen by the controller if there are
/// multiple) pick one to put into the graveyard, and puts the rest into the controller's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let to_grave: Option<ObjId> = if cards.len() == 1 {
        Some(cards[0])
    } else {
        let opps: Vec<Seat> = game.opponents_of(you);
        let opp = match opps.len() {
            0 => None,
            1 => Some(opps[0]),
            _ => {
                let chosen = loop {
                    match ask(game, d, you, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true })
                    {
                        Answer::Player(p) if opps.contains(&p) => break p,
                        Answer::Stop => return None,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                };
                Some(chosen)
            }
        };
        if let Some(opp) = opp {
            choose_cards(game, d, opp, &cards, &cards, 1, 1, &item_rule(game, cx.item))?.first().copied()
        } else {
            None
        }
    };
    if let Some(c) = to_grave {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    for c in cards {
        if Some(c) != to_grave && game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
