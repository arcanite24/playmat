//! Next of Kin: "Enchant creature. When enchanted creature dies, you may put a creature card you own with lesser mana
//! value from your hand or from the command zone onto the battlefield. If you do, return Next of Kin to the
//! battlefield attached to that creature at the beginning of the next end step."

use super::*;
use crate::state::Delayed;

const RETURN_HANDLER: &str = "NextOfKin.NextOfKinReturnAttached";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NextOfKin.NextOfKinDiesEffect", apply),
    Handler::effect(RETURN_HANDLER, return_attached),
];

/// Offers to put a creature card you own with lesser mana value than the dead enchanted creature from your hand or
/// the command zone onto the battlefield; if you do, schedules returning this Aura attached to it at the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let aura = game.obj(src);
    let still_exists = (aura.zone == Zone::Graveyard && (aura.zcc == cx.source.1 || aura.zcc == cx.source.1 + 1))
        || (aura.zone == Zone::Battlefield && aura.zcc == cx.source.1);
    if !still_exists {
        return Some(());
    }
    let on =
        if aura.zone == Zone::Battlefield && aura.zcc == cx.source.1 { aura.attached_to } else { aura.lki_attached_to };
    let Some((dead, _)) = on else {
        return Some(());
    };
    let dead_obj = game.obj(dead);
    let dead_mv = dead_obj.lki_def.as_ref().unwrap_or(&dead_obj.def).mana_value();

    let mut cards: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature) && game.obj(c).def.mana_value() < dead_mv)
        .collect();
    for &c in game.command.iter() {
        let o = game.obj(c);
        if o.is_commander && o.owner == you && o.is(CardType::Creature) && o.def.mana_value() < dead_mv {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &cards, &cards, 0, 1, "")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if !matches!(game.obj(card).zone, Zone::Hand | Zone::Command) {
        return Some(());
    }
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let Ok(back) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": RETURN_HANDLER,
    })) else {
        return Some(());
    };
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return {this} to the battlefield attached to that creature."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![back],
        source_zcc: cx.source.1,
        fixed: vec![(card, game.obj(card).zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

/// Returns this Aura from the graveyard to the battlefield attached to the remembered creature.
fn return_attached(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let aura = cx.source_id();
    let Some(to) = cx.obj(0) else { return Some(()) };
    if game.obj(aura).zone != Zone::Graveyard || game.obj(to).zone != Zone::Battlefield {
        return Some(());
    }
    game.attach_entering = Some((aura, to, game.obj(to).zcc));
    put_onto_battlefield(game, d, aura, cx.controller());
    if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
        game.attach_entering = None;
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
