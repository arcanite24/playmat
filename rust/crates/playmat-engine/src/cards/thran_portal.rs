//! Thran Portal: "As Thran Portal enters the battlefield, choose a basic land type." (adds the chosen basic land
//! subtype to Thran Portal as it enters)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThranPortal.ThranPortalAddSubtypeEnteringEffect", apply)];

/// Reads the basic land type chosen by `ChooseBasicLandTypeEffect` from `obj.info`.
fn chosen_land_type(game: &Game, source: ObjId) -> Option<&'static str> {
    let (_, val) = game.obj(source).info.iter().find(|(k, _)| k == "chosen color")?;
    let text = val.strip_prefix("<font color = 'blue'>").unwrap_or(val);
    let text = text.strip_suffix("</font>").unwrap_or(text);
    let land = text.strip_prefix("Chosen basic land type: ")?;
    ["Plains", "Island", "Swamp", "Mountain", "Forest"].into_iter().find(|t| *t == land)
}

/// Adds the chosen basic land type subtype to the entering Thran Portal.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(chosen) = chosen_land_type(game, src) else { return Some(()) };
    let mut def = (*game.obj(src).def).clone();
    if !def.subtypes.iter().any(|s| s == chosen) {
        def.subtypes.push(chosen.to_string());
        let o = game.obj_mut(src);
        if o.printed_def.is_none() {
            o.printed_def = Some(o.def.clone());
        }
        o.def = Arc::new(def);
    }
    Some(())
}
