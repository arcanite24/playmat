//! Nog, Ambitious Cadet: "{1}: If Nog is a Rogue, he becomes a Ferengi Scout with base power and toughness 3/4 and
//! gains \"Whenever Nog becomes tapped, surveil 2.\""

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NogAmbitiousCadet.NogAmbitiousCadetScoutEffect", apply),
    Handler::effect("NogAmbitiousCadet.NogAmbitiousCadetOfficerEffect", officer),
];

/// If the source is still on the battlefield as a Rogue, adds Ferengi and Scout subtypes, sets base P/T to 3/4, and
/// grants "Whenever this creature becomes tapped, surveil 2." for as long as it remains on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if !cx.source_on_battlefield(game) || !game.has_subtype(src, "Rogue") {
        return Some(());
    }
    for sub in ["Ferengi", "Scout"] {
        if !game.has_subtype(src, sub) {
            game.subtypes_while_there.push((src, zcc, sub.into()));
        }
    }
    let at = game.timestamp();
    let o = game.obj_mut(src);
    o.base_pt = Some((3, 4));
    o.base_pt_at = at;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::BecomesTapped,
        effects: vec![EffectDef::SurveilEffect { amount: Amount::Fixed(2) }],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "Whenever {this} becomes tapped, surveil 2.".into(),
    };
    Arc::make_mut(&mut game.grants).push(Grant {
        target: src,
        zcc,
        ability,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    Some(())
}

/// If the source is still on the battlefield as a Scout, adds Ferengi and Officer subtypes and grants
/// "You may play lands from your graveyard" and "You may play an additional land on each of your turns."
fn officer(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if !cx.source_on_battlefield(game) || !game.has_subtype(src, "Scout") {
        return Some(());
    }
    for sub in ["Ferengi", "Officer"] {
        if !game.has_subtype(src, sub) {
            game.subtypes_while_there.push((src, zcc, sub.into()));
        }
    }
    let play_lands = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::PlayLandsFromGraveyardControllerEffect],
        graveyard: false,
        rule: "You may play lands from your graveyard.".into(),
    };
    let extra_land = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::PlayAdditionalLandsControllerEffect { amount: 1, all: false }],
        graveyard: false,
        rule: "You may play an additional land on each of your turns.".into(),
    };
    let grants = Arc::make_mut(&mut game.grants);
    for ability in [play_lands, extra_land] {
        grants.push(Grant {
            target: src,
            zcc,
            ability,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    Some(())
}
