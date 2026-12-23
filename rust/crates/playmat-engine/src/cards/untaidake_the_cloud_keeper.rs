//! Untaidake, the Cloud Keeper: "{T}, Pay 2 life: Add {C}{C}. Spend this mana only to cast legendary spells."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("UntaidakeTheCloudKeeper.LegendarySpellManaBuilder", legendary_spell)];

fn legendary_spell(game: &Game, cx: &SpendCx) -> bool {
    cx.spell() && game.has_supertype(cx.on, "LEGENDARY")
}
