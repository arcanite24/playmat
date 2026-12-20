//! Cherished Hatchling:
//! "When Cherished Hatchling dies, you may cast Dinosaur spells this turn as though they had flash, and whenever you
//! cast a Dinosaur spell this turn, it gains 'When this creature enters, you may have it fight another target
//! creature.'"

use super::*;
use crate::card::{Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CherishedHatchling.CherishedHatchlingTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new CherishedHatchlingGrantEffect(), StaticFilters.FILTER_SPELL_A_CREATURE, false, SetTargetPointer.SPELL)",
        is_dinosaur_spell,
    ),
    Handler::effect("CherishedHatchling.CherishedHatchlingGrantEffect", grant_etb_fight),
];

/// Checks that the cast creature spell is a Dinosaur. Skips rechecking while resolving (if the spell left the stack).
fn is_dinosaur_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else { return false };
    game.has_subtype(spell, "Dinosaur")
}

/// Grants the cast Dinosaur spell "When this creature enters, you may have it fight another target creature." until
/// end of turn, keyed to `zcc + 1` so the permanent entering from that spell receives the ETB trigger.
fn grant_etb_fight(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let fight_ability = AbilityDef::TriggeredAbility {
        on: Trigger::Enters,
        effects: vec![EffectDef::FightTargetSourceEffect],
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Another]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        optional: true,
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
        check: None,
        rule: "When this creature enters, you may have it fight another target creature.".into(),
    };
    let zcc = game.obj(spell).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: spell,
        zcc: zcc + 1,
        ability: fight_ability,
        until_end_of_turn: true,
        until_turn_of: None,
    });
    Some(())
}
