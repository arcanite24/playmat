//! Ascent of the Worthy: "I, II: Choose a creature you control. Until your next turn, all damage that would be
//! dealt to creatures you control is dealt to that creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AscentOfTheWorthy.AscentOfTheWorthyEffect", apply),
    Handler::replacement(
        "AscentOfTheWorthy.AscentOfTheWorthyRedirectEffect",
        &[EventType::DamagePermanent],
        applies,
        replace,
    )
    .until_your_next_turn(),
];

/// Choose a creature you control (not targeting) and add a replacement effect redirecting all damage dealt to
/// creatures you control to that creature until your next turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == you && game.has_type(*o, CardType::Creature))
        .collect();
    if can.is_empty() {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Cards { objs: can.clone(), required: true }) {
            Answer::Obj(o) if can.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!(
            "{} chooses to have all damage redirected to {}",
            log::player(you),
            log::object(game, chosen)
        );
        log::inform(game, line);
    }
    let handler =
        serde_json::from_value(serde_json::json!("AscentOfTheWorthy.AscentOfTheWorthyRedirectEffect")).ok()?;
    let e = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(chosen)]);
    Some(())
}

/// Damage that would be dealt to a creature you control, once a creature was chosen
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.targets.is_empty() {
        return false;
    }
    ev.target.is_some_and(|t| {
        game.obj(t).zone == Zone::Battlefield
            && game.obj(t).controller == cx.controller
            && game.has_type(t, CardType::Creature)
    })
}

/// Redirect that damage to the chosen creature while it is still that permanent
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(chosen) = cx.target_obj(game, 0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    redirect_damage(game, ev, chosen);
    true
}
