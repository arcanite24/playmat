//! World at War: "After the first postcombat main phase this turn, there's an additional combat phase followed by an
//! additional main phase. At the beginning of that combat, untap all creatures that attacked this turn. Rebound"

use super::*;
use crate::state::{DelayedTrigger, Step};

const DELAYED: &str = "WorldAtWar.UntapDelayedTriggeredAbility";
const UNTAP: &str = "WorldAtWar.UntapAttackingThisTurnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WorldAtWar.WorldAtWarEffect", schedule),
    Handler::effect(UNTAP, untap_attacked),
    Handler::trigger(
        DELAYED,
        "new BeginningOfCombatTriggeredAbility(TargetController.ANY, new UntapAllEffect(StaticFilters.FILTER_PERMANENT_CREATURE), false)",
        is_extra_combat,
    ),
];

/// Schedules an additional combat phase followed by an additional main phase after the first postcombat main phase
/// this turn, and creates a one-shot delayed trigger to untap all creatures that attacked this turn at the beginning
/// of that combat.
fn schedule(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    game.extra_phases.push((you, Step::BeginCombat, Some(Step::PostcombatMain), true));
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let untap_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": UNTAP})).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::StepBegins {
            step: "combat".into(),
            who: "any".into(),
            graveyard: false,
            suspended: false,
            command: true,
        },
        effects: vec![untap_eff],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: Some(check),
        rule: "At the beginning of that combat, untap all creatures that attacked this turn".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Player(you)]],
        target_zcc: vec![vec![0]],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Checks whether we are entering the extra combat phase scheduled by World at War (where `resume_step` is set and
/// the paired postcombat main phase has just been queued).
fn is_extra_combat(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Player(ctrl)) = dt.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    game.active == Some(ctrl)
        && game.resume_step.is_some()
        && game
            .extra_phases
            .iter()
            .any(|(s, st, after, _)| *s == ctrl && *st == Step::PostcombatMain && after.is_none())
}

/// Untaps every creature on the battlefield that attacked this turn.
fn untap_attacked(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let attacked = game.attacked_this_turn.clone();
    for (id, zcc) in attacked {
        if game.obj(id).zone == Zone::Battlefield
            && game.obj(id).zcc == zcc
            && game.has_type(id, CardType::Creature)
        {
            untap_permanent(game, id);
        }
    }
    Some(())
}
