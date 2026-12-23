//! Brotherhood Headquarters: "Add one mana of any color. Spend this mana only to cast an Assassin spell or a spell
//! that has freerunning, or to activate an ability of an Assassin source."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("BrotherhoodHeadquarters.BrotherhoodHeadquartersManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    let o = game.obj(cx.on);
    if cx.spell() {
        game.has_subtype(cx.on, "Assassin")
            || o.def.abilities.iter().any(|a| {
                matches!(
                    a,
                    AbilityDef::AlternativeCostSourceAbility {
                        condition: Some(Condition::Freerunning),
                        ..
                    }
                )
            })
    } else {
        game.has_subtype(cx.on, "Assassin")
    }
}
