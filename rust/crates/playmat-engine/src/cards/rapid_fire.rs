//! Rapid Fire: "Cast this spell only before blockers are declared. Target creature gains first strike until end of
//! turn. If it doesn't have rampage, that creature gains rampage 2 until end of turn."

use super::*;
use crate::card::{AbilityDef, Amount, Duration, Trigger, Value};
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("RapidFire.RapidFireEffect", apply)];

/// Grants rampage 2 until end of turn if the targeted creature does not already have rampage.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let granted = game.granted_abilities(perm);
    let has_rampage = game.obj(perm).def.abilities.iter().chain(granted.iter()).any(|a| match a {
        AbilityDef::TriggeredAbility { rule, .. } => rule.to_ascii_lowercase().starts_with("rampage "),
        _ => false,
    });
    if has_rampage {
        return Some(());
    }
    let v = Amount::Of(Value::BlockingCreaturesBeyondFirst { factor: 2 });
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::BecomesBlocked,
        effects: vec![EffectDef::BoostSourceEffect {
            power: v.clone(),
            toughness: v,
            duration: Duration::EndOfTurn,
        }],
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
        check: None,
        rule: "rampage 2".into(),
    };
    let zcc = game.obj(perm).zcc;
    Arc::make_mut(&mut game.grants).push(Grant {
        target: perm,
        zcc,
        ability,
        until_end_of_turn: true,
        until_turn_of: None,
    });
    Some(())
}
