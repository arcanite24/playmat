//! Stampede Surfer: "Haste. Whenever Stampede Surfer attacks, for each opponent, you create a 2/2 green Boar
//! creature token that's tapped and attacking that opponent."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("StampedeSurfer.StampedeSurferEffect", apply).tokens(&["Boar2Token"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let opps = game.opponents_of(you);
    let def = Arc::new(token.card());
    for opp in opps {
        let token_def = made_token(game, you, def.clone());
        let id = game.create_obj(token_def, you, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.tapped = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, you, false);
        if d.stopped() {
            return None;
        }
        if game.obj(id).zone == Zone::Battlefield {
            let pw = choose_defender(game, d, you, opp)?;
            let o = game.obj_mut(id);
            o.attacking = Some(opp);
            o.attacking_pw = pw;
            join_combat(game, id);
        }
    }
    Some(())
}
