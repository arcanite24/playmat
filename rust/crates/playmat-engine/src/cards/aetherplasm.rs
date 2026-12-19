//! Aetherplasm: "Whenever this creature blocks a creature, you may return this creature to its owner's hand. If you
//! do, you may put a creature card from your hand onto the battlefield blocking that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Aetherplasm.AetherplasmEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Put a creature card from your hand onto the battlefield?")? {
        return Some(());
    }
    let possible: Vec<ObjId> =
        game.player(you).hand.iter().copied().filter(|c| game.obj(*c).def.is(CardType::Creature)).collect();
    if possible.is_empty() {
        return Some(());
    }
    game.set_card_prompt("Choose a creature card to put onto the battlefield", &possible);
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "a creature card");
    game.card_prompt = None;
    let Some(card) = chosen?.into_iter().next() else { return Some(()) };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    let blocked = cx.obj(0).filter(|b| game.obj(*b).zone == Zone::Battlefield).map(|b| (b, game.obj(b).zcc));
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if let Some((a, a_zcc)) = blocked {
        let a_ok = game.obj(a).zone == Zone::Battlefield
            && game.obj(a).zcc == a_zcc
            && game.obj(a).attacking.is_some()
            && game.combat_groups.iter().any(|g| g.attacker == a && g.left.is_none());
        if a_ok
            && game.obj(card).zone == Zone::Battlefield
            && game.has_type(card, CardType::Creature)
            && !game.obj(card).blocking.contains(&a)
        {
            game.obj_mut(card).blocking.push(a);
            game.obj_mut(card).blocks += 1;
            note(game, EventKind::Block, Some(you), Some(card), Some(Target::Obj(a)), 0);
            let by = &mut game.obj_mut(a).blocked_by;
            by.retain(|x| *x != card);
            by.push(card);
            game.obj_mut(a).blocked = true;
        }
    }
    Some(())
}
