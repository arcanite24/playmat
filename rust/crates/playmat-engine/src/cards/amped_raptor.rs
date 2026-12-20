//! Amped Raptor: "When Amped Raptor enters the battlefield, you get {E}{E}. Then if you cast it from your hand, exile
//! cards from the top of your library until you exile a nonland card. You may cast that card by paying an amount of
//! {E} equal to its mana value rather than paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AmpedRaptor.AmpedRaptorEffect", apply)];

/// Exiles cards from the top of your library until a nonland card is exiled, then lets you cast that card by paying
/// energy equal to its mana value instead of its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut hit = None;
    while let Some(card) = game.player(you).library.first().copied() {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile && !game.has_type(card, CardType::Land) {
            hit = Some(card);
            break;
        }
    }
    let Some(card) = hit else { return Some(()) };
    let full = game.obj(card).def.clone();
    let can_front = !full.is(CardType::Land);
    let back_nonland = full.back.as_ref().filter(|b| !b.is(CardType::Land)).cloned();
    if !can_front && back_nonland.is_none() {
        return Some(());
    }
    let msg = format!("Cast spell by paying energy instead of mana ({})?", game.obj(card).name());
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let mv = if can_front {
        full.mana_value() as i32
    } else if let Some(back) = &back_nonland {
        back.mana_value() as i32
    } else {
        return Some(());
    };
    if energy(game, you) < mv {
        return Some(());
    }
    let before = game.clone();
    if !can_front {
        if let Some(back) = back_nonland {
            let o = game.obj_mut(card);
            o.front = Some(full);
            o.def = back;
        }
    }
    game.cast_permit = Some((
        card,
        PlayWay {
            mana: Some(crate::card::ManaCost::default()),
            costs: vec![CostDef::PayEnergyCost { amount: mv }],
        },
    ));
    if !cast_free(game, d, you, card) {
        *game = before;
    }
    game.cast_permit = None;
    if d.stopped() {
        return None;
    }
    Some(())
}
