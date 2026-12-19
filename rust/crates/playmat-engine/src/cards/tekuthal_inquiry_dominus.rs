//! Tekuthal, Inquiry Dominus: "Flying. If you would proliferate, proliferate twice instead.
//! {1}{U/P}{U/P}, Remove three counters from among other artifacts, creatures, and planeswalkers you control: Put an
//! indestructible counter on Tekuthal, Inquiry Dominus."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TekuthalInquiryDominus.TekuthalInquiryDominusEffect",
    &[EventType::Proliferate],
    applies,
    replace,
)];

fn applies(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

fn replace(_: &mut Game, _: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
