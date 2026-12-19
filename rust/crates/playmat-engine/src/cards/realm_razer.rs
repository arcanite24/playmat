//! Realm Razer: "When Realm Razer enters the battlefield, exile all lands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RealmRazer.ExileAllEffect", apply)];

/// Exiles all lands on the battlefield into Realm Razer's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let lands: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_type(p, CardType::Land)).collect();
    for land in lands {
        game.move_to(land, Zone::Exile);
        if game.obj(land).zone == Zone::Exile {
            game.obj_mut(land).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, land));
        }
    }
    Some(())
}
