//! Living Laser: "Whenever Living Laser attacks, for each card you've discarded this turn, create a token that's a copy
//! of Living Laser, except the token isn't legendary. The tokens enter tapped and attacking. Exile the tokens at the
//! beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LivingLaser.LivingLaserEffect", apply)];

/// Creates tapped and attacking nonlegendary token copies of Living Laser equal to the number of cards the controller
/// discarded this turn, and exiles them at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game.watch.discarded.iter().filter(|s| **s == you).count() as u32;
    if amount < 1 {
        return Some(());
    }
    let src = cx.source_id();
    let mods = |def: &mut CardDef| {
        def.supertypes.retain(|s| s != "LEGENDARY");
    };
    let made = token_copy_modified(game, d, src, you, amount, &mods);
    for &t in &made {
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
    }
    if !made.is_empty() {
        let them: Vec<(ObjId, u32)> = made.iter().map(|t| (*t, game.obj(*t).zcc)).collect();
        let rule = "At the beginning of the next end step, exile the token copies.".to_string();
        let delayed = Delayed {
            rule,
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: them,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}
