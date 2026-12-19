//! Zethi, Arcane Blademaster: "When Zethi, Arcane Blademaster enters, exile up to X target instant cards from your
//! graveyard, where X is the number of times Zethi was kicked. Put a kick counter on each of them."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ZethiArcaneBlademaster.ZethiArcaneBlademasterExileEffect", apply)];

/// Exiles the targeted instant cards from your graveyard, then puts a kick counter on each card exiled this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards = cx.objs(0);
    if cards.is_empty() {
        return Some(());
    }
    let you = cx.controller();
    let mut exiled = Vec::new();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                exiled.push(c);
            }
        }
    }
    for c in exiled {
        add_counters_by(game, c, "kick", 1, Some(you));
    }
    Some(())
}
