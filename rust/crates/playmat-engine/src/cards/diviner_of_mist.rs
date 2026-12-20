//! Diviner of Mist: "Whenever this creature attacks, mill four cards. You may cast an instant or sorcery spell from your graveyard with mana value 4 or less without paying its mana cost. If that spell would be put into your graveyard, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DivinerOfMist.DivinerOfMistEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let top: Vec<ObjId> = game.player(controller).library.iter().take(4).copied().collect();
    note(game, crate::state::EventKind::Milled, Some(controller), None, None, top.len() as i32);
    for c in top {
        game.move_to(c, Zone::Graveyard);
    }
    let filter = Filter::of(vec![
        Pred::Or {
            xs: vec![
                Pred::Type { t: CardType::Instant },
                Pred::Type { t: CardType::Sorcery },
            ],
        },
        Pred::Mv { cmp: crate::card::Cmp::OrLess, n: 4 },
    ]);
    let gy = game.player(controller).graveyard.clone();
    let prev_stack_len = game.stack.len();
    if !cast_one_for_free_from(game, d, controller, cx.source_id(), &filter, &gy) {
        return None;
    }
    if game.stack.len() > prev_stack_len {
        for item in game.stack.iter().skip(prev_stack_len) {
            if item.ability.is_none()
                && item.delayed.is_none()
                && gy.contains(&item.card)
                && !game.exile_if_graveyard.contains(&item.card)
            {
                game.exile_if_graveyard.push(item.card);
            }
        }
    }
    Some(())
}
