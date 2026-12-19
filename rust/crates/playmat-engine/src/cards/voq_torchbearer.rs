//! Voq, Torchbearer: "You may have Voq enter as a copy of a creature card in a graveyard, except he's a Klingon Spy in
//! addition to his other types and has menace."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VoqTorchbearer.VoqTorchbearerEffect", apply)];

/// Optionally enters as a copy of a creature card in any graveyard (not targeting), adding subtypes Klingon and Spy
/// and the menace ability.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let msg = format!("Use effect of {}?", game.obj(src).def.name);
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let q = Query::Cards { objs: possible.clone(), required: true };
    let copy_from = loop {
        match ask(game, d, you, &q) {
            Answer::Obj(o) if possible.contains(&o) => break o,
            Answer::Obj(_) => {}
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let mut copy = (*game.obj(copy_from).copiable()).clone();
    for sub in ["Klingon", "Spy"] {
        if !copy.subtypes.iter().any(|s| s == sub) {
            copy.subtypes.push(sub.into());
        }
    }
    copy.abilities.push(AbilityDef::MenaceAbility);
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
