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
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

/// Resolves the reflexive modal choice: remove X counters from target permanent or give an opponent's creature -X/-X
/// until end of turn.
fn reflexive(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.arg_int(0).unwrap_or(0);
    let choices = vec![MODE_REMOVE.to_string(), MODE_UNBOOST.to_string()];
    let q = Query::Choice { message: "Choose one".into(), choices: choices.clone() };
    let pick = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if pick == choices[0] {
        let perms: Vec<ObjId> = game.battlefield.iter().copied().collect();
        if perms.is_empty() {
            return Some(());
        }
        let chosen = choose_cards(game, d, you, &perms, &perms, 1, 1, MODE_REMOVE)?;
        let Some(&perm) = chosen.first() else {
            return Some(());
        };
        if x < 1 || game.obj(perm).zone != Zone::Battlefield {
            return Some(());
        }
        let counters = game.obj(perm).counters.clone();
        let total: i32 = counters.iter().map(|(_, n)| *n).sum();
        if total == 0 {
            return Some(());
        }
        if total <= x {
            game.obj_mut(perm).counters.clear();
            return Some(());
        }
        if counters.len() == 1 {
            let name = counters[0].0.clone();
            if let Some((_, count)) = game.obj_mut(perm).counters.iter_mut().find(|(n, _)| n == &name) {
                *count -= x;
            }
            game.obj_mut(perm).counters.retain(|(_, k)| *k > 0);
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
            if let Some((_, count)) = game.obj_mut(perm).counters.iter_mut().find(|(n, _)| n == &name) {
                *count -= to_remove;
            }
            left -= to_remove;
            if left <= 0 {
                break;
            }
        }
        game.obj_mut(perm).counters.retain(|(_, k)| *k > 0);
    } else {
        let opps: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller != you && game.has_type(o, CardType::Creature))
            .collect();
        if opps.is_empty() {
            return Some(());
        }
        let chosen = choose_cards(game, d, you, &opps, &opps, 1, 1, MODE_UNBOOST)?;
        let Some(&target) = chosen.first() else {
            return Some(());
        };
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
