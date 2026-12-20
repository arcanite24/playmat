//! Death's Caress: "Destroy target creature. If that creature was a Human, you gain life equal to its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeathsCaress.DeathsCaressEffect", apply)];

/// Uses last known information of the targeted creature (or live state if it survived) to check whether it was a
/// Human; if so, the controller gains life equal to its toughness.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(c) = cx.obj(0) else { return Some(()) };
    let ob = game.obj(c);
    let (is_human, toughness) = if ob.zone == Zone::Battlefield {
        (game.has_subtype(c, "Human"), game.power_toughness(c).1)
    } else {
        let def = ob.lki_def.as_ref().unwrap_or(&ob.def);
        let old_zcc = ob.zcc.saturating_sub(1);
        let human = def.subtypes.iter().any(|s| s == "Human")
            || (def.all_creature_types && !crate::card::NON_CREATURE_TYPES.contains(&"Human"))
            || game
                .subtypes_until_eot
                .iter()
                .chain(&game.subtypes_while_there)
                .any(|(id, z, s)| *id == c && *z == old_zcc && s == "Human");
        (human, ob.toughness_lki.unwrap_or(def.toughness))
    };
    if is_human && toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}
