//! Immortal Coil: "If damage would be dealt to you, prevent that damage. Exile a card from your graveyard for each 1
//! damage prevented this way. When there are no cards in your graveyard, you lose the game."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger("ImmortalCoil.ImmortalCoilAbility", "StateTriggeredAbility", graveyard_empty),
    Handler::replacement_d(
        "ImmortalCoil.ImmortalCoilPreventionEffect",
        &[EventType::DamagePlayer],
        applies,
        replace_d,
    ),
];

fn graveyard_empty(game: &Game, item: &StackItem) -> bool {
    game.player(item.controller).graveyard.is_empty()
}

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.player == cx.controller
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented <= 0 {
        return Some(false);
    }
    let gy = game.player(cx.controller).graveyard.clone();
    if gy.is_empty() {
        return Some(false);
    }
    let count = (prevented as usize).min(gy.len());
    let chosen = if count == gy.len() {
        gy
    } else {
        choose_cards(
            game,
            d,
            cx.controller,
            &gy,
            &gy,
            count,
            count,
            "cards from your graveyard to exile",
        )?
    };
    for card in chosen {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(false)
}
