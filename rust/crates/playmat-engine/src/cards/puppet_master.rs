//! Puppet Master: "When enchanted creature dies, return that card to its owner's hand. If that card is returned to its
//! owner's hand this way, you may pay {U}{U}{U}. If you do, return Puppet Master to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PuppetMaster.PuppetMasterEffect", apply)];

/// Returns the dead enchanted creature card to its owner's hand; if it moved to hand, offers paying {U}{U}{U} to
/// return Puppet Master from the graveyard to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets = cx.objs(0);
    if targets.is_empty() {
        return Some(());
    }
    for &c in &targets {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    if !targets.iter().any(|&c| !game.obj(c).token && game.obj(c).zone == Zone::Hand) {
        return Some(());
    }
    let src = cx.source_id();
    let in_graveyard = {
        let o = game.obj(src);
        o.zone == Zone::Graveyard && (o.zcc == cx.source.1 || o.zcc == cx.source.1 + 1)
    };
    if !in_graveyard {
        return Some(());
    }
    let msg = format!("Pay {{U}}{{U}}{{U}} to return {} to its owner's hand?", log::object(game, src));
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let cost = ManaCost::parse("{U}{U}{U}").unwrap();
    if pay_mana(game, d, you, &cost) && game.obj(src).zone == Zone::Graveyard {
        game.move_to(src, Zone::Hand);
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
