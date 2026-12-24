//! Mimeoplasm, Revered One: "As Mimeoplasm enters, exile up to X creature cards from your graveyard. It enters with
//! three +1/+1 counters on it for each creature card exiled this way. {2}: Mimeoplasm becomes a copy of target creature
//! card exiled with it, except it's 0/0 and has this ability."

use super::*;

const COPY_EFFECT: &str = "MimeoplasmReveredOne.MimeoplasmReveredOneEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MimeoplasmReveredOne.MimeoplasmReveredOneEntersEffect", enters)
        .filters(&["StaticFilters.FILTER_CARD_CREATURES"]),
    Handler::effect("MimeoplasmReveredOne.MimeoplasmReveredOneEffect", become_copy),
    Handler::target(
        "MimeoplasmReveredOne.MimeoPlasmReveredOneTargetAdjuster",
        "new TargetCardInExile(StaticFilters.FILTER_CARD_CREATURES)",
        exiled_with_source,
    ),
];

/// Matches creature cards in exile that were exiled by this permanent.
fn exiled_with_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    game.obj(id).zone == Zone::Exile && game.obj(id).exiled_with == Some((src, game.obj(src).zcc))
}

/// Exiles up to X creature cards from your graveyard into this permanent's exile zone and adds three +1/+1 counters
/// for each creature card exiled this way.
fn enters(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let x = game.obj(src).cast_x;
    let graveyard = game.player(you).graveyard.clone();
    if graveyard.is_empty() || x <= 0 {
        return Some(());
    }
    let possible: Vec<ObjId> = graveyard
        .iter()
        .copied()
        .filter(|&c| {
            if let Some(f) = cx.filters.first() {
                game.filter_matches(f, you, Some(src), c)
            } else {
                game.obj(c).is(CardType::Creature)
            }
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &graveyard, &possible, 0, x as usize, &rule)?;
    if chosen.is_empty() {
        return Some(());
    }
    let mut exiled_creatures = 0i32;
    for c in chosen {
        if game.obj(c).zone != Zone::Graveyard {
            continue;
        }
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some((src, zcc));
            if game.obj(c).is(CardType::Creature) {
                exiled_creatures += 1;
            }
        }
    }
    if exiled_creatures > 0 {
        add_entering_counters_by(game, src, "+1/+1", exiled_creatures * 3, Some(you));
    }
    Some(())
}

/// Becomes a copy of target creature card exiled with this permanent, except it is 0/0 and has this ability.
fn become_copy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Exile {
        return Some(());
    }
    let src = cx.source_id();
    let mine = |a: &AbilityDef| match a {
        AbilityDef::SimpleActivatedAbility { effects, .. } => effects.iter().any(|e| {
            matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == COPY_EFFECT)
        }),
        _ => false,
    };
    let Some(ability) = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned() else {
        return Some(());
    };
    let mut copy = (*game.obj(of).copiable()).clone();
    copy.remove_pt_cda();
    copy.power = 0;
    copy.toughness = 0;
    copy.abilities.push(ability);
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
