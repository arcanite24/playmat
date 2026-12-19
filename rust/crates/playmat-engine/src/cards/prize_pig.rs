//! Prize Pig: "Whenever you gain life, put that many ribbon counters on Prize Pig. Then if there are three or more
//! ribbon counters on Prize Pig, remove those counters and untap it. {T}: Add one mana of any color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrizePig.PrizePigEffect", apply)];

/// Removes all ribbon counters from Prize Pig and untaps it if it has three or more ribbon counters.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let id = cx.source_id();
    if game.obj(id).counter("ribbon") >= 3 {
        let o = game.obj_mut(id);
        o.counters.retain(|(name, _)| name != "ribbon");
        untap_permanent(game, id);
    }
    Some(())
}
