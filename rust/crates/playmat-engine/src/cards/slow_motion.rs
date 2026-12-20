//! Slow Motion: "Enchant creature. At the beginning of the upkeep of enchanted creature's controller, that player
//! sacrifices that creature unless they pay {2}. When Slow Motion is put into a graveyard from the battlefield, return
//! Slow Motion to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SlowMotion.SacrificeEquipedUnlessPaysEffect", apply)];

/// Asks the enchanted creature's controller to pay `{2}`; sacrifices that creature if they decline or fail to pay.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(attached) = game.attached(src) else { return Some(()) };
    if game.obj(attached).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(attached).controller;
    let name = game.obj(attached).name().to_string();
    let msg = format!("Pay {{2}}? (Or {name} will be sacrificed.)");
    let paid = if choose_use(game, d, ctrl, &msg)? {
        let cost = ManaCost::parse("{2}").ok()?;
        let ok = pay_mana(game, d, ctrl, &cost);
        if d.stopped() {
            return None;
        }
        ok
    } else {
        false
    };
    if !paid {
        sacrifice(game, attached);
    }
    Some(())
}
