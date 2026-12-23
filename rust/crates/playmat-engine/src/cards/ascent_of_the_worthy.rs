//! Ascent of the Worthy:
//! "I, II: Choose a creature you control. Until your next turn, all damage that would be dealt to creatures you control
//! is dealt to that creature instead.
//! III: Return target creature card from your graveyard to the battlefield with a flying counter on it. That creature
//! is an Angel Warrior in addition to its other types."

use super::*;
use crate::card::{Duration, PutCards};

const FLYING_COUNTER: &str = "AscentOfTheWorthy.AscentOfTheWorthyFlyingCounterEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AscentOfTheWorthy.AscentOfTheWorthyEffect", apply),
    Handler::replacement(
        "AscentOfTheWorthy.AscentOfTheWorthyRedirectEffect",
        &[EventType::DamagePermanent],
        applies,
        replace,
    )
    .until_your_next_turn(),
    Handler::effect("AscentOfTheWorthy.AscentOfTheWorthyReturnEffect", return_creature),
    Handler::replacement(
        "AscentOfTheWorthy.AscentOfTheWorthyFlyingCounterEffect",
        &[EventType::EntersBattlefield],
        flying_applies,
        flying_replace,
    ),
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
    let chosen = if can.len() == 1 && !game.player(you).auto_target_off {
        can[0]
    } else {
        loop {
            match ask(game, d, you, &Query::Cards { objs: can.clone(), required: true }) {
                Answer::Obj(o) if can.contains(&o) => break o,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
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

/// Returns the targeted creature card from your graveyard to the battlefield with a flying counter on it, making it
/// an Angel Warrior in addition to its other types for as long as it remains on the battlefield.
fn return_creature(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let handler = serde_json::from_value(serde_json::json!(FLYING_COUNTER)).ok()?;
    let static_eff = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let before_len = game.card_statics.len();
    cx.run_on(game, d, &[static_eff], vec![Target::Obj(card)]);
    let ts = (game.card_statics.len() > before_len)
        .then(|| game.card_statics.last().map(|r| r.timestamp))
        .flatten();
    let moved = put_cards(game, d, cx.controller(), &[card], PutCards::Battlefield);
    if let Some(ts) = ts {
        game.card_statics.retain(|r| r.timestamp != ts);
    }
    if !moved {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let add_angel = EffectDef::AddCardSubTypeTargetEffect {
        subtype: "Angel".into(),
        duration: Duration::WhileOnBattlefield,
    };
    let add_warrior = EffectDef::AddCardSubTypeTargetEffect {
        subtype: "Warrior".into(),
        duration: Duration::WhileOnBattlefield,
    };
    cx.run_on(game, d, &[add_angel, add_warrior], vec![Target::Obj(card)]);
    (!d.stopped()).then_some(())
}

/// Applies once to the specific creature card entering from chapter III of Ascent of the Worthy.
fn flying_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0
        && matches!(cx.targets.first(), Some((Target::Obj(o), zcc)) if *o == id && game.obj(id).zcc <= zcc + 1)
}

/// Puts a flying counter on the entering creature before ETB triggers fire.
fn flying_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        add_counters_by(game, id, "flying", 1, Some(cx.controller));
        cx.set_left(game, 0);
    }
    false
}
