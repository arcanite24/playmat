//! Myrkul's Edict: "Roll a d20. 1-9 | Choose an opponent. That player sacrifices a creature of their choice.
//! 10-19 | Each opponent sacrifices a creature. 20 | Each opponent sacrifices a creature with the greatest power
//! among creatures that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MyrkulsEdict.MyrkulsEdictEffect", apply)];

/// Chooses an opponent (not targeted), and that player sacrifices a creature of their choice.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps = game.opponents_of(you);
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
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == opp && game.has_type(o, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, &item_rule(game, cx.item))?;
    for c in chosen {
        if game.obj(c).zone == Zone::Battlefield {
            sacrifice(game, c);
        }
    }
    Some(())
}
