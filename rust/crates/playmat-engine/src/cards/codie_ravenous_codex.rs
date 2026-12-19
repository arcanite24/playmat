//! Codie, Ravenous Codex: "Whenever you cast a prepared spell, copy it. You may choose new targets for the copy.
//! {W}{U}{B}{R}{G}, {T}: Each creature you control becomes prepared."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("CodieRavenousCodex.PreparedSpellPredicate", is_prepared_spell),
    Handler::effect("CodieRavenousCodex.CodieRavenousCodexPrepareEffect", prepare_all),
];

/// `PreparedSpellPredicate.INSTANCE`: a spell on the stack cast from a prepared copy.
fn is_prepared_spell(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Stack && o.prepared_for.is_some()
}

/// Calls `become_prepared` on each active creature you control on the battlefield.
fn prepare_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    for c in creatures {
        become_prepared(game, c);
    }
    Some(())
}
