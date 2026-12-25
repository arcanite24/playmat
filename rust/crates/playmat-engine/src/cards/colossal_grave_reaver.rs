//! Colossal Grave-Reaver: "Flying. Whenever this creature enters or attacks, mill three cards. Whenever one or more
//! creature cards are put into your graveyard from your library, put one of them onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ColossalGraveReaver.ColossalGraveReaverTriggeredAbility",
        "new ZoneChangeBatchTriggeredAbility(new ColossalGraveReaverEffect(), Zone.LIBRARY, Zone.GRAVEYARD, StaticFilters.FILTER_CARD_CREATURE, TargetController.YOU, true)",
        any_batch,
    ),
    Handler::effect("ColossalGraveReaver.ColossalGraveReaverEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let in_grave: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Graveyard && game.has_type(c, CardType::Creature))
        .collect();
    let chosen = match in_grave.len() {
        0 => return Some(()),
        1 => in_grave[0],
        _ => {
            let pick = choose_cards(
                game,
                d,
                you,
                &in_grave,
                &in_grave,
                1,
                1,
                "creature card to put onto the battlefield",
            )?;
            let Some(&c) = pick.first() else { return Some(()) };
            c
        }
    };
    put_onto_battlefield(game, d, chosen, you);
    Some(())
}
