//! The Grim Captain's Locker: "{T}: Surveil 1. {T}: Until end of turn, each creature card in your graveyard gains
//! 'Escape -- {3}{B}, Exile four other cards from your graveyard.'"

use super::*;
use crate::card::{Filter, ManaCost, Pred};

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "TheGrimCaptainsLocker.TheGrimCaptainsLockerEffect",
    AsThough::PlayThen(can_escape, mark_escaped),
)];

fn can_escape(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != seat {
        return None;
    }
    if !face.types.contains(&CardType::Creature) || face.is(CardType::Land) {
        return None;
    }
    let mana = ManaCost::parse("{3}{B}").ok()?;
    let exile = CostDef::ExileFromGraveCost { amount: 4, filter: Filter(vec![Pred::Another]) };
    if !can_pay_cost(game, seat, id, &exile) {
        return None;
    }
    Some(PlayWay { mana: Some(mana), costs: vec![exile] })
}

fn mark_escaped(
    game: &mut Game,
    _d: &mut dyn Decider,
    _source: ObjId,
    _controller: Seat,
    spell: ObjId,
) -> Option<()> {
    game.obj_mut(spell).escaped = true;
    Some(())
}
