//! Crackling Emergence: "Enchant land you control. Enchanted land is a 3/3 red Spirit creature with haste. It's still
//! a land. If enchanted land would be destroyed, instead sacrifice Crackling Emergence and that land gains
//! indestructible until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CracklingEmergence.CracklingEmergenceEffect",
    &[EventType::DestroyPermanent],
    applies,
    replace,
)];

/// Applies when this Aura is on the battlefield and the permanent that would be destroyed is attached to it.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && ev.target.is_some() && ev.target == game.attached(cx.source)
}

/// Replaces destruction of the enchanted land by sacrificing this Aura and giving that land indestructible until end
/// of turn.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(enchanted) = ev.target else { return false };
    if game.obj(enchanted).zone != Zone::Battlefield {
        return false;
    }
    sacrifice(game, cx.source);
    grant(game, enchanted, &AbilityDef::IndestructibleAbility);
    true
}
