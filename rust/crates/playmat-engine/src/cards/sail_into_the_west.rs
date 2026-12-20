//! Sail into the West: "Will of the council - Starting with you, each player votes for return or embark. If return
//! gets more votes, each player returns up to two cards from their graveyard to their hand, then you exile Sail into
//! the West. If embark gets more votes or the vote is tied, each player may discard their hand and draw seven cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SailIntoTheWest.SailIntoTheWestEffect", apply)];

/// Runs the two-choice will-of-the-council vote starting with the controller (true = return, false = embark).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut return_votes = 0usize;
    let mut embark_votes = 0usize;
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let vote = ask_choice_bool(
            game,
            d,
            p,
            "Choose return or embark?".into(),
            "Return (return up to 2 cards from graveyard)",
            "Embark (may discard all and draw 7)",
        )?;
        if vote {
            return_votes += 1;
        } else {
            embark_votes += 1;
        }
    }
    if return_votes > embark_votes {
        if log::kept(game) {
            log::inform(
                game,
                "'Return' won the vote. Each player may return up to two cards from their graveyard to their hand"
                    .to_string(),
            );
        }
        let rule = item_rule(game, cx.item);
        for i in 0..seats {
            let p = (you + i) % seats;
            if game.player(p).lost {
                continue;
            }
            let gy: Vec<ObjId> = game.player(p).graveyard.iter().copied().filter(|&c| game.obj(c).owner == p).collect();
            if gy.is_empty() {
                continue;
            }
            let chosen = choose_cards(game, d, p, &gy, &gy, 0, 2, &rule)?;
            if chosen.is_empty() {
                if log::kept(game) {
                    log::inform(game, format!("{} decided to not return anything.", log::player(p)));
                }
            } else {
                for c in chosen {
                    game.move_to(c, Zone::Hand);
                }
            }
        }
        let (src, zcc) = cx.source;
        if game.obj(src).zcc == zcc && !game.obj(src).token && !matches!(game.obj(src).zone, Zone::Exile | Zone::Library)
        {
            game.move_to(src, Zone::Exile);
        }
    } else {
        if log::kept(game) {
            log::inform(
                game,
                "'Embark' won the vote. Each player may discard their hand and draw seven cards.".to_string(),
            );
        }
        for i in 0..seats {
            let p = (you + i) % seats;
            if game.player(p).lost {
                continue;
            }
            if choose_use(game, d, p, "discard your hand and draw seven cards?")? {
                let hand = game.player(p).hand.clone();
                for c in hand {
                    discard_card(game, p, c);
                }
                game.discarded_cards();
                draw(game, p, 7);
            } else if log::kept(game) {
                log::inform(game, format!("{} decided to not use the 'embark' action.", log::player(p)));
            }
        }
    }
    Some(())
}
