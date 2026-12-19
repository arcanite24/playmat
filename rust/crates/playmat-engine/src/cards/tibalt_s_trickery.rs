//! Tibalt's Trickery: "Counter target spell. Choose 1, 2, or 3 at random. Its controller mills that many cards, then
//! exiles cards from the top of their library until they exile a nonland card with a different name than that spell.
//! They may cast that card without paying its mana cost. Then they put the exiled cards on the bottom of their
//! library in a random order."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TibaltsTrickery.TibaltsTrickeryEffect", apply).effects(&["new CounterTargetEffect()"])];

/// Counters the target spell, chooses 1, 2, or 3 at random, mills that many cards from its controller's library,
/// exiles cards from the top until a nonland card with a different name is exiled, offers a free cast of that card,
/// then puts all cards exiled with this spell on the bottom of that player's library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(controller) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map(|i| i.controller)
    else {
        return Some(());
    };
    let spell_name = game.obj(spell).name().to_string();
    cx.run(game, d, &cx.effects[..1]);

    let random = (game.rng.next_int_bound(3) + 1) as usize;
    if log::kept(game) {
        log::inform(game, format!("{random} was chosen at random"));
    }

    let top: Vec<ObjId> = game.player(controller).library.iter().take(random).copied().collect();
    note(game, EventKind::Milled, Some(controller), None, None, top.len() as i32);
    for c in top {
        game.move_to(c, Zone::Graveyard);
    }

    let source = cx.source_id();
    let src_zcc = cx.source.1;
    let mut hit = None;
    let mut to_exile = Vec::new();
    for c in game.player(controller).library.clone() {
        to_exile.push(c);
        let o = game.obj(c);
        if !o.is(CardType::Land) && o.name() != spell_name {
            hit = Some(c);
            break;
        }
    }
    for c in &to_exile {
        game.move_to(*c, Zone::Exile);
        if game.obj(*c).zone == Zone::Exile {
            game.obj_mut(*c).exiled_with = Some((source, src_zcc));
        }
    }

    if let Some(card) = hit {
        let message = format!("Cast {} for free?", log::object(game, card));
        if choose_use(game, d, controller, &message)? {
            cast_free(game, d, controller, card);
            if d.stopped() {
                return None;
            }
        }
    }

    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|c| game.obj(*c).exiled_with.is_some_and(|(s, _)| s == source))
        .collect();
    if !exiled.is_empty() && !put_cards(game, d, controller, &exiled, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
