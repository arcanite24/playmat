//! Cemetery Desecrator: "When Cemetery Desecrator enters or dies, exile another card from a graveyard. When you do,
//! choose one: Remove X counters from target permanent, where X is the mana value of the exiled card; or Target
//! creature an opponent controls gets -X/-X until end of turn, where X is the mana value of the exiled card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CemeteryDesecrator.CemeteryDesecratorEffect", apply),
    Handler::effect("CemeteryDesecrator.CemeteryDesecratorReflexiveEffect", reflexive),
];

const MODE_REMOVE: &str = "Remove X counters from target permanent, where X is the mana value of the exiled card.";
const MODE_UNBOOST: &str =
    "Target creature an opponent controls gets -X/-X until end of turn, where X is the mana value of the exiled card.";

/// Exiles another card from a graveyard (not targeted) and queues the modal reflexive trigger using its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut possible: Vec<ObjId> = Vec::new();
    for seat in 0..game.seats() {
        for &c in &game.player(seat).graveyard {
            if c != src {
                possible.push(c);
            }
        }
    }
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": "CemeteryDesecrator.CemeteryDesecratorReflexiveEffect",
        "args": [mv.to_string()],
    }))
    .ok()?;
    let rule = format!("Choose one &mdash;<br>&bull  {MODE_REMOVE}<br>&bull  {MODE_UNBOOST}.");
    let delayed = crate::state::Delayed {
        rule,
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    let modes = vec![
        (
            MODE_REMOVE.to_string(),
            vec![TargetDef::TargetPermanent {
                filter: Filter::default(),
                min: 1,
                max: 1,
                distribute: None,
                x_count: false,
                count: None,
            }],
        ),
        (
            MODE_UNBOOST.to_string(),
            vec![TargetDef::TargetPermanent {
                filter: Filter::of(vec![
                    Pred::Type { t: CardType::Creature },
                    Pred::Controller { who: "opponent".into() },
                ]),
                min: 1,
                max: 1,
                distribute: None,
                x_count: false,
                count: None,
            }],
        ),
    ];
    game.pending.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        delayed_modes: modes,
        ..StackItem::spell(src, you)
    });
    Some(())
}

/// Resolves the mode and target chosen as the reflexive trigger went on the stack.
fn reflexive(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.arg_int(0).unwrap_or(0);
    let Some(target) = cx.obj(0) else { return Some(()) };
    if cx.item.modes.first().copied().unwrap_or(0) == 0 {
        if x < 1 || game.obj(target).zone != Zone::Battlefield {
            return Some(());
        }
        let counters = game.obj(target).counters.clone();
        let total: i32 = counters.iter().map(|(_, n)| *n).sum();
        if total == 0 {
            return Some(());
        }
        if total <= x {
            game.obj_mut(target).counters.clear();
            return Some(());
        }
        if counters.len() == 1 {
            let name = counters[0].0.clone();
            if let Some((_, count)) = game.obj_mut(target).counters.iter_mut().find(|(n, _)| n == &name) {
                *count -= x;
            }
            game.obj_mut(target).counters.retain(|(_, k)| *k > 0);
            return Some(());
        }
        let mut remaining = total;
        let mut left = x;
        for (name, num) in counters {
            remaining -= num;
            let min = (left - remaining).max(0);
            let max = left.min(num);
            let to_remove = if min == max {
                min
            } else {
                let aq = Query::Amount { min, max };
                loop {
                    match ask(game, d, you, &aq) {
                        Answer::Int(n) => break n.clamp(min, max),
                        Answer::Stop => return None,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                }
            };
            if let Some((_, count)) = game.obj_mut(target).counters.iter_mut().find(|(n, _)| n == &name) {
                *count -= to_remove;
            }
            left -= to_remove;
            if left <= 0 {
                break;
            }
        }
        game.obj_mut(target).counters.retain(|(_, k)| *k > 0);
    } else {
        if game.obj(target).zone == Zone::Battlefield {
            let e = EffectDef::BoostTargetEffect {
                power: crate::card::Amount::Fixed(-x),
                toughness: crate::card::Amount::Fixed(-x),
                duration: crate::card::Duration::EndOfTurn,
            };
            cx.run_on(game, d, &[e], vec![Target::Obj(target)]);
        }
    }
    Some(())
}
