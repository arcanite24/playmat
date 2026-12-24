//! Sylvan Offering: "Choose an opponent. You and that player each create an X/X green Treefolk creature token.
//! Choose an opponent. You and that player each create X 1/1 green Elf Warrior creature tokens."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SylvanOffering.SylvanOfferingEffect1", apply)
        .tokens(&["SylvanOfferingTreefolkToken"]),
    Handler::effect("SylvanOffering.SylvanOfferingEffect2", apply_elves)
        .tokens(&["ElfWarriorToken"]),
];

/// Chooses an opponent (not targeted), then both the controller and that opponent create an X/X green Treefolk token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = game.opponents_of(you).into_iter().filter(|&p| !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = loop {
        match ask(game, d, you, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let x = cx.item.x;
    let mut token = cx.tokens[0].clone();
    token.power = x;
    token.toughness = x;
    let eff = EffectDef::CreateTokenEffect {
        token,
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
    cx.run_as(game, d, std::slice::from_ref(&eff), you);
    cx.run_as(game, d, &[eff], opp);
    Some(())
}

fn apply_elves(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = game.opponents_of(you).into_iter().filter(|&p| !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = loop {
        match ask(game, d, you, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let x = cx.item.x;
    if x <= 0 {
        return Some(());
    }
    let eff = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: Amount::Fixed(x),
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
    cx.run_as(game, d, std::slice::from_ref(&eff), you);
    cx.run_as(game, d, &[eff], opp);
    Some(())
}
