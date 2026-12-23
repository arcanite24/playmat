//! Quinjet Technician: "{T}: Add {R}{R}. Spend this mana only to activate power-up abilities."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::spend(
    "QuinjetTechnician.QuinjetTechnicianManaBuilder",
    spend,
)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    cx.ability && matches!(cx.ability_def(game), Some(AbilityDef::PowerUpAbility { .. }))
}
