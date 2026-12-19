//! Unctus, Grand Metatect:
//! - "Other blue creatures you control have 'Whenever this creature becomes tapped, draw a card, then discard a card.'"
//! - "Other artifact creatures you control get +1/+1."
//! - "{U/P}: Until end of turn, target creature you control becomes a blue artifact in addition to its other colors and
//!   types. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnctusGrandMetatect.UnctusGrandMetatectEffect", apply)];

/// Adds the artifact card type (Layer 4) and blue color (Layer 5, retained alongside existing colors) to the target
/// creature until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let old = game.obj(target).def.clone();
    let mut def = (*old).clone();
    if !def.types.contains(&CardType::Artifact) {
        def.types.push(CardType::Artifact);
    }
    let zcc = {
        let o = game.obj_mut(target);
        if o.until_end_of_turn_def.is_none() {
            o.until_end_of_turn_def = Some(old);
        }
        o.def = Arc::new(def);
        o.zcc
    };
    game.color_overrides.push((target, zcc, vec![Color::U], true, true));
    Some(())
}
