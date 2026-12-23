//! Altar of the Wretched: "When this artifact enters, you may sacrifice a nontoken creature. If you do, draw X cards,
//! then mill X cards, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AltarOfTheWretched.AltarOfTheWretchedEffect", apply),
    Handler::value("AltarOfTheWretched.WretchedBonemassDynamicValue", crafted_power),
    Handler::continuous(
        "AltarOfTheWretched.WretchedBonemassGainAbilityEffect",
        is_self,
        Layer::Ability(crafted_abilities),
    ),
];

fn crafted_cards(game: &Game, source: ObjId) -> Vec<ObjId> {
    let zcc = game.obj(source).zcc;
    let prev = zcc.saturating_sub(1);
    game.exile
        .iter()
        .copied()
        .filter(|&c| {
            let ew = game.obj(c).exiled_with;
            ew == Some((source, prev)) || ew == Some((source, zcc))
        })
        .collect()
}

fn crafted_power(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    if game.obj(source).zone != Zone::Battlefield {
        return 0;
    }
    crafted_cards(game, source).into_iter().map(|c| game.obj(c).def.power).sum()
}

fn is_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn crafted_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for c in crafted_cards(game, cx.source) {
        for a in &game.obj(c).def.abilities {
            if matches!(
                a,
                AbilityDef::FlyingAbility
                    | AbilityDef::FirstStrikeAbility
                    | AbilityDef::DoubleStrikeAbility
                    | AbilityDef::DeathtouchAbility
                    | AbilityDef::HasteAbility
                    | AbilityDef::HexproofAbility
                    | AbilityDef::IndestructibleAbility
                    | AbilityDef::LifelinkAbility
                    | AbilityDef::MenaceAbility
                    | AbilityDef::ProtectionAbility { .. }
                    | AbilityDef::ReachAbility
                    | AbilityDef::TrampleAbility
                    | AbilityDef::VigilanceAbility
            ) {
                out.push(a.clone());
            }
        }
    }
    out
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == controller
                && game.has_type(p, CardType::Creature)
                && !game.obj(p).token
                && !game.obj(p).phased_out
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule_text = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &possible, &possible, 1, 1, &rule_text)?;
    let Some(&sac) = chosen.first() else {
        return Some(());
    };
    let power = game.power_toughness(sac).0;
    sacrifice(game, sac);
    if power > 0 {
        let n = power as usize;
        dredge_or_draw(game, d, controller, n);
        let top: Vec<ObjId> = game.player(controller).library.iter().take(n).copied().collect();
        note(game, EventKind::Milled, Some(controller), None, None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
