//! Calibrated Blast: "Reveal cards from the top of your library until you reveal a nonland card. Put the
//! revealed cards on the bottom of your library in a random order. When you reveal a nonland card this way,
//! this spell deals damage equal to that card's mana value to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CalibratedBlast.CalibratedBlastEffect", apply)];

/// Reveals from top of library until a nonland card is found, fires the reflexive damage trigger for its mana
/// value, then puts all revealed cards on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    let mut revealed = Vec::new();
    for card in library {
        revealed.push(card);
        if game.obj(card).is(CardType::Land) {
            continue;
        }
        let mv = game.obj(card).def.mana_value() as i32;
        let delayed = Delayed {
            rule: "When you reveal a nonland card this way, {this} deals damage equal to that card's mana value to any target."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::DamageTargetEffect { amount: Amount::Fixed(mv) }],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: vec![TargetDef::TargetAnyTarget {
                min: 1,
                max: 1,
                another: false,
                not_first: false,
                distribute: None,
                x_count: false,
                count: None,
            }],
            condition: None,
        };
        game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
        break;
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
        });
        if !put_on_library(game, d, you, &revealed, false, false) {
            return None;
        }
    }
    Some(())
}
