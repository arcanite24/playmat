//! Eumidian Wastewaker: "Whenever this creature attacks, you and defending player each discard a card or sacrifice a
//! permanent. You draw a card for each land card put into a graveyard this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EumidianWastewaker.EumidianWastewakerEffect", apply)];

/// Each player chooses to sacrifice a permanent or discard a card, then both happen and you draw per land card binned.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let defender = cx.player(0);
    let rule = item_rule(game, cx.item);
    let mut players = vec![you];
    if let Some(def) = defender {
        if def != you {
            players.push(def);
        }
    }
    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    let mut to_discard: Vec<ObjId> = Vec::new();
    for seat in players {
        if game.player(seat).lost {
            continue;
        }
        let hand = game.player(seat).hand.clone();
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == seat && !game.obj(o).phased_out)
            .collect();
        let can_discard = !hand.is_empty();
        let can_sac = !perms.is_empty();
        let pick_sac = if can_sac && !can_discard {
            true
        } else if !can_sac && can_discard {
            false
        } else if !can_sac && !can_discard {
            continue;
        } else {
            choose_use(game, d, seat, "Sacrifice a permanent or discard a card?")?
        };
        if pick_sac {
            let chosen = choose_cards(game, d, seat, &perms, &perms, 1, 1, &rule)?;
            if let Some(&perm) = chosen.first() {
                if !to_sacrifice.contains(&perm) {
                    to_sacrifice.push(perm);
                }
            }
        } else {
            let chosen = choose_cards(game, d, seat, &hand, &hand, 1, 1, &rule)?;
            if let Some(&card) = chosen.first() {
                if !to_discard.contains(&card) {
                    to_discard.push(card);
                }
            }
        }
    }
    let mut lands: Vec<ObjId> = Vec::new();
    for perm in to_sacrifice {
        if game.obj(perm).zone == Zone::Battlefield {
            let was_land = game.has_type(perm, CardType::Land);
            sacrifice(game, perm);
            if !game.obj(perm).token && was_land && game.obj(perm).zone == Zone::Graveyard && !lands.contains(&perm) {
                lands.push(perm);
            }
        }
    }
    for card in to_discard {
        if game.obj(card).zone == Zone::Hand {
            let owner = game.obj(card).owner;
            let was_land = game.has_type(card, CardType::Land);
            discard_card(game, owner, card);
            if was_land && game.obj(card).zone == Zone::Graveyard && !lands.contains(&card) {
                lands.push(card);
            }
        }
    }
    if !lands.is_empty() {
        draw(game, you, lands.len());
    }
    Some(())
}
