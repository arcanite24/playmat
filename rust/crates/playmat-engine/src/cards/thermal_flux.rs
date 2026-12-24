//! Thermal Flux: "Choose one -- Target nonsnow permanent becomes snow until end of turn. Draw a card at the
//! beginning of the next turn's upkeep. Or target snow permanent isn't snow until end of turn. Draw a card at the
//! beginning of the next turn's upkeep."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ThermalFlux.ThermalFluxEffect", apply).args(&["bool"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(id) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(id).zone != Zone::Battlefield {
        return Some(());
    }
    let add_snow = cx.args.first().is_some_and(|a| a.trim() == "true");
    let ob = game.obj_mut(id);
    let old = ob.def.clone();
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old.clone());
    }
    let mut def = (*old).clone();
    if add_snow {
        if !def.supertypes.iter().any(|s| s == "SNOW") {
            def.supertypes.push("SNOW".into());
        }
    } else {
        def.supertypes.retain(|s| s != "SNOW");
    }
    ob.def = Arc::new(def);
    Some(())
}
