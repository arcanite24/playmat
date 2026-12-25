//! Loamcrafter Faun: "When Loamcrafter Faun enters, you may discard one or more land cards. When you do, return up to
//! that many target nonland permanent cards from your graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LoamcrafterFaun.LoamcrafterFaunDiscardEffect", apply)];

/// Lets the controller discard any number of land cards; if one or more are discarded, fires a reflexive trigger to
/// return up to that many target nonland permanent cards from their graveyard to their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let lands: Vec<ObjId> = hand.iter().copied().filter(|c| game.obj(*c).is(CardType::Land)).collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &lands, 0, usize::MAX, &rule)?;
    let mut discarded = 0usize;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, you, c);
            discarded += 1;
        }
    }
    if discarded == 0 {
        return Some(());
    }
    game.discarded_cards();
    let filter = Filter(vec![
        Pred::Owner { who: "you".into() },
        Pred::PermanentCard,
        Pred::Not { x: Box::new(Pred::Type { t: CardType::Land }) },
    ]);
    let target = TargetDef::TargetCardInGraveyard {
        filter,
        min: 0,
        max: discarded,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    let count_word = if discarded == 1 { "one".to_string() } else { log::number(discarded) };
    let delayed = Delayed {
        rule: format!("return up to {} target nonland permanent cards in your graveyard to your hand.", count_word),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
