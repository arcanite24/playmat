//! Dreams of the Dead: "{1}{U}: Return target white or black creature card from your graveyard to the battlefield.
//! That creature gains 'Cumulative upkeep {2}.' If the creature would leave the battlefield, exile it instead of
//! putting it anywhere else."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DreamsOfTheDead.DreamsOfTheDeadEffect", apply)];

/// Returns the targeted white or black creature card from your graveyard to the battlefield and grants it
/// "Cumulative upkeep {2}."
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let upkeep: AbilityDef = serde_json::from_value(serde_json::json!({
            "class": "TriggeredAbility",
            "rule": "cumulative upkeep {2}",
            "on": {"e": "step_begins", "step": "upkeep", "who": "you"},
            "effects": [
                {"class": "AddCountersSourceEffect", "counter": {"name": "age", "amount": 1}},
                {"class": "CumulativeUpkeepEffect", "cost": {"class": "ManaCost", "cost": "{2}"}}
            ]
        }))
        .ok()?;
        let zcc = game.obj(card).zcc;
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: card,
            zcc,
            ability: upkeep,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    Some(())
}
