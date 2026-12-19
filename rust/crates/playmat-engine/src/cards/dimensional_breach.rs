//! Dimensional Breach: "Exile all permanents. For as long as any of those cards remain exiled, at the beginning of each player's upkeep, that player returns one of the exiled cards they own to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DimensionalBreach.DimensionalBreachExileEffect", apply_exile),
    Handler::effect("DimensionalBreach.DimensionalBreachReturnEffect", apply_return),
    Handler::condition("DimensionalBreach.DimensionalBreachActiveCondition", active_condition),
];

fn apply_exile(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let permanents: Vec<ObjId> = game.battlefield.iter().copied().collect();
    let mut exiled = Vec::new();
    for p in permanents {
        let is_token = game.obj(p).token;
        game.move_to(p, Zone::Exile);
        if !is_token && game.obj(p).zone == Zone::Exile {
            exiled.push(p);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let Ok(return_handler) =
        serde_json::from_value(serde_json::json!("DimensionalBreach.DimensionalBreachReturnEffect"))
    else {
        return Some(());
    };
    let Ok(active_handler) =
        serde_json::from_value(serde_json::json!("DimensionalBreach.DimensionalBreachActiveCondition"))
    else {
        return Some(());
    };
    let ability = AbilityDef::TriggeredAbility {
        on: crate::card::Trigger::StepBegins {
            step: "upkeep".into(),
            who: "any".into(),
            graveyard: false,
            suspended: false,
            command: true,
        },
        effects: vec![EffectDef::CardEffect {
            handler: return_handler,
            args: Vec::new(),
            tokens: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
        }],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: Some(crate::card::Condition::Card { handler: active_handler }),
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "For as long as any of those cards remain exiled, at the beginning of each player's upkeep, that player returns one of the exiled cards they own to the battlefield.".into(),
    };
    create_delayed_trigger(game, cx.item, &ability, &[], cx.source, false, false, false);
    if let Some(dt) = game.delayed_triggers.last() {
        let holder = dt.holder;
        for c in exiled {
            if game.obj(c).zone == Zone::Exile {
                game.obj_mut(c).exiled_with = Some((holder, 0));
            }
        }
    }
    Some(())
}

fn active_condition(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.exile
        .iter()
        .any(|&c| game.obj(c).exiled_with == Some((source, 0)))
}

fn apply_return(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else {
        return Some(());
    };
    let still_exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).exiled_with == Some((holder, 0)))
        .collect();
    if still_exiled.is_empty() {
        game.delayed_triggers.retain(|dt| dt.holder != holder);
        return Some(());
    }
    let active = game.active.unwrap_or(0);
    let owned: Vec<ObjId> = still_exiled
        .into_iter()
        .filter(|&c| game.obj(c).owner == active)
        .collect();
    if owned.is_empty() {
        return Some(());
    }
    let chosen_card = if owned.len() > 1 {
        let chosen = choose_cards(
            game,
            d,
            active,
            &owned,
            &owned,
            1,
            1,
            "exiled card you own to return to the battlefield",
        )?;
        let Some(&c) = chosen.first() else {
            return Some(());
        };
        c
    } else {
        owned[0]
    };
    enter_battlefield(game, d, chosen_card, active, false);
    if !game
        .exile
        .iter()
        .any(|&c| game.obj(c).exiled_with == Some((holder, 0)))
    {
        game.delayed_triggers.retain(|dt| dt.holder != holder);
    }
    Some(())
}
