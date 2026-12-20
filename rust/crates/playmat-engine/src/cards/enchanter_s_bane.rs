//! Enchanter's Bane: "At the beginning of your end step, target enchantment deals damage equal to its mana value to
//! its controller unless that player sacrifices it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EnchantersBane.EnchantersBaneEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(perm).controller;
    let msg = format!("Sacrifice {}?", log::object(game, perm));
    if choose_use(game, d, ctrl, &msg)? {
        sacrifice(game, perm);
    } else {
        let mv = game.obj(perm).def.mana_value() as i32;
        deal_damage(game, perm, Target::Player(ctrl), mv, false);
    }
    Some(())
}
