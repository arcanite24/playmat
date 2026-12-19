//! Frontline Heroism: "Whenever you cast a spell that targets only a single creature you control, create
//! a 1/1 red Soldier creature token with haste, then copy that spell. The copy targets that token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FrontlineHeroism.FrontlineHeroismEffect", apply).tokens(&["AkroanSoldierToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let original = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .cloned()
        .unwrap_or_else(|| StackItem::spell(spell, you));

    let def = Arc::new(token.card());
    let mut token_controller = you;
    let mut n = token_copies(game, you, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(src),
            combat: def.is(CardType::Creature),
            ..cards::Event::new(cards::EventType::CreateToken, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            n = 0;
        } else {
            n = ev.amount.max(0);
            token_controller = ev.player;
        }
    }
    if n > 0 {
        token_image(game, token, src);
    }
    let mut created = Vec::new();
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, token_controller, false);
        if d.stopped() {
            return None;
        }
        if game.obj(id).zone == Zone::Battlefield {
            created.push((id, game.obj(id).zcc));
        }
    }
    if created.is_empty() {
        return Some(());
    }
    let (token_id, token_zcc) = if created.len() == 1 {
        created[0]
    } else {
        let ids: Vec<ObjId> = created.iter().map(|(id, _)| *id).collect();
        let rule = item_rule(game, cx.item);
        let picked = choose_cards(game, d, you, &ids, &ids, 1, 1, &rule)?;
        let Some(&p) = picked.first() else {
            return Some(());
        };
        let zcc = created.iter().find(|(id, _)| *id == p).map_or(game.obj(p).zcc, |(_, z)| *z);
        (p, zcc)
    };
    let copy = copy_spell_with(game, d, &original, you, false, false)?;
    if let Some(top) = Arc::make_mut(&mut game.stack).iter_mut().rev().find(|i| i.card == copy) {
        for slot in &mut top.targets {
            if !slot.is_empty() {
                for t in slot.iter_mut() {
                    *t = Target::Obj(token_id);
                }
            }
        }
        for slot in &mut top.target_zcc {
            if !slot.is_empty() {
                for z in slot.iter_mut() {
                    *z = token_zcc;
                }
            }
        }
    }
    Some(())
}
