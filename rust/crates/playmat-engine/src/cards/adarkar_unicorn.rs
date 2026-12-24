//! Adarkar Unicorn's mana can pay cumulative upkeep costs.

use super::*;
use crate::card::{AbilityDef, EffectDef};

pub const HANDLERS: &[Handler] = &[Handler::spend("AdarkarUnicornManaBuilder", spend_cumulative_upkeep)];

fn spend_cumulative_upkeep(game: &Game, cx: &SpendCx) -> bool {
    matches!(
        cx.ability_def(game),
        Some(AbilityDef::TriggeredAbility { effects, .. })
            if effects.iter().any(|effect| matches!(effect, EffectDef::CumulativeUpkeepEffect { .. }))
    )
}
