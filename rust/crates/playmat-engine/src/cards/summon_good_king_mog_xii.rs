//! Summon: Good King Mog XII: "II, III - Whenever you cast a noncreature spell this turn, create a token that's a
//! copy of a non-Saga token you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SummonGoodKingMogXII.SummonGoodKingMogXIITriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new SummonGoodKingMogXIIEffect(), StaticFilters.FILTER_SPELL_A_NON_CREATURE, false)",
        any_batch,
    ),
    Handler::effect("SummonGoodKingMogXII.SummonGoodKingMogXIIEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && o.token && !game.has_subtype(id, "Saga")
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &candidates,
        &candidates,
        1,
        1,
        "Choose a non-Saga token you control to copy",
    )?;
    if let Some(&perm) = chosen.first() {
        if game.obj(perm).zone == Zone::Battlefield {
            token_copy(game, d, perm, you, None);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
