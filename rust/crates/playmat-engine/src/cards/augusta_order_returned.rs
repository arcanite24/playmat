//! Augusta, Order Returned: "Whenever Augusta attacks, each player exiles a card from their graveyard. When one or
//! more nonland cards are exiled this way, put that many +1/+1 counters on target attacking creature."

use super::*;
use crate::card::{CounterDef, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("AugustaOrderReturned.AugustaOrderReturnedEffect", apply)];

/// Each player in turn order exiles a card from their graveyard (not targeted); if at least one nonland card is
/// exiled, fires the reflexive trigger putting that many +1/+1 counters on target attacking creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut non_lands = 0i32;
    let seats = game.seats();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let gy = game.player(p).graveyard.clone();
        if gy.is_empty() {
            continue;
        }
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, p, &gy, &gy, 1, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile && !game.obj(card).is(CardType::Land) {
                non_lands += 1;
            }
        }
    }
    if non_lands == 0 {
        return Some(());
    }
    let target = TargetDef::TargetPermanent {
        filter: Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Attacking]),
        min: 1,
        max: 1,
        distribute: None,
        x_count: false,
        count: None,
    };
    let delayed = Delayed {
        rule: "When one or more nonland cards are exiled this way, put that many +1/+1 counters on target attacking \
               creature.."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::AddCountersTargetEffect {
            counter: CounterDef { name: "+1/+1".into(), amount: non_lands },
            value: None,
            second: false,
        }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
