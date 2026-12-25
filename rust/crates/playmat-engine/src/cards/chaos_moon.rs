//! Chaos Moon: "At the beginning of each upkeep, count the number of permanents. If the number is odd, until end
//! of turn, red creatures get +1/+1 and whenever a player taps a Mountain for mana, that player adds an additional
//! {R}. If the number is even, until end of turn, red creatures get -1/-1 and if a player taps a Mountain for mana,
//! that Mountain produces colorless mana instead of any other type."

use super::*;
use crate::state::ResolvedStatic;

const ODD_HANDLER: &str = "ChaosMoon.ChaosMoonOddManaEffect";
const EVEN_HANDLER: &str = "ChaosMoon.ChaosMoonEvenReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChaosMoon.ChaosMoonEffect", apply),
    Handler::replacement(ODD_HANDLER, &[EventType::TappedForMana], mountain_tapped, add_red),
    Handler::replacement(EVEN_HANDLER, &[EventType::TappedForMana], mountain_tapped, to_colorless),
];

fn mountain_tapped(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|id| game.has_subtype(id, "Mountain"))
}

fn add_red(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(m) = &mut ev.mana {
        m.colored[Color::R.index()] += 1;
    }
    false
}

fn to_colorless(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.colorless = Some(ev.amount.max(0) as u32);
    false
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let count = game.battlefield.iter().filter(|&&id| !game.obj(id).phased_out).count();
    let red_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out && game.has_type(id, CardType::Creature) && game.colors(id).contains(&Color::R)
        })
        .collect();
    let handler_name = if count % 2 == 1 {
        for id in red_creatures {
            boost(game, id, 1, 1, crate::card::Duration::EndOfTurn);
        }
        ODD_HANDLER
    } else {
        for id in red_creatures {
            boost(game, id, -1, -1, crate::card::Duration::EndOfTurn);
        }
        EVEN_HANDLER
    };
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": handler_name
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
    Some(())
}
