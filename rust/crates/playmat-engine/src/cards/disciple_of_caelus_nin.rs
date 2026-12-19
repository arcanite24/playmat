//! Disciple of Caelus Nin:
//! "When Disciple of Caelus Nin enters, starting with you, each player chooses up to five permanents they control.
//! All permanents other than Disciple of Caelus Nin that weren't chosen this way phase out.
//! Permanents can't phase in."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DiscipleOfCaelusNin.DiscipleOfCaelusNinFirstEffect", apply_phase_out),
    Handler::rule("DiscipleOfCaelusNin.DiscipleOfCaelusNinSecondEffect", Rule::CantPhaseIn(cant_phase_in)),
];

/// Starting with the controller, each player chooses up to five permanents they control; all other permanents phase
/// out (keeping the source if it is still on the battlefield).
fn apply_phase_out(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut to_keep: Vec<ObjId> = Vec::new();
    if cx.source_on_battlefield(game) {
        to_keep.push(cx.source_id());
    }
    let rule = item_rule(game, cx.item);
    let seats = game.seats();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let possible: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|id| game.obj(*id).controller == p).collect();
        let chosen = choose_cards(game, d, p, &possible, &possible, 0, 5, &rule)?;
        to_keep.extend(chosen);
    }
    let ids_to_phase_out: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|id| !to_keep.contains(id)).collect();
    for id in ids_to_phase_out {
        phase_out(game, id);
    }
    Some(())
}

/// Permanents can't phase in while Disciple of Caelus Nin is on the battlefield.
fn cant_phase_in(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
