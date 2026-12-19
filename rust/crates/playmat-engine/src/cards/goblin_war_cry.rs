//! Goblin War Cry: "Target opponent chooses a creature they control. Other creatures they control can't block this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GoblinWarCry.GoblinWarCryEffect", apply),
    Handler::restriction("GoblinWarCry.GoblinWarCryRestrictionEffect", others_of_opponent, &[Restrict::CantBlock(any)]),
];

/// Has the target opponent choose a creature they control, then prevents their other creatures from blocking this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = if creatures.is_empty() {
        None
    } else {
        let picked = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, &rule)?;
        let id = picked.first().copied();
        if let Some(c) = id {
            if log::kept(game) {
                let line = format!(
                    "{} has chosen {} as their only creature able to block this turn",
                    log::player(opp),
                    log::object(game, c)
                );
                log::inform(game, line);
            }
        }
        id
    };
    let handler = serde_json::from_value(serde_json::json!("GoblinWarCry.GoblinWarCryRestrictionEffect")).ok()?;
    let target_arg = chosen.map(|o| o.0.to_string()).unwrap_or_default();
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

/// Applies to creatures controlled by the target opponent other than the chosen creature (if any).
fn others_of_opponent(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let (Some(seat), Some(target)) = (cx.args.first(), cx.args.get(1)) else {
        return false;
    };
    game.obj(id).controller.to_string() == *seat
        && (target.is_empty() || id.0.to_string() != *target)
        && game.has_type(id, CardType::Creature)
}

fn any(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
