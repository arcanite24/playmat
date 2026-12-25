//! A Killer Among Us: "When A Killer Among Us enters, create a 1/1 white Human creature token, a 1/1 blue Merfolk
//! creature token, and a 1/1 red Goblin creature token. Then secretly choose Human, Merfolk, or Goblin.
//! Sacrifice A Killer Among Us, Reveal the creature type you chose: If target attacking creature token is the chosen
//! type, put three +1/+1 counters on it and it gains deathtouch until end of turn."

use super::*;
use crate::card::CounterDef;

const SECRET_TYPE_KEY: &str = "AKillerAmongUs.type";
const SECRET_OWNER_KEY: &str = "AKillerAmongUs.owner";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AKillerAmongUs.ChooseHumanMerfolkOrGoblinEffect", choose_secret),
    Handler::effect("AKillerAmongUs.AKillerAmongUsEffect", apply_reveal),
    Handler::pay_cost("AKillerAmongUs.AKillerAmongUsCost", can_pay_reveal, pay_reveal),
];

fn subtype_code(name: &str) -> i32 {
    match name {
        "Human" => 1,
        "Merfolk" => 2,
        "Goblin" => 3,
        _ => 0,
    }
}

fn code_subtype(code: i32) -> Option<&'static str> {
    match code {
        1 => Some("Human"),
        2 => Some("Merfolk"),
        3 => Some("Goblin"),
        _ => None,
    }
}

fn choose_secret(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let id = cx.source_id();
    let choices = vec!["Human".to_string(), "Merfolk".to_string(), "Goblin".to_string()];
    let q = Query::Choice { message: "Choose Human, Merfolk, or Goblin".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if subtype_code(&t) != 0 {
                    break t;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
    };
    let code = subtype_code(&chosen);
    let key_type = format!("{SECRET_TYPE_KEY}.{}", game.obj(id).zcc);
    let key_owner = format!("{SECRET_OWNER_KEY}.{}", game.obj(id).zcc);
    game.set_game_watch(&key_type, id, code);
    game.set_game_watch(&key_owner, id, you as i32 + 1);
    if log::kept(game) {
        let line = format!(
            "{}: {} has secretly chosen a creature type.",
            log::object(game, id),
            log::player(you)
        );
        log::inform(game, line);
    }
    Some(())
}

fn secret_for(game: &Game, source: ObjId, zcc: u32) -> (Option<&'static str>, Option<Seat>) {
    let key_type = format!("{SECRET_TYPE_KEY}.{zcc}");
    let key_owner = format!("{SECRET_OWNER_KEY}.{zcc}");
    let t = code_subtype(game.get_game_watch(&key_type, source));
    let raw_owner = game.get_game_watch(&key_owner, source);
    let owner = if raw_owner > 0 { Some((raw_owner - 1) as Seat) } else { None };
    (t, owner)
}

fn can_pay_reveal(game: &Game, cx: &PayCostCx) -> bool {
    let zcc = game.obj(cx.source).zcc;
    let (t, owner) = secret_for(game, cx.source, zcc);
    owner == Some(cx.seat) && t.is_some()
}

fn pay_reveal(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let zcc = if game.obj(cx.source).zone == Zone::Battlefield {
        game.obj(cx.source).zcc
    } else {
        game.obj(cx.source).zcc.saturating_sub(1)
    };
    let (t, owner) = secret_for(game, cx.source, zcc);
    if owner != Some(cx.seat) {
        return Some(false);
    }
    let Some(subtype) = t else {
        return Some(false);
    };
    if log::kept(game) {
        let line = format!(
            "{}: {} reveals the secretly chosen creature type {subtype}",
            log::object(game, cx.source),
            log::player(cx.seat)
        );
        log::inform(game, line);
    }
    Some(true)
}

fn apply_reveal(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let (t, _) = secret_for(game, cx.source.0, cx.source.1);
    let t = t.or_else(|| secret_for(game, cx.source.0, cx.source.1.saturating_sub(1)).0);
    let Some(subtype) = t else { return Some(()) };
    if game.has_subtype(creature, subtype) {
        let counters = EffectDef::AddCountersTargetEffect {
            counter: CounterDef { name: "+1/+1".into(), amount: 3 },
            value: None,
            second: false,
        };
        let deathtouch = EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::DeathtouchAbility),
            duration: Duration::EndOfTurn,
        };
        cx.run_on(game, d, &[counters, deathtouch], vec![Target::Obj(creature)]);
    }
    Some(())
}
