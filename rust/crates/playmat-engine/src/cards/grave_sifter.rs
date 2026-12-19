//! Grave Sifter: "When Grave Sifter enters the battlefield, each player chooses a creature type and returns any
//! number of cards of that type from their graveyard to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GraveSifter.GraveSifterEffect", apply)];

/// Each player chooses a creature type and any number of creature cards of that type in their graveyard, then all
/// chosen cards are returned to their owners' hands simultaneously.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut to_hand: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let q = Query::Choice { message: "Choose creature type to return cards from your graveyard".into(), choices: Vec::new() };
        let chosen_type = loop {
            match ask(game, d, p, &q) {
                Answer::Text(t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if log::kept(game) {
            log::inform(game, format!("{} has chosen: {chosen_type}", log::player(p)));
        }
        let candidates: Vec<ObjId> = game
            .player(p)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Creature) && game.has_subtype(c, &chosen_type))
            .collect();
        if !candidates.is_empty() {
            let rule = format!("creature cards with creature type {chosen_type} from your graveyard");
            let picked = choose_cards(game, d, p, &candidates, &candidates, 0, usize::MAX, &rule)?;
            for c in picked {
                if !to_hand.contains(&c) {
                    to_hand.push(c);
                }
            }
        }
    }
    for c in to_hand {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
