//! Saruman of Many Colors: "Ward -- Discard an enchantment, instant, or sorcery card.
//! Whenever you cast your second spell each turn, each opponent mills two cards. When one or more cards are milled
//! this way, exile target enchantment, instant, or sorcery card with equal or lesser mana value than that spell from
//! an opponent's graveyard. Copy the exiled card. You may cast the copy without paying its mana cost."

use super::*;
use crate::card::{Cmp, Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("SarumanOfManyColors.SarumanOfManyColorsEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut any_milled = false;
    for opp in game.opponents_of(you) {
        if !mill_cards(game, opp, 2).is_empty() {
            any_milled = true;
        }
    }
    if !any_milled {
        return Some(());
    }
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    let o = game.obj(spell);
    let spell_mv = o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32;
    let filter = Filter(vec![
        Pred::Owner { who: "opponent".into() },
        Pred::Mv { cmp: Cmp::OrLess, n: spell_mv },
        Pred::Or {
            xs: vec![
                Pred::Type { t: CardType::Enchantment },
                Pred::Type { t: CardType::Instant },
                Pred::Type { t: CardType::Sorcery },
            ],
        },
    ]);
    let target = TargetDef::TargetCardInGraveyard {
        filter,
        min: 1,
        max: 1,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    let delayed = Delayed {
        rule: "When one or more cards are milled this way, exile target enchantment, instant, or sorcery card with equal or lesser mana value than that spell from an opponent's graveyard. Copy the exiled card. You may cast the copy without paying its mana cost.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetCardCopyAndCastEffect { no_mana: true, optional: true }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
