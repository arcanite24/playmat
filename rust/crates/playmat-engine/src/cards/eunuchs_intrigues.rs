//! Eunuchs' Intrigues: "Target opponent chooses a creature they control. Other creatures they control can't block
//! this turn."

use super::*;

const RESTRICTION: &str = "EunuchsIntrigues.EunuchsIntriguesRestrictionEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EunuchsIntrigues.EunuchsIntriguesEffect", apply),
    Handler::restriction(RESTRICTION, others_of_that_player, &[Restrict::CantBlock(any)]),
];

/// Target opponent picks one creature they control; all their other creatures can't block this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    if game.player(opp).lost {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == opp && game.has_type(o, CardType::Creature) && !game.obj(o).phased_out)
        .collect();
    let chosen = if creatures.is_empty() {
        None
    } else {
        let picked = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, "creature you control")?;
        picked.first().copied()
    };
    if let Some(perm) = chosen {
        if log::kept(game) {
            log::inform(
                game,
                format!(
                    "{} has chosen {} as their only creature able to block this turn",
                    log::player(opp),
                    log::object(game, perm)
                ),
            );
        }
    }
    let target_arg = chosen.map_or_else(String::new, |p| p.0.to_string());
    let handler = serde_json::from_value(serde_json::json!(RESTRICTION)).ok()?;
    let e = EffectDef::CardStatic {
        handler,
        args: vec![opp.to_string(), target_arg],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    cx.run_on(game, d, &[e], Vec::new());
    Some(())
}

/// A creature controlled by the targeted opponent other than the chosen one.
fn others_of_that_player(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let (Some(seat), Some(target)) = (cx.args.first(), cx.args.get(1)) else { return false };
    game.obj(id).controller.to_string() == *seat
        && (target.is_empty() || id.0.to_string() != *target)
        && game.has_type(id, CardType::Creature)
}

fn any(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
