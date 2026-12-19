//! Prowl, Stoic Strategist: "Whenever Prowl attacks, exile up to one other target tapped creature or Vehicle. For as
//! long as that card remains exiled, its owner may play it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ProwlStoicStrategist.ProwlStoicStrategistExileEffect", apply)];

/// Exiles the targeted creature or Vehicle into this permanent's exile zone and lets its owner play it while exiled.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(perm).owner;
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).token || game.obj(perm).zone != Zone::Exile {
        return Some(());
    }
    let (src, zcc) = cx.source;
    {
        let o = game.obj_mut(perm);
        o.exiled_with = Some((src, zcc));
        o.may_play = Some((owner, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.cast_only = false;
    }
    game.exiled_for_source.push((src, zcc, perm));
    Some(())
}
