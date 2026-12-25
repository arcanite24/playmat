//! Sword of the Ages: "{T}, Sacrifice Sword of the Ages and any number of creatures you control: Sword of the Ages
//! deals X damage to any target, where X is the total power of the creatures sacrificed this way, then exile Sword of
//! the Ages and those creature cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SwordOfTheAges.SwordOfTheAgesEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let total_power = cx.item.sacrificed_stats[0];
    if total_power > 0 {
        if let Some(to) = cx.target(0) {
            let valid = match to {
                Target::Player(p) => !game.player(p).lost,
                Target::Obj(o) => game.obj(o).zone == Zone::Battlefield,
            };
            if valid {
                deal_damage(game, src, to, total_power, false);
            }
        }
    }
    let mut to_exile: Vec<ObjId> = Vec::new();
    if !game.obj(src).token && !matches!(game.obj(src).zone, Zone::Exile | Zone::Outside) {
        to_exile.push(src);
    }
    for &c in &cx.item.sacrificed {
        if c != src && !game.obj(c).token && !matches!(game.obj(c).zone, Zone::Exile | Zone::Outside) {
            to_exile.push(c);
        }
    }
    for c in to_exile {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}
