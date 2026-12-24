//! Zur's Weirding: "Players play with their hands revealed. If a player would draw a card, they reveal it instead.
//! Then any other player may pay 2 life. If a player does, put that card into its owner's graveyard. Otherwise, that
//! player draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ZursWeirding.ZursWeirdingReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let drawer = ev.player;
    let Some(&card) = game.player(drawer).library.first() else {
        return Some(false);
    };
    let zcc = game.obj(cx.source).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    let pay_life = CostDef::PayLifeCost { amount: 2 };
    let seats = game.seats();
    let card_name = game.obj(card).name().to_string();
    let drawer_name = log::player(drawer);
    for k in 1..seats {
        let p = (drawer + k) % seats;
        if game.player(p).lost || !can_pay_cost(game, p, cx.source, &pay_life) {
            continue;
        }
        let msg = format!("Pay 2 life to put {card_name} into {drawer_name}'s graveyard?");
        if choose_use(game, d, p, &msg)? && pay_cost(game, d, p, cx.source, &pay_life) {
            if d.stopped() {
                return None;
            }
            game.move_to(card, Zone::Graveyard);
            return Some(true);
        }
        if d.stopped() {
            return None;
        }
    }
    Some(false)
}
