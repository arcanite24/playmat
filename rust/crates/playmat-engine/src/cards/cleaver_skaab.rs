//! Cleaver Skaab: "{3}, {T}, Sacrifice another Zombie: Create two tokens that are copies of the sacrificed creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CleaverSkaab.CleaverSkaabEffect", apply)];

/// Creates two token copies of the Zombie sacrificed to pay this ability's cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&sac) = cx.item.sacrificed.first() else {
        return Some(());
    };
    let controller = cx.controller();
    let def = game.obj(sac).lki_def.clone().unwrap_or_else(|| game.obj(sac).copiable());
    let def = Arc::new((*def).clone());
    for _ in 0..2 * token_copies(game, controller, &def) {
        let token_def = made_token(game, controller, def.clone());
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
    }
    Some(())
}
