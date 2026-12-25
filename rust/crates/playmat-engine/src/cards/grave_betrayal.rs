//! Grave Betrayal: "Whenever a creature you don't control dies, return it to the battlefield under your control with
//! an additional +1/+1 counter on it at the beginning of the next end step. That creature is a black Zombie in
//! addition to its other colors and types."

use super::*;

const RETURN_HANDLER: &str = "GraveBetrayal.GraveBetrayalReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GraveBetrayal.GraveBetrayalTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new GraveBetrayalEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, true)",
        not_controlled_by_you,
    ),
    Handler::effect("GraveBetrayal.GraveBetrayalEffect", schedule_return),
    Handler::effect("GraveBetrayal.GraveBetrayalReturnEffect", return_card),
];

/// Matches only creatures controlled by someone other than this ability's controller when they died.
fn not_controlled_by_you(_game: &Game, item: &StackItem) -> bool {
    item.died.is_some_and(|(_, died_ctrl)| died_ctrl != item.controller)
}

/// Schedules the delayed triggered ability to return the dying creature card at the beginning of the next end step.
fn schedule_return(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((card, _)) = cx.item.died else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    let return_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_HANDLER})).ok()?;
    let e = EffectDef::CreateNextEndStepDelayedEffect {
        effects: vec![return_effect],
        // XMage's `GraveBetrayalEffect.staticText` starts with a leading space, yielding two spaces after the comma.
        rule: "At the beginning of the next end step,  return the creature to the battlefield under your control with \
               an additional +1/+1 counter. That creature is a black Zombie in addition to its other colors and types."
            .into(),
        fixed_targets: true,
        your_next_end_step: false,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(card)]);
    Some(())
}

/// Returns the fixed card from the graveyard to the battlefield under your control with a +1/+1 counter, making it a
/// black Zombie in addition to its other colors and types while it remains on the battlefield.
fn return_card(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    let next_zcc = game.obj(card).zcc + 1;
    let subtype_entry = (card, next_zcc, "Zombie".to_string());
    let added_subtype = !game.subtypes_while_there.contains(&subtype_entry);
    if added_subtype {
        game.subtypes_while_there.push(subtype_entry.clone());
    }
    let e = EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
        tapped: false,
        counters: Some(crate::card::CounterDef { name: "+1/+1".into(), amount: 1 }),
        owner: false,
        from_exile: false,
        transformed: false,
        attacking: false,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(card)]);
    if d.stopped() {
        return None;
    }
    let ob_zone = game.obj(card).zone;
    let ob_zcc = game.obj(card).zcc;
    if ob_zone != Zone::Battlefield || ob_zcc != next_zcc {
        if added_subtype {
            if let Some(pos) = game.subtypes_while_there.iter().position(|x| x == &subtype_entry) {
                game.subtypes_while_there.remove(pos);
            }
        }
        return Some(());
    }
    if !game.obj(card).def.colors.contains(&Color::B) {
        let old = game.obj(card).def.clone();
        let mut def = (*old).clone();
        def.colors.push(Color::B);
        def.colors.sort();
        let ob = game.obj_mut(card);
        if ob.printed_def.is_none() {
            ob.printed_def = Some(ob.until_end_of_turn_def.clone().unwrap_or(old));
        }
        ob.def = Arc::new(def);
    }
    Some(())
}
