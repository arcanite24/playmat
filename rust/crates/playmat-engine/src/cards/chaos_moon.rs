//! Chaos Moon: "At the beginning of each upkeep, count the number of permanents. If the number is odd, until end
//! of turn, red creatures get +1/+1 and whenever a player taps a Mountain for mana, that player adds an additional
//! {R}. If the number is even, until end of turn, red creatures get -1/-1 and if a player taps a Mountain for mana,
//! that Mountain produces colorless mana instead of any other type."

use super::*;
use crate::state::ResolvedStatic;

const EVEN_HANDLER: &str = "ChaosMoon.ChaosMoonEvenReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChaosMoon.ChaosMoonEffect", apply),
    Handler::replacement(
        EVEN_HANDLER,
        &[EventType::TappedForMana],
        mountain_tapped,
        to_colorless,
    ),
];

fn mountain_tapped(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|id| game.has_subtype(id, "Mountain"))
}

fn to_colorless(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.colorless = Some(ev.amount.max(0) as u32);
    false
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let count = game.battlefield.len();
    let red_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature) && game.colors(id).contains(&Color::R))
        .collect();
    if count % 2 == 1 {
        for id in red_creatures {
            boost(game, id, 1, 1, crate::card::Duration::EndOfTurn);
        }
        let ability = AbilityDef::TriggeredAbility {
            on: Trigger::TapForManaAll {
                filter: Filter::of(vec![Pred::Subtype { s: "Mountain".into() }]),
            },
            effects: vec![EffectDef::AddManaToManaPoolTargetControllerEffect {
                colored: [0, 0, 0, 1, 0],
                colorless: 0,
                until_end_of_turn: false,
            }],
            targets: Vec::new(),
            optional: false,
            condition: None,
            trigger_condition: None,
            set_target_pointer: true,
            set_target_pointer_player: false,
            limit_per_turn: None,
            once_each_turn: false,
            modes: Vec::new(),
            mode_count: None,
            that_player_controls: false,
            that_player_name: None,
            that_player_owned: false,
            check: None,
            rule: "Until end of turn, whenever a player taps a Mountain for mana, that player adds {R}.".into(),
        };
        create_delayed_trigger(game, cx.item, &ability, &[], cx.source, true, false, false);
    } else {
        for id in red_creatures {
            boost(game, id, -1, -1, crate::card::Duration::EndOfTurn);
        }
        let effect: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardStatic",
            "handler": EVEN_HANDLER
        }))
        .ok()?;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: cx.source_id(),
            controller: cx.controller(),
            timestamp,
            targets: Vec::new(),
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}
