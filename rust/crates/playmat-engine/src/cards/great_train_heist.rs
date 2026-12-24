//! Great Train Heist: "Spree
//! + {2}{R}: Untap all creatures you control. If it's your combat phase, there is an additional combat phase after this
//!   phase.
//! + {2}: Creatures you control get +1/+0 and gain first strike until end of turn.
//! + {R}: Choose target opponent. Whenever a creature you control deals combat damage to that player this turn, create
//!   a tapped Treasure token."

use super::*;
use crate::card::{AbilityDef, Amount, CardType, Filter, Pred};
use crate::state::{DelayedTrigger, Step};

const DELAYED: &str = "GreatTrainHeist.GreatTrainHeistTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::condition("GreatTrainHeist.IsPhaseCondition", your_combat_phase),
    Handler::effect("GreatTrainHeist.GreatTrainHeistEffect", apply).tokens(&["TreasureToken"]),
    Handler::trigger(
        "GreatTrainHeist.GreatTrainHeistTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new CreateTokenEffect(new TreasureToken(), 1, true), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.PLAYER, true, true)",
        delayed_check,
    ),
];

/// `IsPhaseCondition(TurnPhase.COMBAT, true)`: your combat phase (any combat step during your turn).
fn your_combat_phase(game: &Game, you: Seat, _: ObjId) -> bool {
    game.active == Some(you)
        && matches!(
            game.step,
            Some(
                Step::BeginCombat
                    | Step::DeclareAttackers
                    | Step::DeclareBlockers
                    | Step::FirstCombatDamage
                    | Step::CombatDamage
                    | Step::EndCombat
            )
        )
}

/// Creates a delayed triggered ability until end of turn: whenever a creature you control deals combat damage to
/// the targeted opponent this turn, create a tapped Treasure token.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let create_treasure = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: true,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::CombatDamageToPlayerAll {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Controller { who: "you".into() }]),
            who: String::new(),
            damaged: true,
        },
        effects: vec![create_treasure],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: true,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: Some(check),
        rule: "Whenever a creature you control deals combat damage to that player this turn, create a tapped Treasure token.".into(),
    };
    let mut def = (*game.obj(cx.source.0).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), cx.controller(), Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Player(opp)]],
        target_zcc: vec![vec![0]],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

/// Checks that the player dealt combat damage is the opponent chosen when Great Train Heist resolved.
fn delayed_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Player(damaged)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    let Some(Target::Player(chosen)) = dt.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    damaged == chosen
}
