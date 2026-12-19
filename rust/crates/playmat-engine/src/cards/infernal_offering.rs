//! Infernal Offering: "Choose an opponent. You and that player each sacrifice a creature. Each player who
//! sacrificed a creature this way draws two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InfernalOffering.InfernalOfferingSacrificeEffect", apply)];

/// Chooses an opponent; controller and that opponent each choose and sacrifice a creature, and each player who
/// sacrificed one draws two cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let opps: Vec<Seat> = (1..game.seats())
        .map(|k| (ctrl + k) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = if opps.len() == 1 && !game.player(ctrl).auto_target_off {
        opps[0]
    } else {
        loop {
            match ask(game, d, ctrl, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let rule = item_rule(game, cx.item);
    let mut to_sac: Vec<(Seat, ObjId)> = Vec::new();
    for k in 0..game.seats() {
        let p = (ctrl + k) % game.seats();
        if p != ctrl && p != opp {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&c) = chosen.first() {
            to_sac.push((p, c));
        }
    }
    let mut to_draw: Vec<Seat> = Vec::new();
    for (p, c) in to_sac {
        if game.obj(c).zone == Zone::Battlefield && !game.obj(c).phased_out {
            sacrifice(game, c);
            to_draw.push(p);
        }
    }
    for p in to_draw {
        draw(game, p, 2);
    }
    Some(())
}
