//! Eureka: "Starting with you, each player may put a permanent card from their hand onto the battlefield. Repeat this
//! process until no one puts a card onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Eureka.EurekaEffect", apply)];

/// Goes around the table starting with the controller, letting each player put a permanent card from hand into play.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    if seats == 0 {
        return Some(());
    }
    let mut current = you;
    let mut first_inactive: Option<Seat> = None;
    loop {
        if first_inactive.is_none() {
            first_inactive = Some(current);
        }
        if !game.player(current).lost {
            let hand = game.player(current).hand.clone();
            let permanents: Vec<ObjId> =
                hand.iter().copied().filter(|&c| game.obj(c).def.is_permanent_card()).collect();
            if !permanents.is_empty()
                && choose_use(game, d, current, "Put permanent from your hand to play?")?
            {
                let chosen = choose_cards(
                    game,
                    d,
                    current,
                    &hand,
                    &permanents,
                    1,
                    1,
                    "permanent card in your hand",
                )?;
                if let Some(&card) = chosen.first() {
                    if game.obj(card).zone == Zone::Hand {
                        enter_battlefield(game, d, card, current, false);
                        if d.stopped() {
                            return None;
                        }
                        first_inactive = None;
                    }
                }
            }
        }
        current = (current + 1) % seats;
        if Some(current) == first_inactive {
            break;
        }
    }
    Some(())
}
