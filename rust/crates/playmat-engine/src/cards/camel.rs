//! Camel: "Banding. As long as Camel is attacking, prevent all damage Deserts would deal to Camel and to creatures
//! banded with Camel."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("Camel.CamelEffect", &[EventType::DamagePermanent], applies, replace)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePermanent || !cx.preventable(ev, false) || ev.amount <= 0 {
        return false;
    }
    let Some(target) = ev.target else { return false };
    let camel = game.obj(cx.source);
    if camel.zone != Zone::Battlefield || camel.attacking.is_none() {
        return false;
    }
    if target != cx.source && !camel.banded_cards.contains(&target) {
        return false;
    }
    let Some(src) = ev.source else { return false };
    game.has_subtype(src, "Desert")
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
