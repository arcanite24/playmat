//! Kindred Charge: "Choose a creature type. For each creature you control of the chosen type, create a token that's a
//! copy of that creature. Those tokens gain haste. Exile them at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KindredCharge.KindredChargeEffect", apply)];

/// Creates a token copy with haste for each creature the controller controls of the chosen creature type, and
/// schedules each token to be exiled at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let chosen = match game.obj(src).chosen_type.clone() {
        Some(t) => t,
        None => {
            let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
            let t = loop {
                match ask(game, d, you, &q) {
                    Answer::Text(t) => break t,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            game.obj_mut(src).chosen_type = Some(t.clone());
            t
        }
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            game.obj(o).controller == you && game.has_type(o, CardType::Creature) && game.has_subtype(o, &chosen)
        })
        .collect();
    for p in creatures {
        let made = token_copy_with(game, d, p, you, None, true);
        if d.stopped() {
            return None;
        }
        for tok in made {
            let zcc = game.obj(tok).zcc;
            let delayed = Delayed {
                rule: "At the beginning of the next end step, exile that permanent.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::ExileTargetEffect],
                source_zcc: src_zcc,
                fixed: vec![(tok, zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step.push(StackItem {
                delayed: Some(Arc::new(delayed)),
                ..StackItem::spell(src, you)
            });
        }
    }
    Some(())
}
