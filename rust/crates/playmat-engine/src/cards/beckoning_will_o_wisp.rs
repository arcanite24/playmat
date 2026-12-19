//! Beckoning Will-o'-Wisp: "Lure the Unwary: At the beginning of combat on your turn, choose an opponent.
//! Creatures attacking the last chosen player get +1/+0."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BeckoningWillOWisp.BeckoningWillOWispEffect", choose),
    Handler::predicate("BeckoningWillOWisp.BeckoningWillOWispPredicate", attacking_chosen),
];

/// Prefix for the mark storing the last chosen opponent keyed by the permanent's zone-change counter.
const MARK: &str = "chosen_opponent:";

/// Chooses an opponent (not targeted) and records them on this permanent for its current zone-change counter.
fn choose(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let chosen = if target_possible(game, you, &TargetDef::TargetOpponent, Some(src)) {
        choose_target(game, d, you, &TargetDef::TargetOpponent, Some(src), "", false)
    } else {
        None
    };
    if d.stopped() {
        return None;
    }
    let Some(Target::Player(p)) = chosen.as_ref().and_then(|c| c.first()).copied() else {
        return Some(());
    };
    if log::kept(game) {
        let line = format!("{}: {} has chosen {}", game.obj(src).name(), log::player(you), log::player(p));
        log::inform(game, line);
    }
    let zcc = game.obj(src).zcc;
    let name = log::player(p);
    let o = game.obj_mut(src);
    o.marks.retain(|m| !m.starts_with(MARK));
    o.marks.push(format!("{MARK}{zcc}:{p}"));
    o.add_info("chosen opponent", &format!("Chosen player: {name}"));
    Some(())
}

/// True when `id` is attacking the opponent last chosen by this source permanent (at its current zcc).
fn attacking_chosen(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let src_obj = game.obj(src);
    let prefix = format!("{MARK}{}:", src_obj.zcc);
    let Some(chosen) = src_obj.marks.iter().find_map(|m| m.strip_prefix(&prefix)?.parse::<Seat>().ok()) else {
        return false;
    };
    let o = game.obj(id);
    let defender = o.attacking_pw.map(|(pw, _)| game.obj(pw).controller).or(o.attacking);
    defender == Some(chosen)
}
