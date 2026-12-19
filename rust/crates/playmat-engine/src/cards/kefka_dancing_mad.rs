//! Kefka, Dancing Mad: "During your turn, Kefka has indestructible. At the beginning of your end step, exile a card at
//! random from each opponent's graveyard. You may cast any number of spells from among cards exiled this way without
//! paying their mana costs. Then each player who owns a spell you cast this way loses life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KefkaDancingMad.KefkaDancingMadEffect", apply)];

/// Exiles a random card from each opponent's graveyard, allows casting any number of nonland cards from among them
/// without paying their mana costs, then makes each owner lose life equal to the total mana value of their spells
/// cast this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut cards = Vec::new();
    for i in 1..seats {
        let opp = (you + i) % seats;
        if game.player(opp).lost {
            continue;
        }
        let len = game.player(opp).graveyard.len();
        if len > 0 {
            let idx = if len > 1 { game.rng.next_int_bound(len as i32) as usize } else { 0 };
            cards.push(game.player(opp).graveyard[idx]);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    cards.retain(|&c| game.obj(c).zone == Zone::Exile);
    if cards.is_empty() {
        return Some(());
    }
    let max = cards.len();
    let mut cast_count = 0;
    let mut life_loss = vec![0i32; seats];
    let castable = |game: &Game, pool: &[ObjId]| -> Vec<ObjId> {
        pool.iter().copied().filter(|&c| !game.obj(c).is(CardType::Land)).collect()
    };
    if !castable(game, &cards).is_empty() {
        loop {
            let options = castable(game, &cards);
            let card = match options.len() {
                0 => None,
                1 => Some(options[0]),
                _ => {
                    let rule = item_rule(game, cx.item);
                    choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first().copied()
                }
            };
            let mut cast = false;
            if let Some(card) = card {
                let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
                if choose_use(game, d, you, &message)? {
                    let owner = game.obj(card).owner;
                    let mv = game.obj(card).def.mana_value() as i32;
                    cast = cast_free(game, d, you, card);
                    if d.stopped() {
                        return None;
                    }
                    if cast && mv > 0 {
                        life_loss[owner] += mv;
                    }
                }
            }
            cards.retain(|&c| game.obj(c).zone != Zone::Stack);
            if cards.is_empty() || castable(game, &cards).is_empty() {
                break;
            }
            if cast {
                cast_count += 1;
                if cast_count >= max {
                    break;
                }
            } else {
                let message = format!("You can cast {} more spells for free. Continue casting?", max - cast_count);
                if !choose_use(game, d, you, &message)? {
                    break;
                }
            }
        }
    }
    let src = cx.source_id();
    for i in 0..seats {
        let p = (you + i) % seats;
        if life_loss[p] > 0 && !game.player(p).lost {
            lose_life_by(game, p, life_loss[p], Some(src), false);
        }
    }
    Some(())
}
