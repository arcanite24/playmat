//! Ugluk of the White Hand: "Whenever another creature you control dies, put a +1/+1 counter on Ugluk of the White
//! Hand. If that creature was a Goblin or Orc, put two +1/+1 counters on Ugluk instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UglukOfTheWhiteHand.UglukOfTheWhiteHandEffect", apply)];

/// Checks whether the dead creature (permanent or LKI) was a Goblin or Orc.
fn was_goblin_or_orc(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    let def = o.lki_def.as_ref().unwrap_or(&o.def);
    if def.all_creature_types {
        return true;
    }
    if def.subtypes.iter().any(|s| s == "Goblin" || s == "Orc") {
        return true;
    }
    if o.creature_types.as_ref().is_some_and(|ts| ts.iter().any(|s| s == "Goblin" || s == "Orc")) {
        return true;
    }
    if o.chosen_type.as_deref().is_some_and(|s| s == "Goblin" || s == "Orc") {
        return true;
    }
    game.subtypes_while_there
        .iter()
        .any(|(x, zcc, t)| *x == id && (*zcc == o.zcc || *zcc + 1 == o.zcc) && (t == "Goblin" || t == "Orc"))
}

/// Puts one +1/+1 counter on Ugluk, or two if the creature that died was a Goblin or Orc.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let goblin_or_orc = cx.obj(0).is_some_and(|id| was_goblin_or_orc(game, id));
    let amount = if goblin_or_orc { 2 } else { 1 };
    add_counters_by(game, cx.source_id(), "+1/+1", amount, Some(cx.controller()));
    Some(())
}
