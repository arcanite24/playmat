//! Galloping Lizrog: "Trample. When Galloping Lizrog enters the battlefield, you may remove any number of +1/+1
//! counters from among creatures you control. If you do, put twice that many +1/+1 counters on Galloping Lizrog."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GallopingLizrog.GallopingLizrogEffect", apply)];

/// `RemoveVariableCountersTargetCost(FILTER_CONTROLLED_CREATURE, P1P1)`: announce how many +1/+1 counters to remove
/// across creatures you control, remove them, then put twice that many +1/+1 counters on this creature
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let total: i32 = game
        .battlefield
        .iter()
        .filter(|o| game.obj(**o).controller == you && game.has_type(**o, CardType::Creature))
        .map(|o| game.obj(*o).counter("+1/+1").max(0))
        .sum();
    if total <= 0 {
        return Some(());
    }
    let to_pay = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: total }) {
            Answer::Int(n) if (0..=total).contains(&n) => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if to_pay <= 0 {
        return Some(());
    }
    let mut left = to_pay;
    let mut removed = 0;
    while left > 0 {
        let from: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| {
                game.obj(*o).controller == you
                    && game.has_type(*o, CardType::Creature)
                    && game.obj(*o).counter("+1/+1") > 0
            })
            .collect();
        if from.is_empty() {
            break;
        }
        let chosen =
            choose_cards(game, d, you, &from, &from, 1, 1, "creature you control to remove +1/+1 counters from")?;
        let Some(&o) = chosen.first() else { break };
        let have = game.obj(o).counter("+1/+1");
        let take_max = have.min(left);
        let n = if take_max == 1 {
            1
        } else if from.len() == 1 {
            left
        } else {
            loop {
                match ask(game, d, you, &Query::Amount { min: 1, max: take_max }) {
                    Answer::Int(n) if (1..=take_max).contains(&n) => break n,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            }
        };
        let ob = game.obj_mut(o);
        ob.add_counters("+1/+1", -n);
        ob.counters.retain(|(k, c)| k != "+1/+1" || *c > 0);
        left -= n;
        removed += n;
    }
    if removed == to_pay && removed > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", 2 * removed, Some(you));
    }
    Some(())
}
