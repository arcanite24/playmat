//! Stronghold Gambit: "Each player chooses a card in their hand. Then each player reveals their chosen card. The owner
//! of each creature card revealed this way with the lowest mana value puts it onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StrongholdGambit.StrongholdGambitEffect", apply)];

/// In turn order starting with the controller, each player with a card in hand secretly chooses one, then all chosen
/// cards are revealed. Owners of revealed creature cards tied for the lowest mana value put them onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    let mut chosen: Vec<(Seat, ObjId)> = Vec::new();
    for &p in &order {
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, p, &hand, &hand, 1, 1, "card in your hand")?;
        if let Some(&card) = picked.first() {
            chosen.push((p, card));
        }
    }
    let mut lowest_mv: Option<u32> = None;
    for &(p, card) in &chosen {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc: src_zcc,
            paren: false,
            cards: vec![(card, Zone::Hand)],
        });
        if log::kept(game) {
            let line = format!("{} reveals {}", log::player(p), log::object(game, card));
            log::inform(game, line);
        }
        if game.has_type(card, CardType::Creature) {
            let mv = game.obj(card).def.mana_value();
            lowest_mv = Some(lowest_mv.map_or(mv, |cur| cur.min(mv)));
        }
    }
    if let Some(min_mv) = lowest_mv {
        let to_put: Vec<(Seat, ObjId)> = chosen
            .into_iter()
            .filter(|&(_, card)| {
                game.obj(card).zone == Zone::Hand
                    && game.has_type(card, CardType::Creature)
                    && game.obj(card).def.mana_value() == min_mv
            })
            .collect();
        for (_, card) in to_put {
            if game.obj(card).zone == Zone::Hand {
                let owner = game.obj(card).owner;
                enter_battlefield(game, d, card, owner, false);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
