//! Rampaging Growth: "Search your library for a basic land card, put it onto the battlefield, then shuffle. Until end
//! of turn, that land becomes a 4/3 Insect creature with reach and haste. It's still a land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RampagingGrowth.RampagingGrowthEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND_A"])
    .effects(&[
        "new BecomesCreatureTargetEffect(new CreatureToken(4, 3, \"\", SubType.INSECT).withAbility(ReachAbility.getInstance()).withAbility(HasteAbility.getInstance()), false, true, Duration.EndOfTurn)",
    ])];

/// Searches for a basic land card, puts it onto the battlefield, animates it until end of turn, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let [filter] = cx.filters else { return Some(()) };
    let [becomes] = cx.effects else { return Some(()) };
    let you = cx.controller();
    let found = search_library(game, d, you, filter, 1, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        let before_zcc = game.obj(card).zcc;
        if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield && game.obj(card).zcc != before_zcc {
            cx.run_on(game, d, std::slice::from_ref(becomes), vec![Target::Obj(card)]);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
