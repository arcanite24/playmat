//! Face of Divinity: "Enchanted creature gets +2/+2. As long as another Aura is attached to enchanted creature,
//! it has first strike and lifelink."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("FaceOfDivinity.FaceOfDivinityCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield {
        return false;
    }
    let Some((host, host_zcc)) = o.attached_to else {
        return false;
    };
    if game.obj(host).zone != Zone::Battlefield || game.obj(host).zcc != host_zcc {
        return false;
    }
    game.battlefield.iter().copied().any(|id| {
        id != source
            && game.obj(id).attached_to == Some((host, host_zcc))
            && game.has_subtype(id, "Aura")
    })
}
