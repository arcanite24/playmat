//! Ecstatic Beauty: "Exile the top three cards of your library. You may play those cards until end of turn. Put four
//! time counters on each of those cards that has suspend. Suspend 4 - {R}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EcstaticBeauty.EcstaticBeautyEffect", apply)];

/// Exiles the top three cards of the controller's library, makes them playable until end of turn, and puts four time
/// counters on each exiled card that has suspend.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let turn = game.turn;
    let top: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    for &c in &top {
        game.move_to(c, Zone::Exile);
    }
    for c in top {
        if game.obj(c).zone != Zone::Exile {
            continue;
        }
        let has_suspend = {
            let o = game.obj_mut(c);
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.may_play_if = None;
            o.def.abilities.iter().any(|a| matches!(a, AbilityDef::SuspendAbility { .. }))
        };
        if has_suspend {
            add_counters_by(game, c, "time", 4, Some(you));
            game.obj_mut(c).suspended = true;
        }
    }
    Some(())
}
