//! Green Slime: "Flash. When Green Slime enters the battlefield, counter target activated or triggered ability from an
//! artifact or enchantment source. If a permanent's ability is countered this way, destroy that permanent. Foretell
//! {G}."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GreenSlime.GreenSlimeEffect", apply),
    Handler::predicate("GreenSlime.GreenSlimePredicate", from_artifact_or_enchantment),
];

fn from_artifact_or_enchantment(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Enchantment)
}

/// Counters the targeted activated or triggered ability on the stack; if its source permanent still exists, destroys
/// that permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let Some(idx) =
        game.stack.iter().rposition(|i| i.card == target && (i.ability.is_some() || i.delayed.is_some()))
    else {
        return Some(());
    };
    let source_zcc = {
        let item = &game.stack[idx];
        item.ability.map(|(_, z)| z).or_else(|| item.delayed.as_ref().map(|dl| dl.source_zcc))
    };
    Arc::make_mut(&mut game.stack).remove(idx);
    let obj = game.obj(target);
    let same_perm = obj.zone == Zone::Battlefield && source_zcc.is_none_or(|z| obj.zcc == z);
    if same_perm {
        destroy(game, target);
    }
    Some(())
}
