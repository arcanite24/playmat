//! Scheming Fence: "As Scheming Fence enters, you may choose a nonland permanent. Activated abilities of the chosen
//! permanent can't be activated. Scheming Fence has all activated abilities of the chosen permanent except for loyalty
//! abilities. You may spend mana as though it were mana of any color to activate those abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SchemingFence.SchemingFenceChooseEffect", choose_nonland),
    Handler::rule("SchemingFence.SchemingFenceDisableEffect", Rule::CantUseActivatedAbilities(cant_use_chosen)),
    Handler::continuous(
        "SchemingFence.SchemingFenceGainEffect",
        affects_self,
        Layer::Ability(gain_activated_abilities),
    ),
    Handler::as_though("SchemingFence.SchemingFenceManaEffect", AsThough::SpendManaAsAnyColor(is_this_and_you)),
];

/// As Scheming Fence enters, you may choose a nonland permanent on the battlefield.
fn choose_nonland(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let can: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&id| id != src && !game.has_type(id, CardType::Land)).collect();
    // XMage uses `new TargetNonlandPermanent(0, 1, true)` + `controller.choose(...)`: with min=0, Java still prompts
    // once even when there are no other nonland permanents on the battlefield.
    let chosen = choose_cards(game, d, you, &can, &can, 0, 1, "a nonland permanent")?;
    if let Some(&target) = chosen.first() {
        let zcc = game.obj(target).zcc;
        let name = game.obj(target).name().to_string();
        let o = game.obj_mut(src);
        o.chosen = Some((target, zcc));
        o.add_info("chosen permanent", &format!("Chosen permanent: {name}"));
    }
    Some(())
}

fn chosen_permanent(game: &Game, src: ObjId) -> Option<ObjId> {
    let (target, zcc) = game.obj(src).chosen?;
    let o = game.obj(target);
    if o.zone == Zone::Battlefield && o.zcc == zcc {
        Some(target)
    } else {
        None
    }
}

/// Activated abilities of the chosen permanent (including mana abilities) cannot be activated.
fn cant_use_chosen(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && chosen_permanent(game, cx.source) == Some(id)
}

fn affects_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield && chosen_permanent(game, cx.source).is_some()
}

/// Scheming Fence has all activated abilities of the chosen permanent except for loyalty abilities.
fn gain_activated_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(target) = chosen_permanent(game, cx.source) else {
        return Vec::new();
    };
    if game.abilities_lost_at(target).is_some() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for a in &game.obj(target).def.abilities {
        let elsewhere = matches!(
            a,
            AbilityDef::LoyaltyAbility { .. }
                | AbilityDef::CyclingAbility { .. }
                | AbilityDef::ChannelAbility { .. }
                | AbilityDef::NinjutsuAbility { .. }
                | AbilityDef::TurnFaceUpAbility { .. }
                | AbilityDef::GraveyardActivatedAbility { .. }
        );
        if !elsewhere
            && (a.activated().is_some() || a.mana().is_some() || matches!(a, AbilityDef::CardManaAbility { .. }))
        {
            out.push(a.clone());
        }
    }
    out
}

/// You may spend mana as though it were mana of any color to activate Scheming Fence's abilities.
fn is_this_and_you(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    seat == cx.controller
        && id == cx.source
        && game.obj(id).zone == Zone::Battlefield
        && chosen_permanent(game, cx.source).is_some()
}
