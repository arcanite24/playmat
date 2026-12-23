//! James, Wandering Dad // Follow Him: "{T}: Add {C}{C}. Spend this mana only to activate abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend(
    "JamesWanderingDad.JamesWanderingDadManaBuilder",
    spend,
)];

fn spend(_game: &Game, cx: &SpendCx) -> bool {
    cx.ability
}
