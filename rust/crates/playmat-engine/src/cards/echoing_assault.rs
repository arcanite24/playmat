//! Echoing Assault: "Whenever you attack a player, choose target nontoken creature that's attacking that player.
//! Create a token that's a copy of that creature, except it's 1/1. The token enters tapped and attacking that player.
//! Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("EchoingAssault.EchoingAssaultPredicate", is_attacking_player),
    Handler::effect("EchoingAssault.EchoingAssaultEffect", apply),
];

/// True when `id` is attacking the opponent being attacked in this combat trigger.
fn is_attacking_player(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).attacking_pw.is_none() && game.obj(id).attacking == Some(game.opponent(you))
}

/// Creates a 1/1 token copy of the target attacking creature, entering tapped and attacking the same player,
/// with a delayed trigger to sacrifice it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(permanent) = cx.obj(0) else { return Some(()) };
    if game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(attacked_player) = game.obj(permanent).attacking else { return Some(()) };
    let you = cx.controller();
    let mut def = (*game.obj(permanent).copiable()).clone();
    def.remove_pt_cda();
    def.power = 1;
    def.toughness = 1;
    let def = Arc::new(def);
    let mut made = Vec::new();
    for _ in 0..token_copies(game, you, &def) {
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
        sneak_enters(game, id, you, attacked_player, None);
        made.push(id);
    }
    remove_tokens_at_next_end_step(game, &made, cx.source_id(), you, false);
    Some(())
}
