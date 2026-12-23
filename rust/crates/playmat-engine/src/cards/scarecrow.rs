//! Scarecrow: "{6}, {T}: Prevent all damage that would be dealt to you this turn by creatures with flying."
//! (Matches XMage's ScarecrowEffect, which filters for FlyingAbility.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Scarecrow.ScarecrowEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.amount <= 0 || ev.player != cx.controller {
        return false;
    }
    let Some(src) = ev.source else { return false };
    let o = game.obj(src);
    if o.zone == Zone::Battlefield {
        game.has_type(src, CardType::Creature) && game.has_ability(src, &AbilityDef::FlyingAbility)
    } else if let Some(def) = &o.lki_def {
        def.is(CardType::Creature)
            && (def.abilities.contains(&AbilityDef::FlyingAbility)
                || o.lki_keywords.contains(&AbilityDef::FlyingAbility))
    } else {
        false
    }
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
