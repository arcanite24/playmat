//! Screams from Within: "Enchant creature. Enchanted creature gets -1/-1. When enchanted creature dies, return
//! Screams from Within from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScreamsFromWithin.ScreamsFromWithinEffect", apply)];

/// Returns this Aura from your graveyard to the battlefield if at least one legal creature can be enchanted by it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let aura = cx.source_id();
    let o = game.obj(aura);
    if o.zone != Zone::Graveyard
        || (o.zcc != cx.source.1 && o.zcc != cx.source.1 + 1)
        || !game.player(you).graveyard.contains(&aura)
    {
        return Some(());
    }
    let Some(tdef) = o.def.spell.targets.first().cloned() else {
        return Some(());
    };
    let has_legal = game.battlefield.iter().copied().any(|perm| {
        game.has_type(perm, CardType::Creature)
            && target_legal(game, you, &tdef, Some(aura), Target::Obj(perm), game.obj(perm).zcc)
    });
    if has_legal {
        enter_battlefield(game, d, aura, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
