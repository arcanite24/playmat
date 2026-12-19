//! Death or Glory: "Separate all creature cards in your graveyard into two piles. Exile the pile of an opponent's
//! choice and return the other to the battlefield."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeathOrGlory.DeathOrGloryEffect", apply)];

/// Separates all creature cards in the controller's graveyard into two piles; an opponent chooses which pile to put
/// onto the battlefield and the other is exiled.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Creature))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let pile1 = choose_cards(game, d, you, &cards, &cards, 0, cards.len(), "cards to put in the first pile")?;
    let pile2: Vec<ObjId> = cards.into_iter().filter(|c| !pile1.contains(c)).collect();
    if log::kept(game) {
        let p1 = pile1.iter().map(|c| log::object(game, *c)).collect::<Vec<_>>().join(", ");
        let p2 = pile2.iter().map(|c| log::object(game, *c)).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("First pile of {}: {p1}", log::player(you)));
        log::inform(game, format!("Second pile of {}: {p2}", log::player(you)));
    }
    let opponents: Vec<Seat> = game.opponents_of(you).into_iter().filter(|p| !game.player(*p).lost).collect();
    let opponent = match opponents.as_slice() {
        [] => return Some(()),
        [p] => *p,
        _ => {
            let chosen = loop {
                let q = Query::Target { players: opponents.clone(), objs: Vec::new(), required: true };
                match ask(game, d, you, &q) {
                    Answer::Player(p) if opponents.contains(&p) => break p,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            if log::kept(game) {
                log::inform(game, format!("{} chose {} to choose their pile", log::player(you), log::player(chosen)));
            }
            chosen
        }
    };
    let first_to_battlefield = choose_use(game, d, opponent, "Choose a pile to put onto the battlefield.")?;
    if first_to_battlefield {
        if !put_cards(game, d, you, &pile1, PutCards::Battlefield) {
            return None;
        }
        for c in pile2 {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
    } else {
        for c in pile1 {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
        if !put_cards(game, d, you, &pile2, PutCards::Battlefield) {
            return None;
        }
    }
    Some(())
}
