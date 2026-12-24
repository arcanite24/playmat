//! Spirit of Resilience: "Whenever one or more cards leave your graveyard, put a +1/+1 counter on this creature,
//! then you may have this creature become a copy of an artifact or creature card from among those cards until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SpiritOfResilience.SpiritOfResilienceTrigger",
        "new ZoneChangeBatchTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), Zone.GRAVEYARD, null, StaticFilters.FILTER_CARD, TargetController.YOU, true)",
        any_batch,
    ),
    Handler::effect("SpiritOfResilience.SpiritOfResilienceCopyEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let candidates: Vec<ObjId> = cx
        .item
        .batch
        .iter()
        .filter_map(|&(id, zcc, _)| {
            if game.obj(id).zcc == zcc
                && !game.obj(id).token
                && (game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Creature))
            {
                Some(id)
            } else {
                None
            }
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let msg = format!(
        "Have {} become a copy of an artifact or creature card from among those cards?",
        log::object(game, src)
    );
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "card to copy")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let copy_def = game.obj(card).copiable();
    become_copy_until_end_of_turn(game, src, copy_def);
    Some(())
}
