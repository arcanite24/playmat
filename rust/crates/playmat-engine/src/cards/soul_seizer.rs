//! Soul Seizer: "When this creature deals combat damage to a player, you may transform it. If you do, attach it to
//! target creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulSeizer.SoulSeizerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    if game.obj(src).copied_def.is_some() || cards::cant_transform(game, src) {
        return Some(());
    }
    transform(game, src);
    if !game.has_type(src, CardType::Creature) {
        let blocked_attackers: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).blocked_by.contains(&src))
            .collect();
        for att in blocked_attackers {
            let ao = game.obj_mut(att);
            ao.blocked_by.retain(|&b| b != src);
            if ao.blocked_by.is_empty() {
                ao.blocked = false;
            }
        }
        let o = game.obj_mut(src);
        o.attacking = None;
        o.attacking_pw = None;
        o.blocking.clear();
        o.blocked_by.clear();
    }
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Battlefield {
        let zcc = game.obj(target).zcc;
        game.attach_to(src, target, zcc);
    }
    Some(())
}
