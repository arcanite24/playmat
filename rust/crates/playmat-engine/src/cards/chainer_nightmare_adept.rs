//! Chainer, Nightmare Adept: "Discard a card: You may cast a creature spell from your graveyard this turn. Activate
//! only once each turn. Whenever a nontoken creature you control enters, if you didn't cast it from your hand, it
//! gains haste until your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though(
        "ChainerNightmareAdept.ChainerNightmareAdeptContinuousEffect",
        AsThough::Play(play_one_creature_gy),
    )
    .on_start(record_gy_creature_casts),
    Handler::trigger(
        "ChainerNightmareAdept.ChainerNightmareAdeptTriggeredAbility",
        "new EntersBattlefieldControlledTriggeredAbility(Zone.BATTLEFIELD, new GainAbilityTargetEffect(HasteAbility.getInstance(), Duration.UntilYourNextTurn), StaticFilters.FILTER_CREATURE_NON_TOKEN, false, SetTargetPointer.PERMANENT)",
        not_cast_from_hand,
    ),
];

fn gy_creature_cast_count(game: &Game, seat: Seat) -> u32 {
    game.watch
        .spells
        .iter()
        .filter(|s| s.caster == seat && s.from == Some(Zone::Graveyard) && s.creature)
        .count() as u32
}

/// Captures how many creature spells the controller has already cast from their graveyard this turn.
fn record_gy_creature_casts(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let count = gy_creature_cast_count(game, cx.controller);
    Some(vec![(Target::Player(cx.controller), count)])
}

fn play_one_creature_gy(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Graveyard || game.obj(id).owner != seat {
        return None;
    }
    if !face.is(CardType::Creature) || face.is(CardType::Land) {
        return None;
    }
    let Some(&(_, before)) = cx.targets.first() else {
        return None;
    };
    if gy_creature_cast_count(game, seat) != before {
        return None;
    }
    Some(PlayWay::default())
}

fn not_cast_from_hand(game: &Game, item: &StackItem) -> bool {
    item.entering.is_some_and(|e| game.obj(e).cast_from != Some(Zone::Hand))
}
