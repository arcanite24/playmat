//! Sirocco: "Target player reveals their hand. For each blue instant card revealed this way, that player discards that
//! card unless they pay 4 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Sirocco.SiroccoEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let revealed: Vec<String> = hand.iter().map(|&c| log::object(game, c)).collect();
    log::inform(game, format!("{} reveals {}", log::player(target_player), revealed.join(", ")));
    let blue_instants: Vec<ObjId> = hand
        .into_iter()
        .filter(|&c| game.has_type(c, CardType::Instant) && game.colors(c).contains(&Color::U))
        .collect();
    let src = cx.source_id();
    for card in blue_instants {
        if game.obj(card).zone != Zone::Hand {
            continue;
        }
        let can_pay = game.player(target_player).life >= 4;
        let pay = if can_pay {
            let msg = format!("Pay 4 life or discard {}?", log::object(game, card));
            choose_use(game, d, target_player, &msg)?
        } else {
            false
        };
        if pay {
            let cost = CostDef::PayLifeCost { amount: 4 };
            if !pay_cost(game, d, target_player, src, &cost) {
                if d.stopped() {
                    return None;
                }
                discard_card(game, target_player, card);
            }
        } else {
            discard_card(game, target_player, card);
        }
    }
    Some(())
}
