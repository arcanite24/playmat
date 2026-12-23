//! Disruptor Flute: "Flash. As Disruptor Flute enters the battlefield, choose a card name. Spells with the chosen name
//! cost {3} more to cast. Activated abilities of sources with the chosen name can't be activated unless they're mana
//! abilities."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "DisruptorFlute.DisruptorFluteCostIncreaseEffect",
        CostKind::Increase,
        spell_matches_chosen,
        increase_by_3,
    ),
    Handler::rule("DisruptorFlute.DisruptorFluteCostEffect", Rule::CantActivate(cant_activate_chosen)),
];

fn chosen_name(game: &Game, source: ObjId) -> Option<&str> {
    game.names_chosen.iter().rev().find(|(s, _)| *s == source).map(|(_, n)| n.as_str())
}

fn spell_matches_chosen(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() {
        return false;
    }
    let Some(name) = chosen_name(game, cx.source) else { return false };
    !name.is_empty() && of.face.name.eq_ignore_ascii_case(name)
}

fn increase_by_3(_game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    cost.generic += 3;
}

fn cant_activate_chosen(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _index: usize) -> bool {
    let Some(name) = chosen_name(game, cx.source) else { return false };
    !name.is_empty() && game.obj(id).name().eq_ignore_ascii_case(name)
}
