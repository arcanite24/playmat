//! Triarch Stalker: "Targeting Relay -- At the beginning of combat on your turn, choose an opponent. Creatures
//! attacking the last chosen player have menace."

use super::*;
use crate::card::TargetDef;

const MARK: &str = "chosen_opponent:";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TriarchStalker.TriarchStalkerEffect", apply),
    Handler::predicate("TriarchStalker.TriarchStalkerPredicate", attacking_chosen),
];

/// Chooses an opponent (without targeting) and records the choice on the permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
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
    let src_name = game.obj(src).name().to_string();
    let opp_name = log::player(p);
    log::inform(game, format!("{src_name}: {} has chosen {opp_name}", log::player(you)));
    let o = game.obj_mut(src);
    o.marks.retain(|m| !m.starts_with(MARK));
    o.marks.push(format!("{MARK}{p}"));
    o.add_info("chosen opponent", &format!("Chosen player: {opp_name}"));
    Some(())
}

/// True when `id` is attacking the last opponent chosen by `source`.
fn attacking_chosen(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let Some(chosen) = game
        .obj(src)
        .marks
        .iter()
        .find_map(|m| m.strip_prefix(MARK)?.parse::<Seat>().ok())
    else {
        return false;
    };
    game.obj(id).attacking == Some(chosen)
}
