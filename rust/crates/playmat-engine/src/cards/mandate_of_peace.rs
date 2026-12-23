//! Mandate of Peace: "Cast this spell only during combat. Your opponents can't cast spells this turn. End the
//! combat phase."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule(
        "MandateOfPeace.MandateOfPeaceOpponentsCantCastSpellsEffect",
        Rule::CantCast(opponents_cant_cast),
    ),
    Handler::effect("MandateOfPeace.MandateOfPeaceEndCombatEffect", end_combat),
];

fn opponents_cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    cx.opponent(seat)
}

fn end_combat(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let ids: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).attacking.is_some() || !game.obj(id).blocking.is_empty())
        .collect();
    for id in ids {
        remove_from_combat(game, id);
    }
    game.combat_groups.clear();
    let items: Vec<StackItem> = Arc::make_mut(&mut game.stack).drain(..).collect();
    for item in items {
        if item.ability.is_none() && game.obj(item.card).zone == Zone::Stack {
            game.move_to(item.card, Zone::Exile);
        }
    }
    game.step = Some(Step::EndCombat);
    Some(())
}
