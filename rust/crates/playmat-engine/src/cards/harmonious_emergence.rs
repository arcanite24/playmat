//! Harmonious Emergence: "Enchant land you control. Enchanted land is a 4/5 green Spirit creature with vigilance and
//! haste. It's still a land. If enchanted land would be destroyed, instead sacrifice Harmonious Emergence and that land
//! gains indestructible until end of turn."

use super::*;
use crate::card::AbilityDef;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HarmoniousEmergence.HarmoniousEmergenceEffect",
    &[EventType::DestroyPermanent],
    applies,
    replace,
)];

/// `applies`: this Aura is on the battlefield and attached to the permanent that would be destroyed.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(target) = ev.target else { return false };
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(target)
}

/// `replaceEvent`: sacrifice Harmonious Emergence and grant indestructible until end of turn to the enchanted land.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = ev.target else { return false };
    if game.obj(cx.source).zone != Zone::Battlefield || game.obj(target).zone != Zone::Battlefield {
        return false;
    }
    sacrifice(game, cx.source);
    if game.obj(target).zone == Zone::Battlefield {
        let zcc = game.obj(target).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target,
            zcc,
            ability: AbilityDef::IndestructibleAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    true
}
