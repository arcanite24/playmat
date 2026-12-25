//! Channel Harm: "Prevent all damage that would be dealt to you and permanents you control this turn by sources you
//! don't control. If damage is prevented this way, you may have Channel Harm deal that much damage to target
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ChannelHarm.ChannelHarmEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace_d,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let to_you_or_yours = match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|t| game.obj(t).controller == cx.controller),
        _ => false,
    };
    if !to_you_or_yours {
        return false;
    }
    let Some(dmg_src) = ev.source else { return false };
    let o = game.obj(dmg_src);
    if matches!(o.zone, Zone::Battlefield | Zone::Stack) {
        o.controller != cx.controller
    } else {
        o.owner != cx.controller
    }
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(target) = cx.target_obj(game, 0) {
            if game.obj(target).zone == Zone::Battlefield {
                let msg = format!("Have {prevented} damage dealt to {}?", game.obj(target).def.name);
                if choose_use(game, d, cx.controller, &msg)? {
                    deal_damage(game, cx.source, Target::Obj(target), prevented, false);
                }
            }
        }
    }
    Some(false)
}
