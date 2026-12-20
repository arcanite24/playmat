//! Demonic Junker: "When this Vehicle enters, for each player, destroy up to one target creature that player
//! controls. If a creature you controlled was destroyed this way, put two +1/+1 counters on this Vehicle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DemonicJunker.DemonicJunkerEffect", apply)];

/// Destroy each targeted creature (one target group per player); if any destroyed creature was controlled by you,
/// put two +1/+1 counters on this Vehicle
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut destroyed_yours = false;
    for i in 0..cx.legal.len() {
        for o in cx.objs(i) {
            if game.obj(o).zone != Zone::Battlefield {
                continue;
            }
            let yours = game.obj(o).controller == you;
            destroy_with(game, o, true);
            if game.obj(o).zone != Zone::Battlefield && yours {
                destroyed_yours = true;
            }
        }
    }
    if destroyed_yours && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", 2, Some(you));
    }
    Some(())
}
