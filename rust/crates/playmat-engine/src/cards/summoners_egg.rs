//! Summoner's Egg: "Imprint - When Summoner's Egg enters the battlefield, you may exile a card from your hand face
//! down. When Summoner's Egg dies, turn the exiled card face up. If it's a creature card, put it onto the battlefield
//! under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SummonersEgg.SummonersEggImprintEffect", imprint),
    Handler::effect("SummonersEgg.SummonersEggPutOntoBattlefieldEffect", hatch),
];

fn imprint(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.face_down = true;
        o.exiled_face_down = true;
        o.exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

fn hatch(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let Some((_, _, card)) = game
        .exiled_for_source
        .iter()
        .find(|&&(s, z, c)| s == src && z == zcc && game.obj(c).zone == Zone::Exile)
        .copied()
    else {
        return Some(());
    };
    {
        let o = game.obj_mut(card);
        o.face_down = false;
        o.exiled_face_down = false;
    }
    if game.has_type(card, CardType::Creature) {
        enter_battlefield(game, d, card, you, false);
    }
    (!d.stopped()).then_some(())
}
