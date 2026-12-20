//! Storm King's Thunder: "When you cast your next instant or sorcery spell this turn, copy that spell X times. You
//! may choose new targets for the copies."

use super::*;
use crate::state::DelayedTrigger;

const DELAYED: &str = "StormKingsThunder.StormKingsThunderAbility";
const COPY_EFFECT: &str = "StormKingsThunder.StormKingsThunderCopyEffect";
const INSTANT_OR_SORCERY: &str = "StormKingsThunder.InstantOrSorcerySpell";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StormKingsThunder.StormKingsThunderEffect", apply),
    Handler::effect(COPY_EFFECT, copy_effect),
    Handler::predicate(INSTANT_OR_SORCERY, is_instant_or_sorcery),
    Handler::trigger(
        DELAYED,
        "new SpellCastControllerTriggeredAbility(new StormKingsThunderCopyEffect(0), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        delayed_check,
    ),
];

/// Adds a one-shot end-of-turn delayed trigger that copies the controller's next instant or sorcery spell X times.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x_value = cx.item.x;
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {
            "e": "spell_cast",
            "filter": [{"p": "card", "handler": INSTANT_OR_SORCERY}],
            "who": "you"
        },
        "effects": [{
            "class": "CardEffect",
            "handler": COPY_EFFECT
        }],
        "set_target_pointer": true,
        "optional": false,
        "rule": "When you next cast an instant or sorcery spell this turn, copy that spell X times. You may choose new targets for the copies."
    }))
    .ok()?;
    let mut ability = ability;
    if let AbilityDef::TriggeredAbility { check: c, .. } = &mut ability {
        *c = Some(check);
    }
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    {
        let o = game.obj_mut(holder);
        o.trigger_order = (1 << 32) + holder.0 as u64;
        if x_value > 0 {
            o.counters.push(("X".into(), x_value));
        }
    }
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: Vec::new(),
        target_zcc: Vec::new(),
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Checks whether the cast spell is an instant or sorcery.
fn is_instant_or_sorcery(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    game.has_type(id, CardType::Instant) || game.has_type(id, CardType::Sorcery)
}

/// Trigger check for the once-only delayed trigger; keeps returning true while resolving.
fn delayed_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    true
}

/// Copies the triggered spell X times on the stack, allowing new targets for each copy.
fn copy_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else {
        return Some(());
    };
    let x_value = game.obj(holder).counter("X");
    if x_value < 1 {
        return Some(());
    }
    let Some(Target::Obj(spell)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    for _ in 0..x_value {
        copy_spell_with(game, d, &original, cx.controller(), true, false)?;
    }
    Some(())
}
