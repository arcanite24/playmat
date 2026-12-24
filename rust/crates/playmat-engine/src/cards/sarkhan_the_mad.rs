//! Sarkhan the Mad: "0: Reveal the top card of your library and put it into your hand. Sarkhan the Mad deals damage
//! to himself equal to that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SarkhanTheMad.SarkhanTheMadRevealAndDrawEffect", apply),
    Handler::effect("SarkhanTheMad.SarkhanTheMadSacEffect", sac_and_dragon).tokens(&["Dragon55Token"]),
    Handler::effect("SarkhanTheMad.SarkhanTheMadDragonDamageEffect", dragons_damage),
];

fn sac_and_dragon(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(target).controller;
    sacrifice(game, target);
    let e = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run_as(game, d, &[e], ctrl);
    if d.stopped() {
        return None;
    }
    Some(())
}

fn dragons_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.target(0) else { return Some(()) };
    let dragons: Vec<(ObjId, i32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == you && game.has_type(id, CardType::Creature) && game.has_subtype(id, "Dragon")
        })
        .map(|id| (id, game.power_toughness(id).0.max(0)))
        .collect();
    for (id, p) in dragons {
        deal_damage(game, id, target, p, false);
    }
    Some(())
}

/// Reveals the top card of your library, puts it into your hand, and Sarkhan deals unpreventable damage to himself
/// equal to that card's mana value if still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let mv = game.obj(card).def.mana_value() as i32;
    let zcc = game.obj(src).zcc;
    game.move_to(card, Zone::Hand);
    if cx.source_on_battlefield(game) {
        let prev = game.no_prevention_turn;
        game.no_prevention_turn = Some(game.turn);
        deal_damage(game, src, Target::Obj(src), mv, false);
        game.no_prevention_turn = prev;
    }
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    Some(())
}
