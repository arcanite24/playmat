//! Myrkul, Lord of Bones: "As long as your life total is less than or equal to half your starting life total, Myrkul,
//! Lord of Bones has indestructible. Whenever another nontoken creature you control dies, you may exile it. If you
//! do, create a token that's a copy of that card, except it's an enchantment and loses all other card types."

use super::*;

const ENCHANTMENT_SUBTYPES: &[&str] = &[
    "Aura", "Background", "Cartouche", "Case", "Class", "Curse", "Role", "Room", "Rune", "Saga", "Shard", "Shrine",
];

pub const HANDLERS: &[Handler] = &[
    Handler::condition("MyrkulLordOfBones.MyrkulLordOfBonesCondition", half_starting_life),
    Handler::effect("MyrkulLordOfBones.MyrkulLordOfBonesEffect", exile_and_copy_enchantment),
];

fn half_starting_life(game: &Game, you: Seat, _src: ObjId) -> bool {
    2 * game.player(you).life <= game.starting_life
}

fn exile_and_copy_enchantment(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&id| game.obj(id).zone == Zone::Graveyard)
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let mut exiled = Vec::new();
    for id in targets {
        game.move_to(id, Zone::Exile);
        if game.obj(id).zone == Zone::Exile {
            exiled.push(id);
        }
    }
    for card in exiled {
        token_copy_modified(game, d, card, you, 1, &|def: &mut CardDef| {
            def.types = vec![CardType::Enchantment];
            def.subtypes.retain(|st| ENCHANTMENT_SUBTYPES.iter().any(|e| st.eq_ignore_ascii_case(e)));
        });
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
