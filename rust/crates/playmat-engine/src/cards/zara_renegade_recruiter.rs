//! Zara, Renegade Recruiter: "Whenever Zara, Renegade Recruiter attacks, look at defending player's hand. You may put
//! a creature card from it onto the battlefield under your control tapped and attacking that player or a planeswalker
//! they control. Return that creature to its owner's hand at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZaraRenegadeRecruiter.ZaraRenegadeRecruiterEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(defending) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(defending).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.obj(c).is(CardType::Creature)).collect();
    let chosen = choose_cards(game, d, you, &hand, &creatures, 0, 1, "")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let pws: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == defending
                && !game.obj(id).phased_out
                && game.has_type(id, CardType::Planeswalker)
        })
        .collect();
    let (defender, pw) = if pws.is_empty() {
        (defending, None)
    } else {
        loop {
            match ask(
                game,
                d,
                you,
                &Query::Target { players: vec![defending], objs: pws.clone(), required: true },
            ) {
                Answer::Player(p) if p == defending => break (defending, None),
                Answer::Obj(o) if pws.contains(&o) => break (defending, Some((o, game.obj(o).zcc))),
                Answer::Stop => return None,
                _ => {
                    if d.stopped() {
                        return None;
                    }
                }
            }
        }
    };
    sneak_enters(game, card, you, defender, pw);
    let card_zcc = game.obj(card).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return that creature to its owner's hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, card_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
