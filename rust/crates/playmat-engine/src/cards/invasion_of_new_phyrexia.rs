//! Invasion of New Phyrexia // Teferi Akosa of Zhalfir:
//! "-3: Tap any number of untapped creatures you control. When you do, shuffle target nonland permanent an opponent
//! controls with mana value X or less into its owner's library, where X is the number of creatures tapped this way."

use super::*;
use crate::card::{Cmp, Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] =
    &[Handler::effect("InvasionOfNewPhyrexia.TeferiAkosaOfZhalfirEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let untapped: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Creature) && !o.tapped
        })
        .collect();
    let mut count = 0i32;
    if !untapped.is_empty() {
        let chosen = choose_cards_rounds(game, d, you, &untapped, 0, usize::MAX)?;
        for perm in chosen {
            if game.obj(perm).zone == Zone::Battlefield && !game.obj(perm).tapped {
                tap(game, perm);
                count += 1;
            }
        }
    }
    let filter = Filter(vec![
        Pred::Not { x: Box::new(Pred::Type { t: CardType::Land }) },
        Pred::Controller { who: "opponent".into() },
        Pred::Mv { cmp: Cmp::OrLess, n: count },
    ]);
    let delayed = Delayed {
        rule: "shuffle target nonland permanent an opponent controls with mana value X or less into its owner's library, where X is the number of creatures tapped this way".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ShuffleIntoLibraryTargetEffect { optional: false }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter,
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
