//! Squall, Gunblade Duelist: "First strike. As Squall enters, choose a number. Whenever one or more creatures attack
//! one of your opponents, if any of those creatures have power or toughness equal to the chosen number, Squall deals
//! damage equal to its power to defending player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("SquallGunbladeDuelist.SquallGunbladeDuelistCondition", any_attacker_matches),
    Handler::effect("SquallGunbladeDuelist.SquallGunbladeDuelistChooseEffect", apply),
    Handler::effect("SquallGunbladeDuelist.SquallGunbladeDuelistDamageEffect", deal_power_damage),
];

/// Checks whether any creature attacking the targeted defending player has power or toughness equal to the chosen number.
fn any_attacker_matches(game: &Game, _you: Seat, source: ObjId) -> bool {
    let Some(chosen) = game
        .obj(source)
        .marks
        .iter()
        .find_map(|m| m.strip_prefix("chosen number ").and_then(|s| s.parse::<i32>().ok()))
    else {
        return false;
    };
    let Some(item) = game.checking_item.as_ref().or(game.resolving_item.as_ref()) else {
        return false;
    };
    let Some(Target::Player(defending)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    game.combat_groups.iter().any(|g| {
        let a = g.attacker;
        let (matches_def, p, t) = match g.left {
            None => {
                let o = game.obj(a);
                let (p, t) = game.power_toughness(a);
                (o.attacking == Some(defending) && o.attacking_pw.is_none(), p, t)
            }
            Some((def, pw, _, _)) => {
                let o = game.obj(a);
                let p = o.power_lki.unwrap_or(o.def.power);
                let t = o.toughness_lki.unwrap_or(o.def.toughness);
                (def == defending && pw.is_none(), p, t)
            }
        };
        matches_def && (p == chosen || t == chosen)
    })
}

/// As Squall enters, asks the controller to choose a non-negative number and records it on the permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    let n = loop {
        match ask(game, d, cx.controller(), &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let o = game.obj_mut(id);
    o.marks.retain(|m| !m.starts_with("chosen number "));
    o.marks.push(format!("chosen number {n}"));
    o.add_info("chosen number", &format!("Chosen Number: {n}"));
    if log::kept(game) {
        let line = format!("{}, chosen number: {n}", log::object(game, id));
        log::inform(game, line);
    }
    Some(())
}

fn deal_power_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let power = if cx.source_on_battlefield(game) {
        game.power_toughness(src).0
    } else {
        game.obj(src).power_lki.unwrap_or(game.obj(src).def.power)
    };
    if power > 0 {
        deal_damage(game, src, Target::Player(player), power, false);
    }
    Some(())
}
