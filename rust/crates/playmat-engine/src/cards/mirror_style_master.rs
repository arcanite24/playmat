//! Mirror-Style Master: "Whenever this creature attacks, for each attacking modified creature you control, create a
//! tapped and attacking token that's a copy of that creature. Exile those tokens at end of combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirrorStyleMaster.MirrorStyleMasterEffect", apply)];

/// Creates a tapped and attacking token copy of each attacking modified creature you control, then exiles those tokens
/// at end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            let modified = o.counters.iter().any(|(_, n)| *n > 0)
                || game.attachments(id).any(|a| {
                    game.has_subtype(a, "Equipment")
                        || (game.has_subtype(a, "Aura") && game.obj(a).controller == o.controller)
                });
            o.controller == you
                && game.has_type(id, CardType::Creature)
                && o.attacking.is_some()
                && modified
        })
        .collect();
    let mut all_made = Vec::new();
    for p in targets {
        let made = token_copy_modified(game, d, p, you, 1, &|_: &mut CardDef| {});
        if d.stopped() {
            return None;
        }
        for t in made {
            if game.obj(t).zone != Zone::Battlefield {
                continue;
            }
            game.obj_mut(t).tapped = true;
            if game.active == Some(you) {
                let defender = game.opponent(you);
                let pw = choose_defender(game, d, you, defender)?;
                let o = game.obj_mut(t);
                o.attacking = Some(defender);
                o.attacking_pw = pw;
                join_combat(game, t);
            }
            all_made.push((t, game.obj(t).zcc));
        }
    }
    let delayed = Delayed {
        rule: "At end of combat, exile those tokens.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed: all_made,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_end_of_combat.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(src, you)
    });
    Some(())
}
