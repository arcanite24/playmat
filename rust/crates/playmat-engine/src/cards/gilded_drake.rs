//! Gilded Drake: "When Gilded Drake enters the battlefield, exchange control of Gilded Drake and up to one target
//! creature an opponent controls. If you don't make an exchange, sacrifice Gilded Drake."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("GildedDrake.GildedDrakeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0).filter(|&t| game.obj(t).zone == Zone::Battlefield) else {
        sacrifice(game, src);
        return if d.stopped() { None } else { Some(()) };
    };
    let (a, b) = (game.obj(src).controller, game.obj(target).controller);
    if a == b {
        sacrifice(game, src);
        return if d.stopped() { None } else { Some(()) };
    }
    for (o, to, before) in [(src, b, a), (target, a, b)] {
        let zcc = game.obj(o).zcc;
        game.control_changes.push(ControlChange { target: o, zcc, to, before, until: ControlUntil::Forever });
        set_controller(game, o, to);
    }
    refresh_control(game);
    Some(())
}
