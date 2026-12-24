//! Phyrexian Splicer: "{2}, {T}, Choose flying, first strike, trample, or shadow: Until end of turn, target creature
//! with the chosen ability loses it and another target creature gains it."

use super::*;
use crate::card::AbilityDef;

const ABILITIES: [(&str, AbilityDef); 4] = [
    ("Flying", AbilityDef::FlyingAbility),
    ("First Strike", AbilityDef::FirstStrikeAbility),
    ("Trample", AbilityDef::TrampleAbility),
    ("Shadow", AbilityDef::ShadowAbility),
];

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("PhyrexianSplicer.PhyrexianSplicerChooseCost", can_pay, pay),
    Handler::effect("PhyrexianSplicer.PhyrexianSplicerEffect", apply),
];

fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let lose_id = game.stack.last().and_then(|t| {
        t.targets
            .first()
            .and_then(|g| g.first())
            .and_then(|tg| if let Target::Obj(id) = tg { Some(*id) } else { None })
    });
    let Some(lose_id) = lose_id else {
        return Some(false);
    };
    let available: Vec<(usize, &str)> = ABILITIES
        .iter()
        .enumerate()
        .filter(|(_, (_, ab))| game.has_ability(lose_id, ab))
        .map(|(i, (name, _))| (i, *name))
        .collect();
    if available.is_empty() {
        return Some(false);
    }
    let chosen_idx = if available.len() == 1 {
        available[0].0
    } else {
        let choices: Vec<String> = available.iter().map(|(_, n)| (*n).to_string()).collect();
        let q = Query::Choice { message: "Choose an ability".into(), choices };
        loop {
            match ask(game, d, cx.seat, &q) {
                Answer::Text(t) => {
                    if let Some((idx, _)) = available.iter().find(|(_, n)| *n == t) {
                        break *idx;
                    }
                }
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if let Some(top) = Arc::make_mut(&mut game.stack)
        .last_mut()
        .filter(|t| t.card == cx.source && t.ability.is_some())
    {
        top.x = chosen_idx as i32;
    }
    Some(true)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_, ability)) = ABILITIES.get(cx.item.x as usize) else {
        return Some(());
    };
    let Some(gain_id) = cx.obj(1) else {
        return Some(());
    };
    if game.obj(gain_id).zone != Zone::Battlefield {
        return Some(());
    }
    if let Some(lose_id) = cx.obj(0) {
        if game.obj(lose_id).zone == Zone::Battlefield {
            let lose = EffectDef::LoseAbilityTargetEffect {
                ability: Box::new(ability.clone()),
                until_your_next_turn: false,
            };
            cx.run_on(game, d, &[lose], vec![Target::Obj(lose_id)]);
            if d.stopped() {
                return None;
            }
        }
    }
    grant(game, gain_id, ability);
    Some(())
}
