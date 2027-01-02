//! Spider-Punk: "Riot. Other Spiders you control have riot. Spells and abilities can't be countered. Damage can't be
//! prevented."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("SpiderPunk.SpiderPunkCantCounterEffect", Rule::CantBeCountered(cant_be_countered)),
    Handler::replacement_d(
        "SpiderPunk.SpiderPunkRiotETBEffect",
        &[EventType::EntersBattlefield],
        riot_applies,
        riot_replace,
    ),
];

/// Spells and abilities can't be countered.
fn cant_be_countered(_game: &Game, _cx: &StaticCx, _spell: ObjId) -> bool {
    true
}

/// Applies to other nontoken Spiders entering under the controller's control.
fn riot_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    let o = game.obj(id);
    id != cx.source && !o.token && ev.player == cx.controller && game.has_subtype(id, "Spider")
}

/// As the Spider enters, its controller chooses either a +1/+1 counter or haste.
fn riot_replace(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let Some(id) = ev.target else { return Some(false) };
    let msg = format!("Have {} enter the battlefield with a +1/+1 counter on it or with haste?", game.obj(id).name());
    if ask_choice_bool(game, d, cx.controller, msg, "+1/+1 counter", "Haste")? {
        put_counters(game, id, "+1/+1", 1, cx.controller);
    } else {
        let zcc = game.obj(id).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: id,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    Some(false)
}
