//! The game state. Each part sits behind an `Arc` and is copied only when changed (`Arc::make_mut`), so copying a
//! `Game` for an AI search node bumps a few reference counts.

use crate::card::{
    AbilityDef, Amount, CardDef, CardType, Condition, Duration, EffectDef, Filter, Mana, Pred, Trigger, Value,
};
use crate::rng::JavaRandom;
use std::sync::Arc;

pub type Seat = usize;

/// An object's number, given in the order objects are created.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjId(pub u32);

/// Where `Game::zone_batch` looks at a moving object
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneBatchAt {
    Left,
    Moved,
    Entered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Library,
    Hand,
    Battlefield,
    Graveyard,
    Stack,
    Exile,
    /// emblems
    Command,
    /// outside the game: a sideboard's cards (Learn's Lessons)
    Outside,
}

/// The steps of a turn, named as Java's `PhaseStep`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Untap,
    Upkeep,
    Draw,
    PrecombatMain,
    BeginCombat,
    DeclareAttackers,
    DeclareBlockers,
    FirstCombatDamage,
    CombatDamage,
    EndCombat,
    PostcombatMain,
    EndTurn,
    Cleanup,
}

impl Step {
    pub fn name(self) -> &'static str {
        match self {
            Step::Untap => "UNTAP",
            Step::Upkeep => "UPKEEP",
            Step::Draw => "DRAW",
            Step::PrecombatMain => "PRECOMBAT_MAIN",
            Step::BeginCombat => "BEGIN_COMBAT",
            Step::DeclareAttackers => "DECLARE_ATTACKERS",
            Step::DeclareBlockers => "DECLARE_BLOCKERS",
            Step::FirstCombatDamage => "FIRST_COMBAT_DAMAGE",
            Step::CombatDamage => "COMBAT_DAMAGE",
            Step::EndCombat => "END_COMBAT",
            Step::PostcombatMain => "POSTCOMBAT_MAIN",
            Step::EndTurn => "END_TURN",
            Step::Cleanup => "CLEANUP",
        }
    }

    pub fn parse(name: &str) -> Option<Step> {
        Some(match name {
            "UNTAP" => Step::Untap,
            "UPKEEP" => Step::Upkeep,
            "DRAW" => Step::Draw,
            "PRECOMBAT_MAIN" => Step::PrecombatMain,
            "BEGIN_COMBAT" => Step::BeginCombat,
            "DECLARE_ATTACKERS" => Step::DeclareAttackers,
            "DECLARE_BLOCKERS" => Step::DeclareBlockers,
            "FIRST_COMBAT_DAMAGE" => Step::FirstCombatDamage,
            "COMBAT_DAMAGE" => Step::CombatDamage,
            "END_COMBAT" => Step::EndCombat,
            "POSTCOMBAT_MAIN" => Step::PostcombatMain,
            "END_TURN" => Step::EndTurn,
            "CLEANUP" => Step::Cleanup,
            _ => return None,
        })
    }

    pub fn is_main(self) -> bool {
        matches!(self, Step::PrecombatMain | Step::PostcombatMain)
    }
}

thread_local! {
    /// set while `Game::spell_grants` checks its filters
    static SPELL_GRANTS_BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// set while `Game::protected_from_ability_object` checks protection against an ability on the stack
    static ABILITY_OBJECT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a protection filter is being matched against an ability on the stack (`StackAbility`, mana value 0)
/// rather than its source: `Game::protected_from_ability_object`
pub fn ability_object() -> bool {
    ABILITY_OBJECT.with(|x| x.get())
}

/// How long a control change (`GainControlTargetEffect`, layer 2) lasts
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlUntil {
    /// for the rest of the game
    Forever,
    /// until the cleanup step
    EndOfTurn,
    /// until the end of combat (`Tahngarth, First Mate`)
    EndOfCombat,
    /// while the new controller controls the source (`Duration.WhileControlled`)
    WhileControlled(ObjId, u32),
    /// until the source leaves the battlefield (`Duration.UntilSourceLeavesBattlefield`)
    SourceLeaves(ObjId, u32),
    /// while the source (an Aura's `ControlEnchantedEffect`) is on the battlefield attached to the permanent
    Attached(ObjId, u32),
    /// while the source remains on the battlefield and tapped (`SourceTappedCondition.TAPPED` + `Duration.Custom`/`OneUse`)
    WhileSourceTapped(ObjId, u32),
    /// while the new controller controls the source and the source remains tapped (`SourceTappedCondition.TAPPED` + `Duration.WhileControlled`)
    WhileControlledAndTapped(ObjId, u32),
    /// while the target permanent is enchanted by an Aura (`EnchantedTargetCondition.instance`)
    WhileTargetEnchanted,
    /// until the cleanup step of `seat`'s next turn after `cast_turn` (`Duration.UntilEndOfYourNextTurn`)
    UntilEndOfYourNextTurn(Seat, u32),
    /// while the target permanent has at least one counter of the named kind (`Shield Broker`: `"shield"`)
    WhileHasCounter(&'static str),
    /// `OldManOfTheSeaEffect`: while source stays on battlefield tapped and target's power <= source's power
    WhileTappedAndPowerAtMost(ObjId, u32),
}

/// A permanent's control change: who controls it, until when, and who controlled it before
#[derive(Clone, Debug)]
pub struct ControlChange {
    pub target: ObjId,
    /// the permanent's zone change count: the change ends when it leaves the battlefield
    pub zcc: u32,
    pub to: Seat,
    pub before: Seat,
    pub until: ControlUntil,
}

/// Who a player may attack in multiplayer (`MultiplayerAttackOption`)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MultiplayerAttackOption {
    #[default]
    Left,
    Right,
    Multiple,
}

impl MultiplayerAttackOption {
    pub fn as_str(self) -> &'static str {
        match self {
            MultiplayerAttackOption::Left => "LEFT",
            MultiplayerAttackOption::Right => "RIGHT",
            MultiplayerAttackOption::Multiple => "MULTIPLE",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "LEFT" => Some(MultiplayerAttackOption::Left),
            "RIGHT" => Some(MultiplayerAttackOption::Right),
            "MULTIPLE" => Some(MultiplayerAttackOption::Multiple),
            _ => None,
        }
    }
}

/// Format-specific command-zone rules (Commander, Brawl, Oathbreaker, Freeform Commander)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommanderRules {
    pub enabled: bool,
    /// 21 combat damage from a single commander causes a player to lose (CR 903.10a; false in Brawl/Oathbreaker)
    pub check_commander_damage: bool,
    /// Commander Freeform / Canadian variants or special flags
    pub cast_only_one_per_game: bool,
    /// Oathbreaker: signature spell can only be cast from command zone while controller controls their Oathbreaker
    pub is_oathbreaker: bool,
}

impl CommanderRules {
    pub fn from_game_type(name: &str) -> Self {
        let lower = name.trim().to_ascii_lowercase();
        if lower.contains("oathbreaker") {
            CommanderRules {
                enabled: true,
                check_commander_damage: false,
                cast_only_one_per_game: false,
                is_oathbreaker: true,
            }
        } else if lower.contains("brawl") {
            CommanderRules {
                enabled: true,
                check_commander_damage: false,
                cast_only_one_per_game: false,
                is_oathbreaker: false,
            }
        } else if lower.contains("commander") || lower.contains("tiny leaders") {
            CommanderRules {
                enabled: true,
                check_commander_damage: true,
                cast_only_one_per_game: false,
                is_oathbreaker: false,
            }
        } else {
            CommanderRules::default()
        }
    }
}

/// A card in some zone, or a permanent.
#[derive(Clone, Debug)]
pub struct Obj {
    pub id: ObjId,
    /// zone changes so far: an object that changes zones is a new object (rule 400.7), which targets and effects
    /// pointing at the old one don't follow
    pub zcc: u32,
    pub def: Arc<CardDef>,
    pub owner: Seat,
    pub controller: Seat,
    pub zone: Zone,
    pub tapped: bool,
    pub damage: i32,
    /// number of times this permanent has transformed (`PermanentImpl.transformCount`, CR 701.28f)
    pub transform_count: u32,
    /// number of creatures devoured as this entered the battlefield (`DevouredCreaturesCount`)
    pub devoured: i32,
    /// subtypes of creatures devoured as this entered (`TwiceDevouredGoblins`)
    pub devoured_subtypes: Vec<String>,
    /// toughness of the creature sacrificed to emerge this spell (`AdiposeOffspringValue`)
    pub emerged_toughness: Option<i32>,
    /// whether this land entered by being played (`PlayLandWatcher`: `Deep Gnome Terramancer`)
    pub played_as_land: bool,
    /// creatures tapped to convoke this spell (`ConvokedSourcePredicate`, `ConvokedSourceCount`)
    pub convoked: Vec<ObjId>,
    pub counters: Vec<(String, i32)>,
    /// its counters as it last left the battlefield
    pub lki_counters: Vec<(String, i32)>,
    /// its controller as it last left the battlefield (`CreateTokenControllerTargetEffect` after `ExileTargetEffect`)
    pub lki_controller: Option<Seat>,
    /// deathtouch and lifelink it had as it last left the battlefield, granted ones too (Vial Smasher's lifelink
    /// from Eternal Thirst, put into the graveyard by the legend rule)
    pub lki_keywords: Vec<AbilityDef>,
    /// what it was attached to as it last left the battlefield (Path to Redemption's "Sacrifice this: Exile enchanted
    /// creature")
    pub lki_attached_to: Option<(ObjId, u32)>,
    /// the player it was attached to as it last left the battlefield (Curses)
    pub lki_attached_to_player: Option<Seat>,
    /// the permanents attached to it as it last left the battlefield, with their zone-change counts (Zack Fair's
    /// "attach an Equipment that was attached to {this}")
    pub lki_attachments: Vec<(ObjId, u32)>,
    /// its abilities as it last left the battlefield, when effects gave it some (land_type_base): what it triggers
    /// on from the others leaving with it (Eternal Thirst's "Whenever a creature an opponent controls dies" on a
    /// creature dying in the same combat)
    pub lki_def: Option<Arc<CardDef>>,
    pub face_down: bool,
    /// how it came to be face down: the name and image its views show (`BecomesFaceDownCreatureEffect.FaceDownType`)
    pub face_down_as: Option<crate::card::FaceDown>,
    /// face down (cast with morph or disguise, manifested, cloaked) or prototyped: the card it is, while `def` is the
    /// 2/2 face-down creature (`CardDef::face_down`) or the prototype; its card again when it's turned face up or
    /// leaves the stack or the battlefield
    pub face_up: Option<Arc<CardDef>>,
    /// the player it attacks
    pub attacking: Option<Seat>,
    /// the planeswalker it attacks (and its zone change count), if it attacks one
    pub attacking_pw: Option<(ObjId, u32)>,
    /// creatures currently banded with this attacker (`Permanent.getBandedCards`)
    pub banded_cards: Vec<ObjId>,
    /// a battle's protector
    pub protector: Option<Seat>,
    /// how many times its loyalty abilities were activated this turn
    pub loyalty_used: u8,
    /// it entered the battlefield as a kicked spell
    pub kicked: bool,
    /// specific kicker mana cost strings paid as it was cast (e.g. `["{B}", "{R}"]`)
    pub kicked_costs: Vec<String>,
    /// mana value of creature card discarded for kicker cost (`Dralnu's Pet`)
    pub kicked_discard_mv: i32,
    /// cast with Jade Orb of Dragonkind mana: enters with hexproof until controller's next turn
    pub jade_orb_hexproof: bool,
    /// cast with Domri, Chaos Bringer mana: enters with riot
    pub domri_riot: bool,
    /// cast with Abstruse Appropriation: colorless mana may be spent as any color
    pub colorless_as_any_color: bool,
    /// marked by Gandalf of the Secret Fire: exile with 3 time counters and suspend instead of graveyard on resolution
    pub gandalf_suspend: bool,
    /// marked by Mavinda, Students' Advocate: costs {8} more if not targeting a creature you control
    pub mavinda_cast: bool,
    /// marked by Goliath Daydreamer: exile with a dream counter instead of graveyard on resolution
    pub goliath_dream: bool,
    /// marked by Galea, Kindler of Hope: attach to target creature you control when it enters
    pub galea_attach: bool,
    /// it entered the battlefield by resolving as a spell
    pub cast: bool,
    /// `cast` as it last left the battlefield (an ability of it that resolves later looks back)
    pub cast_lki: bool,
    /// the zone it entered the battlefield from, as it last did (the stack for a resolving spell; `cast_from` says
    /// where that spell was cast from): Fblthp, the Lost
    pub entered_from: Option<Zone>,
    /// it was suspected as it last left the battlefield (`Permanent.isSuspected` of its last known information:
    /// Agency Coroner's sacrificed creature)
    pub suspected_lki: bool,
    /// its toughness as it last left the battlefield (Righteous Valkyrie's trigger on a creature already gone)
    pub toughness_lki: Option<i32>,
    /// its power as it last left the battlefield (`SourcePermanentPowerValue`'s last known information)
    pub power_lki: Option<i32>,
    /// +1/+1 counters were put on it since triggers were last checked (`COUNTERS_ADDED`)
    pub p1p1_added: bool,
    /// it has flashback for its mana cost this turn (Stingcaster Mage), while it stays in the graveyard
    pub flashback_turn: Option<u32>,
    /// that flashback costs {0} instead of its mana cost (Archmage's Newt while saddled)
    pub flashback_free: bool,
    /// it has harmonize for its mana cost this turn (Songcrafter Mage), while it stays in the graveyard
    pub harmonize_turn: Option<u32>,
    /// a Case that was solved
    pub solved: bool,
    /// what it was before an effect changed its characteristics (`def`) until end of turn
    pub until_end_of_turn_def: Option<Arc<CardDef>>,
    /// it lost all abilities (`BecomesCreatureTargetEffect`'s `loseAllAbilities`): 1 until end of turn, 2 until it
    /// leaves. Its keyword counters' abilities go too: Java adds them first in layer 6 (`ApplyStatusEffect`)
    pub lost_all: u8,
    /// when a resolved "loses all abilities" (`LoseAllAbilitiesTargetEffect`) applied (0: none): the statics with
    /// earlier timestamps (an Aura's "enchanted creature has flying") give it nothing (613.7)
    pub lost_all_at: u64,
    /// a static "as long as …, it's a creature" applied: the card as it is without it
    pub becomes_base: Option<Arc<CardDef>>,
    /// a Licid turned into an Aura enchantment (`LicidEffect`): the mana cost of its special action to end the effect
    pub licid_aura: Option<String>,
    /// the Auras whose "enchanted … is a …" (`BecomesCreatureAttachedEffect`) `def` has, in timestamp order
    pub becomes_auras: Vec<ObjId>,
    /// the Auras' "is a creature" applied over a def it had until end of turn (`until_end_of_turn_def`): as that
    /// ends, they apply again over what it was before (Witness Protection on an animated Restless Spire)
    pub becomes_over_eot: bool,
    /// lands given basic land types by a static (Urborg): the land without them, and the types given
    pub land_type_base: Option<(Arc<CardDef>, Vec<String>, Vec<AbilityDef>)>,
    /// abilities granted by attached Auras or Equipment (`GainAbilityAttachedEffect`): `(ability_index, attachment_id,
    /// attachment_zcc)`
    pub granted_attachments: Vec<(usize, ObjId, u32)>,
    /// the creature type chosen as it entered (Cavern of Souls)
    pub chosen_type: Option<String>,
    /// the player chosen as it entered (`ChoosePlayerEffect`)
    pub chosen_player: Option<Seat>,
    /// secretly chosen opponent and whether they have been revealed (`ChooseSecretOpponentEffect`)
    pub secret_opponent: Option<(Seat, bool)>,
    /// the card name chosen as it entered (Petrified Hamlet), while it's on the battlefield
    pub chosen_name: Option<String>,
    /// the color chosen as it entered (`ChooseColorEffect`, `Shimmerwilds Growth`)
    pub chosen_color: Option<crate::card::Color>,
    /// the lines a permanent adds to its rules in a view, by key (`Permanent.addInfo`: "Chosen color: Black")
    pub info: Vec<(String, String)>,
    /// prepared: the copy of its prepare spell in exile
    pub prepared_copy: Option<ObjId>,
    /// a prepared copy: the permanent (and its zone change count) whose copy it is
    pub prepared_for: Option<(ObjId, u32)>,
    /// in exile, in the zone of the source (and its zone change count) that exiled it (`CardUtil.getExileZoneId`)
    pub exiled_with: Option<(ObjId, u32)>,
    /// previous `exiled_with` preserved across moving out of exile (for `VoltaicVisionaryTriggeredAbility`)
    pub last_exiled_with: Option<(ObjId, u32)>,
    /// it transformed on the battlefield (not entered transformed): its card's other face is a card of its own
    pub transformed_in_place: bool,
    /// it flipped on the battlefield (`PermanentImpl.flip`)
    pub flipped: bool,
    /// soulbond partner `(ObjId, zcc)` while both remain creatures on the battlefield under the same controller
    pub paired_with: Option<(ObjId, u32)>,
    /// whether this creature is its controller's Ring-bearer
    pub ring_bearer: bool,
    /// how many times this permanent's squad cost was paid
    pub squad_count: i32,
    /// a Room permanent's doors, left and right: unlocked or not
    pub doors: [bool; 2],
    /// the half of a Room cast (0 left, 1 right): its door unlocks as the Room enters
    pub room_cast: Option<usize>,
    /// a fused split card being cast with both halves: its mana is paid before targets (`Spell.activate`)
    pub fused_cast: bool,
    /// the turn it was foretold (exiled face down from hand), while it stays in exile
    pub foretold_turn: Option<u32>,
    /// the turn it became plotted, while it stays in exile
    pub plotted_turn: Option<u32>,
    /// suspended: in exile with time counters, from its suspend ability
    pub suspended: bool,
    /// the zone it was cast from, as a spell
    pub cast_from: Option<Zone>,
    /// a spell Cavern of Souls' mana was spent on: it can't be countered
    pub uncounterable: bool,
    /// the X it was cast with, while it's on the battlefield
    pub cast_x: i32,
    /// a spell's controller and mana value as it was countered, for following effects such as Illumination
    pub countered_spell_lki: Option<(Seat, i32)>,
    /// what it was before an effect changed its characteristics (`def`) for as long as it stays on the battlefield
    pub printed_def: Option<Arc<CardDef>>,
    /// a land's card as it was before Leyline of the Guildpact made it every basic land type
    pub pre_guildpact: Option<Arc<CardDef>>,
    /// under it, each ability's index in `pre_guildpact` (None: the any-color one it added)
    pub guildpact_order: Vec<Option<usize>>,
    /// what it entered as a copy of (Mockingbird): its copiable values, which a copy of it copies
    pub copied_def: Option<Arc<CardDef>>,
    /// what it became a copy of until end of turn (Mirage Mirror): the latest copy effect, so its copiable values
    pub eot_copy: Option<Arc<CardDef>>,
    /// the permanent (and its zone change count) this Aura is attached to
    pub attached_to: Option<(ObjId, u32)>,
    /// the player this Aura (e.g. a Curse) is attached to
    pub attached_to_player: Option<Seat>,
    /// cast as its adventure: the whole card, while `def` is the adventure's
    pub adventurer: Option<Arc<CardDef>>,
    /// a modal double-faced card played as its back face: the whole card, back when it leaves the battlefield
    pub front: Option<Arc<CardDef>>,
    /// a spell cast with flashback: exiled instead of going anywhere else from the stack
    pub flashback: bool,
    /// harmonize: the creature chosen to tap for the cost, while this is cast
    pub harmonize_tap: Option<ObjId>,
    /// cast with its escape cost: on the stack, and on the battlefield as the permanent it became (cleared as it leaves)
    pub escaped: bool,
    /// the player the attacker this ninja's ninjutsu returned was attacking
    pub ninjutsu_defender: Option<Seat>,
    /// and the planeswalker it attacked, if one
    pub ninjutsu_pw: Option<(ObjId, u32)>,
    /// a spell cast with sneak: the player and planeswalker the attacker it returned was attacking, the permanent it
    /// becomes entering tapped and attacking it (702.190b, `SneakAbility.getSneakDefenders`)
    pub sneak_defender: Option<(Seat, Option<(ObjId, u32)>)>,
    /// the permanent chosen as it entered (`ChooseCreatureEffect`), kept after it leaves
    pub chosen: Option<(ObjId, u32)>,
    /// a Class's level (1 until it gains another)
    pub class_level: u32,
    /// the level it had as it last left the battlefield (its look-back: Scavenger's Talent sacrificed with others)
    pub lki_class_level: u32,
    /// exerted: doesn't untap during its controller's next untap step
    pub exerted: bool,
    /// how many times its power-up ability was activated (once each game, for this object, unless an effect allows
    /// more: Wonder Man, Hollywood Hero)
    pub powered_up: u8,
    /// keyword statuses a permanent has while it stays (renowned, an exhaust ability activated), by name
    pub marks: Vec<String>,
    /// whether its tribute was paid, the last time it entered (Java's `tributeValue` state value, by card: it stays
    /// as the card changes zones)
    pub tribute: Option<bool>,
    /// creature types and base power and toughness it has until it leaves the battlefield (Evolved Sleeper: each
    /// "becomes" replaces its creature types)
    pub creature_types: Option<Vec<String>>,
    pub base_pt: Option<(i32, i32)>,
    /// when `base_pt` was set (`Game::timestamp`): layer 7b applies in timestamp order
    pub base_pt_at: u64,
    /// when it last entered the battlefield (`Game::timestamp`): its static abilities' effects' timestamp
    pub entered_at: u64,
    /// regeneration shields until end of turn
    pub regen_shields: u32,
    /// "if this creature would die, exile it instead" for as long as it stays (Can't Stay Away)
    pub exile_instead_of_dying: bool,
    /// unearthed: exiled if it would leave the battlefield (`UnearthLeavesBattlefieldEffect`)
    pub unearthed: bool,
    /// `DamagedByControlledWatcher`: the turn, and the players whose sources dealt it damage that turn (bits)
    pub damaged_by: (u32, u8),
    /// it lost all abilities while this source (and zone-change count) is on the battlefield: the source, and its
    /// card as it was
    pub lost_abilities: Option<(ObjId, u32, Arc<CardDef>)>,
    /// in exile: this player may play it through the end of this turn number
    pub may_play: Option<(Seat, u32)>,
    /// `may_play` ends at the beginning of that turn's end step instead (`Duration.UntilYourNextEndStep`)
    pub may_play_end_step: bool,
    /// `may_play` lasts only while its player controls this permanent, as it was (`Duration.WhileControlled`)
    pub may_play_while: Option<(ObjId, u32)>,
    /// `may_play` holds only while this is true for its player (`CardUtil.makeCardPlayable`'s condition: Possibility
    /// Technician's "if you control a Kavu")
    pub may_play_if: Option<fn(&Game, Seat) -> bool>,
    /// mana of any type can be spent to cast it (while it may be played from exile)
    pub any_mana: bool,
    /// while it may be played from exile, it's cast without paying its mana cost (Oracle's Vault)
    pub play_free: bool,
    /// exiled face down, yet playable (`ExileFaceDownYouMayPlayAsLongAsExiledTargetEffect`: Black Cat): choosing it
    /// first asks whether to only look at it
    pub exiled_face_down: bool,
    /// it may be played from exile only by casting it (not played as a land)
    pub cast_only: bool,
    /// cast from exile, it costs this much more (Elite Spellbinder)
    pub play_tax: u32,
    /// cast from exile, its mana cost is this instead (airbend's {2}: `setCastSourceIdWithAlternateMana`)
    pub play_cost: Option<crate::card::ManaCost>,
    /// played from exile as a land, it enters tapped (Lightstall Inquisitor's `CardMorEnteringTappedEffect`)
    pub play_tapped: bool,
    /// cast from exile, it costs this much more as it's paid, but not in the playable check (Lightstall
    /// Inquisitor's `setCastSourceIdWithAlternateMana`: its mana cost plus {1})
    pub pay_tax: u32,
    /// cast for its warp cost (on the stack, then on the battlefield)
    pub warped: bool,
    /// cast for its evoke cost
    pub evoked: bool,
    /// cast via its prowl alternative cost (`ProwlCostWasPaidCondition`)
    pub prowled: bool,
    /// the phyrexian symbols of its cost paid with 2 life each as it was cast (on the stack, then on the
    /// battlefield: compleated)
    pub phyrexian_paid: i32,
    /// cast for its `AlternativeCostSourceAbility`'s costs (`AlternativeCostSourceAbility.getActivatedStatus`:
    /// Baleful Mastery's "if the {1}{B} cost was paid")
    pub alternative_paid: bool,
    /// cast for its impending cost (kept from the stack to the battlefield)
    pub impending: bool,
    /// cast for its dash cost
    pub dashed: bool,
    /// the mana of each color spent to cast it (WUBRG)
    pub spent_colors: [u32; 5],
    /// cast for its blitz cost (until it leaves the battlefield)
    pub blitzed: bool,
    /// cast with its offspring cost paid
    pub offspring: bool,
    /// cast with its gift promised (a permanent's: `GiftWasPromisedCondition` as it enters)
    pub gift_promised: bool,
    /// in exile after warp: its owner may cast it from this turn number on
    pub warp_from: Option<u32>,
    /// the mana spent to cast it, as a spell (`ManaSpentToCastCount`)
    pub mana_spent: u32,
    /// of it, the mana a Treasure made (`ManaPaidSourceWatcher.getTreasurePaid`)
    pub treasure_spent: u32,
    /// mana from Desert / Cave / Artifact / Creature sources spent to cast this spell
    pub desert_spent: u32,
    pub cave_spent: u32,
    pub artifact_spent: u32,
    pub creature_spent: u32,
    /// greatest power among creatures controlled as this spell was cast (`LifestreamsBlessingWatcher`)
    pub cast_greatest_power: i32,
    /// mana value of creature returned for web-slinging (`ScarletSpiderBenReillyValue`)
    pub web_slung_mv: i32,
    /// extra +1/+1 counters granted when entering from a mana rider (`Wookiee Mystic`)
    pub enter_p1p1: i32,
    /// Laquatus's Champion / Soul Scourge: target player remembered by ETB trigger for LTB trigger
    pub linked_player: Option<Seat>,
    /// `JeweledAmulet`: mana spent to put charge counter on this permanent
    pub jeweled_mana: Option<Mana>,
    /// `VolosJournalToken`: creature types noted on this artifact
    pub noted_types: Vec<String>,
    /// `KaitoDancingShadow`: turn on which this planeswalker may activate loyalty abilities twice
    pub extra_loyalty_turn: Option<u32>,
    /// Ravenous Wampa: toughness of creature sacrificed to pay monstrous cost
    pub sacrificed_toughness: i32,
    /// of it, the mana a snow source made (`ManaPaidSourceWatcher.getSnowPaid`)
    pub snow_spent: u32,
    /// of it, the snow mana spent by color WUBRG (`ManaPaidSourceWatcher.checkSnowColor`)
    pub snow_spent_colors: [u32; 5],
    /// the turn it last entered the battlefield
    pub entered_turn: u32,
    /// the turn and how many times this permanent became a target in it
    pub targeted: (u32, Seat, u32),
    /// exiled "on an adventure": its owner may cast the creature from exile
    pub on_adventure: bool,
    /// the zone Java keeps for an adventurer card's adventure part (`CardWithSpellOption`): it follows the card,
    /// except when the card goes onto the stack or the battlefield or leaves the battlefield
    pub adventure_zone: Zone,
    /// a dungeon in the command zone: the room its venture marker is in (`Dungeon.currentRoom`), by its index
    pub room: Option<usize>,
    /// when it was attached (`Game.attach_clock`)
    pub attached_at: u64,
    /// where what it gives as an attachment ("equipped creature has …") registers in Java's trigger order: after
    /// every object there was as it was attached, as a Class level's ability does
    pub attached_key: u64,
    /// the attackers it blocks
    pub blocking: Vec<ObjId>,
    /// how many attackers it was declared to block (Java's `blocking` count: an attacker leaving combat doesn't
    /// lower it)
    pub blocks: u32,
    /// blocked this combat (stays blocked if its blockers leave)
    pub blocked: bool,
    /// an attacker's blockers, in the order they were declared (Java's `CombatGroup.blockers`)
    pub blocked_by: Vec<ObjId>,
    /// came under its controller's control since their most recent turn began (summoning sickness)
    pub sick: bool,
    /// a token made from a token class: the class, the set its image was looked for in, and which image the random
    /// pick took (`TokenRepository.findPreferredTokenInfo`), for its view
    pub token_image: Option<(String, String, u32)>,
    /// dealt damage by a source with deathtouch since the last check
    pub deathtouched: bool,
    /// a token: it exists only on the battlefield
    pub token: bool,
    /// an emblem with a card's abilities (`EmblemOfCard`, a Career twist's): its view shows the card's printing
    pub card_emblem: bool,
    /// a non-card Career mode banner in the command zone (Horde, Archenemy scheme deck, 2HG, Trial Objective, Emblem Twist)
    pub mode_banner: bool,
    /// where its triggered abilities sit in Java's `TriggeredAbilities` map (registered as cards are loaded, tokens as
    /// they're created): abilities that trigger on the same event wait in this order
    pub trigger_order: u64,
    /// whether `trigger_order` came from `ShadowStart` (vs falling back to `id.0` on legacy `-1` recordings)
    pub trigger_order_recorded: bool,
    /// a Class's levels gained (on the battlefield), with where the abilities they add are in trigger order
    pub class_gained: Vec<(u32, u64)>,
    /// phased out (702.26): still on the battlefield (its zone), but treated as though it doesn't exist, so it's
    /// off `Game::battlefield` and on `Game::phased`; it phases in as its controller's untap step begins
    pub phased_out: bool,
    /// it phased out indirectly (attached to a permanent that phased out): it phases in only with that one
    pub phased_indirect: bool,
    /// the melded permanent's two cards (`MeldCard`'s top and bottom halves), while it's on the battlefield: where
    /// it leaves to, they go
    pub melded: Vec<ObjId>,
    /// a mutated permanent's cards merged with it, in the order they mutated (`PermanentImpl.mutations`): outside
    /// the game while it stays, they go where it goes as it leaves
    pub merged: Vec<ObjId>,
    /// of them, the one on top, if one went over (`topMutation`): the permanent has its characteristics
    pub merged_top: Option<ObjId>,
    /// a mutated permanent: its own card as it was before the first mutation, while `def` is the merged permanent
    /// (the top card's characteristics, every card's abilities)
    pub merge_base: Option<Arc<CardDef>>,
    /// cards exiled to pay this spell's delve cost (`MurktideRegentValue`)
    pub delved_cards: Vec<ObjId>,
    /// `EchoAbility`: the controller for whom echo has already triggered on this permanent
    pub echo_paid: Option<Seat>,
    /// creature cast from suspend gains haste as it enters (702.62a)
    pub suspended_haste: bool,
    /// CR 903.3: commander designation persists across all zones
    pub is_commander: bool,
    /// Oathbreaker signature spell in the command zone
    pub is_signature_spell: bool,
    /// CR 903.9a/b: zcc at which this commander moved to graveyard/exile/hand/library and awaits return-to-command-zone choice
    pub commander_zone_pending: Option<u32>,
    /// token created via `EmbalmEffect` (`VizierOfManyFacesCopyApplier`)
    pub embalmed_token: bool,
    /// `ChooseTwoBasicLandTypesEffect` (`Illusionary Terrain`)
    pub chosen_basic_land_pair: Option<(String, String)>,
    /// may spend mana as though it were mana of any color to cast this card (`Intellect Devourer`)
    pub play_any_color: bool,
    /// when this resolving spell would go to graveyard, exile it linked to `(src, src_zcc)` (`Forger's Foundry`, `Rod of Absorption`)
    pub exile_on_resolve_to: Option<(ObjId, u32)>,
    /// played from graveyard via `Serra Paragon` (dies -> exile it and controller gains 2 life)
    pub serra_paragon_played: bool,
    /// played from graveyard via `The Eighth Doctor` (would leave bf -> exile instead)
    pub eighth_doctor_played: bool,
    /// exiled by `Chiss-Goria, Forge Tyrant`: `(src, src_zcc, turn)` playable as artifact once with affinity
    pub chiss_goria_affinity: Option<(ObjId, u32, u32)>,
    /// exiled by `Prowl, Stoic Strategist`: `(prowl_id, prowl_zcc)`
    pub prowl_exiled_by: Option<(ObjId, u32)>,
    /// last card name(s) put into graveyard to pay `JestersScepterCost`
    pub jester_last_names: Vec<String>,
    /// starting loyalty override for `Ob Nixilis, the Adversary` Casualty X copy
    pub ob_nixilis_starting_loyalty: Option<i32>,
    /// `CelestialReunionAbility`: creature type chosen when optional behold cost was paid
    pub celestial_reunion_type: Option<String>,
    /// `Apex Observatory`: chosen card type shared among two craft materials
    pub apex_chosen_type: Option<CardType>,
    /// `Ice Cauldron`: last noted type and amount of mana spent on activation
    pub ice_cauldron_mana: Option<Mana>,
    /// `Ice Cauldron`: exiled nonland card castable by `Seat` while it remains exiled
    pub ice_cauldron_castable: Option<Seat>,
    /// `Krovikan Vampire`: `(vampire_id, vampire_zcc, controller)` for sacrifice-on-lose-control
    pub krovikan_owner: Option<(ObjId, u32, Seat)>,
    /// `Opposition Agent`: card exiled while opponent searched, playable by `Seat` with any color
    pub opp_agent_playable: Option<Seat>,
    /// `Shared Fate`: face-down exiled card playable by `Seat`
    pub shared_fate_for: Option<Seat>,
    /// `Uvilda, Dean of Perfection`: owner removing hone counters on upkeep while exiled
    pub uvilda_hone_owner: Option<Seat>,
    /// `Uvilda, Dean of Perfection`: castable with `{4}` discount after last hone counter removed
    pub uvilda_cast_discount: bool,
}

impl Obj {
    /// suspected (`Permanent.isSuspected`): it has menace and can't block, until it leaves or stops being suspected
    pub fn suspected(&self) -> bool {
        self.marks.iter().any(|m| m == "suspected")
    }

    /// `Permanent.setSuspected`
    pub fn set_suspected(&mut self, value: bool) {
        self.marks.retain(|m| m != "suspected");
        if value {
            self.marks.push("suspected".into());
        }
    }

    /// Where Java's numbering of its abilities starts: a permanent showing its back face (entered transformed, a
    /// battle's back face cast, or transformed on the battlefield) has its back face's card's abilities, whose spell
    /// ability comes first (`TransformingDoubleFacedCardHalf`, `PermanentCard.copyFromCard`: Brigid, Doun's Mind's
    /// {G} is `a1`). A land back face's play-land ability isn't among them
    /// (`TransformingDoubleFacedCardHalf.getAbilities`: Treasure Cove's "{T}, Sacrifice a Treasure" is `a1`).
    pub fn java_ability_offset(&self) -> usize {
        usize::from(
            self.zone == Zone::Battlefield
                && self
                    .front
                    .as_ref()
                    .and_then(|f| f.transform_back.as_ref())
                    .is_some_and(|b| !b.types.contains(&CardType::Land)),
        )
    }

    /// Sets a line of its view's rules (`Permanent.addInfo`, with `CardUtil.addToolTipMarkTags`)
    pub fn add_info(&mut self, key: &str, text: &str) {
        let line = format!("<font color = 'blue'>{}</font>", text);
        match self.info.iter_mut().find(|(k, _)| k == key) {
            Some(x) => x.1 = line,
            None => self.info.push((key.to_string(), line)),
        }
    }

    /// Its copiable values: what it's a copy of, or its card before other effects changed it
    pub fn copiable(&self) -> Arc<CardDef> {
        // (an Aura's or a static's "is a …" isn't copiable: Frogify's creature is copied as it's printed)
        self.eot_copy
            .clone()
            .or_else(|| self.copied_def.clone())
            .or_else(|| self.printed_def.clone())
            .or_else(|| self.until_end_of_turn_def.clone().filter(|_| self.becomes_base.is_none()))
            .or_else(|| self.becomes_base.clone())
            .or_else(|| self.until_end_of_turn_def.clone())
            // what a static's land types or an effect's granted abilities added isn't copiable (a cipher's trigger
            // stays off a token copy of its creature)
            .or_else(|| self.land_type_base.as_ref().map(|(b, _, _)| b.clone()))
            .unwrap_or_else(|| self.def.clone())
    }

    pub fn name(&self) -> &str {
        &self.def.name
    }

    pub fn is(&self, t: CardType) -> bool {
        self.def.is(t)
    }

    pub fn has(&self, ability: &AbilityDef) -> bool {
        self.def.has(ability)
    }

    pub fn counter(&self, name: &str) -> i32 {
        self.counters.iter().filter(|(n, _)| n == name).map(|(_, k)| *k).sum()
    }

    pub fn add_counters(&mut self, name: &str, amount: i32) {
        if amount > 0 && name == "+1/+1" {
            self.p1p1_added = true;
        }
        match self.counters.iter_mut().find(|(n, _)| n == name) {
            Some(c) => c.1 += amount,
            None => self.counters.push((name.to_string(), amount)),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Player {
    /// `UserData.autoTargetLevel` 2 (Java's AI players): auto-choice picks any target, feel-bad or not
    pub auto_target_all: bool,
    /// `UserData.autoTargetLevel` 0: never auto-choose targets even when only one is legal
    pub auto_target_off: bool,
    /// asked at every priority, in every step: a seat whose skip settings aren't the default ones (Java logs its passes)
    pub every_priority: bool,
    /// `UserData.confirmEmptyManaPool` off: passes with mana in the pool without being asked
    pub no_pool_check: bool,
    /// mana in the pool always pays automatically: the Java AI's pool, whose stock (`ManaPool.setStock`) is set on
    /// the copy each dialog's stand-in player gets, never on its own
    pub no_stock: bool,
    /// the cards in its sideboard (only counted: `OpenSideboardHint`)
    pub sideboard: usize,
    /// the names of the dungeons it completed this game (`CompletedDungeonWatcher`)
    pub completed_dungeons: Vec<String>,
    /// how many times the Ring has tempted this player (`TemptedByTheRingWatcher`)
    pub tempted_count: u32,
    /// this player's `The Ring` emblem in the command zone
    pub ring_emblem: Option<ObjId>,
    /// the sideboard's cards, when the game knows them (shadow games' `sideboardCards`), in Java's order: what
    /// Learn can reveal
    pub outside: Vec<ObjId>,
    pub life: i32,
    pub counters: Vec<(String, i32)>,
    pub hand: Vec<ObjId>,
    /// top first
    pub library: Vec<ObjId>,
    pub graveyard: Vec<ObjId>,
    pub lost: bool,
    pub won: bool,
    /// the game is a draw for them (`Player.drew`: an infinite loop they agreed to call a draw)
    pub drew: bool,
    pub lands_played: u32,
    pub mana_pool: Mana,
    /// the pool's mana one by one in the order it was made (kind 0-4 WUBRG, 5 colorless), and whether a snow
    /// permanent made it: Java's `ManaPoolItem`s, which a payment takes from the first that has the kind, and whose
    /// source a snow symbol's filter checks. Kept in line with `mana_pool` by `sync_pool_units`
    /// (and, third, whether a Treasure made it: `ManaPaidSourceWatcher`'s treasure count)
    pub pool_units: Vec<(u8, bool, bool)>,
    /// parallel source-type bitmask per unit in `pool_units`:
    /// 1=Desert, 2=Cave, 4=Artifact, 8=Creature, 16=BasicLand, 32=SpecialPayment, 64=Land
    pub pool_source_flags: Vec<u8>,
    /// how much of the pool's {R} lasts until end of combat (firebending)
    pub combat_red: u32,
    /// how much of each kind of the pool's mana lasts until end of turn (`UntilEndOfTurnManaEffect`: mana added with
    /// Java's `emptyOnTurnsEnd`, kept as steps and phases end until the end phase)
    pub eot_mana: Mana,
    /// conditional mana made for a payment that couldn't spend it: (the mana, its source, the ability's index); a
    /// later spell it can pay for spends it (`ConditionalMana` in Java's pool)
    pub conditional_pool: Vec<(Mana, ObjId, usize)>,
    /// the pool as the player last acted at priority (`ManaPool.setStock`): mana there since isn't fresh, and
    /// a payment spends only fresh mana unless the player unlocks it
    pub mana_stock: Mana,
    pub passed: bool,
    /// drew from an empty library since the last state-based check
    pub drew_from_empty: bool,
    /// can't gain life for the rest of the game (Screaming Nemesis)
    pub cant_gain_life: bool,
    /// no maximum hand size for the rest of the game (`MaximumHandSizeControllerEffect` set to `Integer.MAX_VALUE`
    /// for `Duration.EndOfGame`: Sea Gate Restoration)
    pub no_max_hand_size: bool,
    /// the maximum hand size reduced by this for the rest of the game (`MaximumHandSizeControllerEffect(n,
    /// Duration.EndOfGame, REDUCE)`: Inspired Idea)
    pub max_hand_reduction: u32,
    /// number of upcoming draw steps this player must skip (`SkipNextDrawStepControllerEffect`)
    pub skip_next_draws: u32,
    /// declared an attacker this turn (`PlayerAttackedWatcher`)
    pub attacked: bool,
    /// the attackers declared this turn, over every combat (`PlayerAttackedWatcher.getNumberOfAttackersCurrentTurn`)
    pub attackers_this_turn: u32,
    /// life lost this turn
    pub life_lost: i32,
    pub life_lost_combat: i32,
    /// cards drawn this turn
    pub drawn: u32,
    /// of those, drawn during a draw step (`CardsDrawnDuringDrawStepWatcher`)
    pub drawn_in_draw_step: u32,
    /// noncreature spells cast this turn
    pub noncreature_cast: u32,
    /// cast a non-Lemur creature spell with flying this turn
    pub flier_cast: bool,
    /// times they gained life this turn
    pub life_gains: u32,
    /// life they gained this turn
    pub life_gained: i32,
    /// spells they cast this turn, and how many of them were instants or sorceries
    pub spells_cast: u32,
    /// first spell they cast this turn `(id, zcc)` (`FirstSpellCastThisTurnWatcher`: Maelstrom Nexus)
    pub first_spell_cast: Option<(ObjId, u32)>,
    /// first spell they cast from exile this turn `(id, zcc)` (`WildMagicSorcererWatcher`: Wild-Magic Sorcerer)
    pub first_spell_from_exile: Option<(ObjId, u32)>,
    pub instants_sorceries_cast: u32,
    /// the names of the spells they cast this game, in order (`ApproachOfTheSecondSunWatcher`)
    pub cast_this_game: Vec<String>,
    /// spells they cast last turn (`CastSpellLastTurnWatcher.getAmountOfSpellsCastOnPrevTurn`)
    pub spells_cast_last_turn: u32,
    /// permanents sacrificed this turn (`PermanentsSacrificedWatcher`)
    pub sacrificed: u32,
    /// mana spent on spells this turn (`ExpendWatcher`)
    pub expended: u32,
    /// energy counters paid or lost this turn (`EnergySpentOrLostWatcher`)
    pub energy_spent_this_turn: i32,
    /// number of turns this player has begun this game (`SarkhansScornWatcher`)
    pub turns_begun: i32,
    /// players this player attacked during their most recent turn (`AvengeWatcher`, `OKagachiVengefulKamiWatcher`)
    pub attacked_players_last_turn: Vec<Seat>,
    /// whether this player was dealt combat damage since their last turn ended (`MarchesaResoluteMonarchWatcher`)
    pub combat_damaged_since_last_turn: bool,
    /// `BlockedOrBeenBlockedSinceYourLastUpkeepWatcher`: permanents (id, zcc) that blocked or were blocked since this player's last upkeep
    pub blocked_or_been_blocked_since_upkeep: Vec<(ObjId, u32)>,
    /// `AttackedOrBlockedSinceYourLastUpkeepWatcher` (`Shape of the Wiitigo`): permanents (id, zcc) that attacked or blocked since this player's last upkeep
    pub attacked_or_blocked_since_upkeep: Vec<(ObjId, u32)>,
    /// `PerchProtectionEffect`: this player's life total can't change until their next turn
    pub life_cant_change_until_next_turn: bool,
    /// lands that entered under their control this turn (`LandfallWatcher`)
    pub lands_entered: u32,
    /// can't cast noncreature spells during this turn (an opponent's Ranger-Captain of Eos)
    pub no_noncreature_turn: Option<u32>,
    /// can't cast spells during this turn (an opponent's Silence)
    pub no_spells_turn: Option<u32>,
    /// a permanent they controlled left the battlefield this turn (`RevoltWatcher`)
    pub permanent_left: bool,
    /// the city's blessing (ascend: `DesignationType.CITYS_BLESSING`), for the rest of the game
    pub citys_blessing: bool,
    /// speed (start your engines!): 0 until a permanent with it is theirs, then 1 to 4
    pub speed: u8,
    /// an enduring story (storied: `DesignationType.ENDURING_STORY`), for the rest of the game
    pub enduring_story: bool,
    /// nonland permanents that entered under their control this turn (celebration)
    pub nonlands_entered: u32,
    /// permanent cards put into their graveyard this turn (`DescendedWatcher`)
    pub descended: u32,
    /// life lost last turn (`PlayerLostLifeWatcher.getLifeLostLastTurn`)
    pub life_lost_last_turn: i32,
    /// whether this player was dealt noncombat damage this turn / last turn (`OpponentDealtNoncombatDamageCondition`)
    pub noncombat_damaged: bool,
    pub noncombat_damaged_last_turn: bool,
    /// "you gain hexproof until end of turn" (Lazotep Plating): the turn
    pub hexproof_turn: Option<u32>,
    /// the last turn a permanent entered face down under their control or they turned one face up (Oblivious
    /// Bookworm's watcher)
    pub face_down_turn: Option<u32>,
    /// can't cast instant or sorcery spells during this turn, their next one when it was set (Sphinx's Decree)
    pub no_instants_sorceries_turn: Option<u32>,
    /// can't cast creature or planeswalker spells until the end of this turn (Single Combat's "until the end of your
    /// next turn", the turn of its controller's next one)
    pub no_creatures_planeswalkers_until: Option<u32>,
    /// may activate the loyalty abilities of planeswalkers they control twice during this turn (Urza Assembles the
    /// Titans' chapter III)
    pub loyalty_twice_turn: Option<u32>,
    /// this seat's commanders (1, or 2 for Partner/Background/Oathbreaker + Signature Spell)
    pub commanders: Vec<ObjId>,
    /// number of times each commander has been cast from the command zone this game (for +{2} commander tax)
    pub commander_casts: Vec<(ObjId, u32)>,
    /// cumulative combat damage dealt to this player by each commander (CR 903.10a: 21 = loss)
    pub commander_damage: Vec<(ObjId, i32)>,
    /// WUBRG color identity derived from this player's commanders (for Command Tower / Arcane Signet)
    pub color_identity: [bool; 5],
    /// chosen companion card in `Zone::Outside` (revealed before game start)
    pub companion: Option<ObjId>,
    /// whether this player has already used the {3} companion special action this game
    pub companion_used: bool,
    /// this player's life total as the current turn began (`SengirTheDarkBaronWatcher`)
    pub start_of_turn_life: i32,
}

impl Player {
    /// `pool_units` in line with `mana_pool`: mana added without a unit (an effect's) comes last and isn't snow;
    /// mana gone without one (undone, emptied) leaves from the last units of its kind
    pub fn sync_pool_units(&mut self) {
        while self.pool_source_flags.len() < self.pool_units.len() {
            self.pool_source_flags.push(0);
        }
        self.pool_source_flags.truncate(self.pool_units.len());
        for k in 0..6u8 {
            let have = if k < 5 { self.mana_pool.colored[k as usize] } else { self.mana_pool.colorless } as usize;
            let mut n = self.pool_units.iter().filter(|u| u.0 == k).count();
            while n > have {
                if let Some(at) = self.pool_units.iter().rposition(|u| u.0 == k) {
                    self.pool_units.remove(at);
                    self.pool_source_flags.remove(at);
                }
                n -= 1;
            }
            for _ in n..have {
                self.pool_units.push((k, false, false));
                self.pool_source_flags.push(0);
            }
        }
    }

    /// mana made by a source, snow or not, a Treasure or not, into the pool
    pub fn add_pool_mana(&mut self, m: Mana, snow: bool, treasure: bool) {
        self.add_pool_mana_flagged(m, snow, treasure, 0);
    }

    /// mana made by a source with source-type bitmask (`1=Desert, 2=Cave, 4=Artifact, 8=Creature`)
    pub fn add_pool_mana_flagged(&mut self, m: Mana, snow: bool, treasure: bool, flags: u8) {
        self.sync_pool_units();
        for k in 0..6u8 {
            let n = if k < 5 { m.colored[k as usize] } else { m.colorless };
            for _ in 0..n {
                self.pool_units.push((k, snow, treasure));
                self.pool_source_flags.push(flags);
            }
        }
        for c in 0..5 {
            self.mana_pool.colored[c] += m.colored[c];
        }
        self.mana_pool.colorless += m.colorless;
    }
}

/// What a target is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Player(Seat),
    Obj(ObjId),
}

/// A target as a player tells it from others (`Game::target_looks`)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetLook {
    Itself(Target),
    Permanent {
        name: String,
        def: LookDef,
        token: bool,
        controller: Seat,
        tapped: bool,
        /// the player or permanent it attacks
        attacking: (Option<Seat>, Option<(ObjId, u32)>),
        /// power, toughness and damage
        size: (i32, i32, i32),
        counters: Vec<(String, i32)>,
    },
}

/// A permanent's abilities, colors and types: two Goblin tokens may be different cards
#[derive(Clone, Debug)]
pub struct LookDef(pub(crate) Arc<CardDef>);

impl PartialEq for LookDef {
    fn eq(&self, other: &LookDef) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl Eq for LookDef {}

/// Cards revealed while an object resolves (`GameState.revealed`, cleared at priority): its source, the source's zone
/// change count, whether the title has it in parentheses (`DiscardCardYouChooseTargetEffect`) and the cards with the
/// zones they were revealed from
#[derive(Clone, Debug)]
pub struct Revealed {
    pub source: ObjId,
    pub zcc: u32,
    pub paren: bool,
    pub cards: Vec<(ObjId, Zone)>,
}

/// Cards a player looked at while an object resolves (`GameState.lookedAt`, `Player.lookAtCards`): who looked, the
/// source and its zone change count (in the title unless `bare`: Mishra's Bauble's is its id name alone), the cards
#[derive(Clone, Debug)]
pub struct LookedAt {
    pub viewer: Seat,
    pub source: ObjId,
    pub zcc: u32,
    pub bare: bool,
    pub cards: Vec<ObjId>,
}

/// A combat requirement a resolved effect made (`RequirementEffect` until end of turn or of combat)
#[derive(Clone, Debug, PartialEq)]
pub struct Requirement {
    pub kind: RequirementKind,
    /// the permanent it's about, with its zone change count
    pub obj: (ObjId, u32),
    /// `MustBlock`: the attacker it must block, with its zone change count
    pub attacker: Option<(ObjId, u32)>,
    pub end_of_combat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequirementKind {
    /// all creatures able to block it do so
    BlockedByAll,
    /// it must be blocked this combat if able (by at least one creature)
    MustBeBlockedByAtLeastOne,
    /// it attacks if able
    Attacks,
    /// it blocks `attacker` if able
    MustBlock,
}

/// A combat group as views show it (`Combat.groups`): an attacker, in the order they attacked, and once it's left the
/// battlefield what its group was then (Java keeps the group: its defender, blocked, and blockers)
#[derive(Clone, Debug)]
pub struct CombatGroup {
    pub attacker: ObjId,
    pub left: Option<(Seat, Option<ObjId>, bool, Vec<ObjId>)>,
}

/// A card spliced onto a spell: the card, its targets and their zone change counters.
pub type Spliced = (ObjId, Vec<Vec<Target>>, Vec<Vec<u32>>);

/// The event the triggers being checked trigger on, as far as `AdditionalTriggersEffect` asks
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TriggerCause {
    /// a permanent entering
    Entered(ObjId),
    /// a permanent dying
    Died(ObjId),
    /// a permanent leaving the battlefield (to any non-graveyard zone)
    Left(ObjId),
    /// creatures attacking (`ATTACKER_DECLARED`, `DECLARED_ATTACKERS`)
    Attacked,
    /// a player gaining life (`GAINED_LIFE`)
    GainedLife(Seat),
}

#[derive(Clone, Debug)]
pub struct StackItem {
    /// the spell's card, or the source of an ability
    pub card: ObjId,
    /// a trigger of a card-defined delayed triggered ability (`Game::delayed_triggers`): its holder object, whose
    /// face (`def`) has the ability; `card` is the ability's source
    pub from_delayed: Option<ObjId>,
    /// an ability's face, when its source has transformed since it triggered or was activated
    pub def: Option<Arc<CardDef>>,
    pub controller: Seat,
    /// the times its replicate cost was paid
    pub replicated: u32,
    /// whether its conspire cost was paid
    pub conspired: bool,
    /// the times its squad cost was paid
    pub squad: i32,
    /// the chosen targets, per target of the spell or ability (a target can take several, "up to two")
    pub targets: Vec<Vec<Target>>,
    /// each object target's zone-change count when it was chosen (0 for players)
    pub target_zcc: Vec<Vec<u32>>,
    /// for an ability: its index in the source's abilities, and the source's zone-change count when it triggered
    pub ability: Option<(usize, u32)>,
    /// a spell cast with its kicker paid
    pub kicked: bool,
    /// specific kicker mana cost strings paid for this spell/trigger
    pub kicked_costs: Vec<String>,
    /// a spell cast with its buyback cost paid
    pub buyback: bool,
    /// the source's power as it last was on the battlefield, for an ability whose cost sacrificed it
    pub lki_power: Option<i32>,
    /// the source's toughness as it last was on the battlefield, for its own leave triggers
    /// (`SourcePermanentToughnessValue`'s last known information)
    pub lki_toughness: Option<i32>,
    /// the greatest toughness among the permanents its cost sacrificed (Witch's Oven)
    pub sacrificed_toughness: Option<i32>,
    /// the total power, toughness and mana value of the permanents its costs sacrificed (`SacrificeCostCreaturesPower`,
    /// `SacrificeCostCreaturesToughness`, `SacrificeCostManaValue`)
    pub sacrificed_stats: [i32; 3],
    /// the permanents its `SacrificeTargetCost`s sacrificed, in the order chosen (`SacrificeTargetCost.getPermanents`)
    pub sacrificed: Vec<ObjId>,
    /// copiable card definition of the first permanent sacrificed as a cost (`The Ever-Changing 'Dane`)
    pub sacrificed_def: Option<Arc<CardDef>>,
    /// the permanents its station cost tapped (`TapTargetCost`'s "tappedPermanents")
    pub tapped_for_cost: Vec<ObjId>,
    /// a divided target's share for each of its first target group's targets, in order
    pub target_amounts: Vec<i32>,
    /// a delayed triggered ability (it has no ability index)
    pub delayed: Option<Arc<Delayed>>,
    /// optional mode text and targets for a modal reflexive trigger, chosen as it goes on the stack
    pub delayed_modes: Vec<(String, Vec<crate::card::TargetDef>)>,
    /// a modal reflexive trigger's modes and mode count (`DoWhenCostPaidModal`), chosen as it goes on the stack
    pub reflexive_modes: Option<Arc<(Vec<crate::card::ModeDef>, crate::card::ModeCount)>>,
    /// a modal spell's chosen modes, in printed order (empty: the first)
    pub modes: Vec<usize>,
    /// the X announced as it was cast or activated
    pub x: i32,
    /// a ward trigger: the ability it counters (its source and its `ability`); a spell is its target instead
    pub ward_of: Option<(ObjId, (usize, u32))>,
    /// an evolve trigger: the creature that entered
    pub entering: Option<ObjId>,
    /// gift: promised as it was cast, and the opponent it was promised to
    pub gift_promised: bool,
    pub gift_to: Option<Seat>,
    /// cards spliced onto this spell: each card's spell ability resolves after the spell's own, with its targets
    /// and their zone-change counts
    pub spliced: Vec<Spliced>,
    /// a cast trigger: the spell that was cast (Java's `getValue("spellCast")`), whatever its target pointer is
    pub cast_spell: Option<ObjId>,
    /// a "whenever a creature dies" trigger (`DiesCreatureTriggeredAbility`, or "when that creature dies this turn":
    /// `WhenTargetDiesDelayedTriggeredAbility`): the permanent that died and its
    /// controller as it died (`getValue("creatureDied")`, its last known information)
    pub died: Option<(ObjId, Seat)>,
    /// total counters on `died` as it left the battlefield (`YunaGrandSummonerValue`)
    pub died_counters: i32,
    /// a "whenever a permanent of the filter leaves the battlefield" trigger: the permanent that left (Java's
    /// `getValue("permanentLeftBattlefield")`), as the object it became
    pub left: Option<ObjId>,
    /// a "whenever you sacrifice a permanent of the filter" trigger (`Trigger::Sacrificed`): the permanent sacrificed
    /// (Java's `getValue("sacrificedPermanent")`), as the object it became
    pub sacrificed_permanent: Option<ObjId>,
    /// the cards its `DiscardCardCost` discarded (`DiscardCardCost.getCards`)
    pub cost_discarded: Vec<ObjId>,
    /// a "whenever a player discards a card" trigger (`Trigger::Discards`, `DISCARDED_CARD`): the card discarded,
    /// as the card it became in the graveyard (Java's `event.getTargetId()`)
    pub discarded: Option<ObjId>,
    /// the cards its `RevealTargetFromHandCost` revealed, in the order chosen (`getRevealedCards`)
    pub cost_revealed: Vec<ObjId>,
    /// the cards its `ExileFromGraveCost` exiled, in the order chosen (`ExileFromGraveCost.getExiledCards`)
    pub cost_exiled: Vec<ObjId>,
    /// an explore trigger: the creature that explored and the card it revealed (`ExploredEvent.getCard`; none with
    /// an empty library)
    pub explored: Option<(ObjId, Option<ObjId>)>,
    /// a "one or more" batch trigger (`Trigger::ZoneBatch`): every object of the batch, with its zone-change count
    /// in the zone it went to and the zone it came from (Java's `getFilteredEvents`)
    pub batch: Vec<(ObjId, u32, Zone)>,
    /// `ExileSourceFromHandCost`: the card's zcc in exile once its cost moved it there
    pub exiled_hand_zcc: Option<u32>,
    /// the attachment (and its zone-change count) that granted this ability (`GainAbilityWithAttachmentEffect`)
    pub attached_source: Option<(ObjId, u32)>,
    /// the creature (and its zone-change count) that dealt combat damage to a player for
    /// `Trigger::CombatDamageToPlayerAll`
    pub combat_damager: Option<(ObjId, u32)>,
    /// the player dealt combat damage by a `DealsDamageToOpponent` trigger (`Froghemoth`)
    pub damaged_player: Option<Seat>,
    /// `AbilityImpl.sourcePermanentTransformCount`: the source permanent's transform count when activated or triggered
    pub source_transform_count: Option<u32>,
    /// 5-bit WUBRG mask of colored mana spent to pay this activation's cost (`Protective Sphere`)
    pub spent_colors: u8,
    /// counter name carried by a counter-added trigger (`Bold Plagiarist`)
    pub counter_name: Option<String>,
    /// mana value of card discarded as part of a cost (`Wolf of Devil's Breach`, `Dralnu's Pet`)
    pub discarded_cost_mv: i32,
    /// single creature target of an instant/sorcery spell (`Imodane, the Pyrohammer`)
    pub single_creature_target: Option<(ObjId, u32)>,
    /// targets were changed by `PsychicBattle` (prevents re-triggering Psychic Battle)
    pub target_changed: bool,
}

/// An ability a resolved effect gave one object.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub target: ObjId,
    pub zcc: u32,
    pub ability: AbilityDef,
    pub until_end_of_turn: bool,
    /// it lasts until this player's next turn
    pub until_turn_of: Option<Seat>,
}

/// A static handler's effect that started as a spell or ability resolved (`EffectDef::CardStatic`): it lasts until
/// the turn's cleanup
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedStatic {
    pub effect: EffectDef,
    pub source: ObjId,
    pub controller: Seat,
    pub timestamp: u64,
    /// what it points at (the resolving ability's targets, or its handler's choice), with their zone-change counts
    pub targets: Vec<(Target, u32)>,
    /// `Duration.UntilYourNextTurn` (its first argument): it lasts until this player's next turn begins, not the
    /// turn's cleanup
    pub until_turn_of: Option<Seat>,
    /// it lasts past the turn's cleanup, until its handler's own check stops it applying (`Handler::lasting`)
    pub lasting: bool,
}

/// A card's own delayed triggered ability a resolved effect created (`game.addDelayedTriggeredAbility`, a
/// `DelayedTriggeredAbility` subclass with an event trigger): it waits, held by an object in no zone's list whose face
/// has just that triggered ability, and triggers as that ability would; its triggers are its source's
#[derive(Clone, Debug, PartialEq)]
pub struct DelayedTrigger {
    /// the holder: an object in the command zone but in no list, a copy of the source's face with the ability
    pub holder: ObjId,
    /// its source (603.7e: the source of the ability that created it), with that ability's zone-change count
    pub source: (ObjId, u32),
    /// what the creating ability pointed at (`CreateDelayedTriggeredAbilityEffect`'s copied targets), with their
    /// zone-change counts: its triggers point there unless the trigger points elsewhere
    pub targets: Vec<Vec<Target>>,
    pub target_zcc: Vec<Vec<u32>>,
    /// `Duration.EndOfTurn`: it ends in the cleanup step (otherwise it lasts the game)
    pub end_of_turn: bool,
    /// `Duration.UntilEndOfYourNextTurn`: expires at cleanup of `seat`'s turn with `turn > created_turn`
    pub until_end_of_next_turn: Option<(Seat, u32)>,
    /// `Duration.UntilYourNextTurn`: expires at the untap step of `seat`'s next turn
    pub until_your_next_turn: Option<Seat>,
    /// `triggerOnlyOnce`: it's gone once it has triggered
    pub once: bool,
}

/// A permanent made a creature until a player's next turn, and what it was before (`Game::animated_until_turn_of`)
#[derive(Clone, Debug)]
pub struct AnimatedUntil {
    pub obj: ObjId,
    pub zcc: u32,
    pub until_turn_of: Seat,
    pub def: Arc<CardDef>,
    pub printed_def: Option<Arc<CardDef>>,
    pub base_pt: Option<(i32, i32)>,
    pub base_pt_at: u64,
}

/// Entry for `PreventNextDamageFromChosenSourceEffect`
#[derive(Clone, Debug, PartialEq)]
pub struct PreventNextChosen {
    pub src: ObjId,
    pub zcc: u32,
    pub only_to: Option<Seat>,
    pub only_combat: bool,
    pub gain_life: bool,
    pub controller: Seat,
    pub turn: u32,
    pub effect_src: ObjId,
    pub effect_zcc: u32,
    pub applier: Option<String>,
}

/// A permanent transformed by `BecomesCreatureTargetEffect(..., Duration::UntilSourceLeaves)` (Kitesail Larcenist)
#[derive(Clone, Debug)]
pub struct AnimatedUntilSourceLeaves {
    pub obj: ObjId,
    pub zcc: u32,
    pub source: ObjId,
    pub source_zcc: u32,
    pub def: Arc<CardDef>,
    pub printed_def: Option<Arc<CardDef>>,
    pub base_pt: Option<(i32, i32)>,
    pub base_pt_at: u64,
    pub lost_all: u8,
    /// if `Some(seat)`, also reverts when `source` is no longer controlled by `seat` (`Duration::WhileControlled`)
    pub while_controlled_by: Option<Seat>,
}

/// A delayed triggered ability a resolved effect set up: "sacrifice that token at end of combat".
#[derive(Clone, Debug, PartialEq)]
pub struct Delayed {
    pub rule: String,
    /// the permanents it sacrifices, with their zone-change counts
    pub sacrifice: Vec<(ObjId, u32)>,
    /// warp: the permanent it exiles (castable by its owner from exile on a later turn)
    pub warp_exile: Vec<(ObjId, u32)>,
    /// a reflexive trigger's effects, from its source as it was (`source_zcc`)
    pub effects: Vec<crate::card::EffectDef>,
    pub source_zcc: u32,
    /// the permanents its effects act on, while they're still those objects (`FixedTarget`)
    pub fixed: Vec<(ObjId, u32)>,
    /// earthbend: the card it returns to the battlefield tapped, while it's still that card in a graveyard or exile
    pub return_tapped: Vec<(ObjId, u32)>,
    /// a reflexive trigger's targets, chosen as it goes on the stack
    pub targets: Vec<crate::card::TargetDef>,
    /// its intervening "if", checked as it triggers and as it resolves
    pub condition: Option<crate::card::Condition>,
}

impl StackItem {
    pub fn spell(card: ObjId, controller: Seat) -> StackItem {
        StackItem {
            card,
            controller,
            replicated: 0,
            conspired: false,
            squad: 0,
            targets: Vec::new(),
            target_zcc: Vec::new(),
            ability: None,
            kicked: false,
            kicked_costs: Vec::new(),
            buyback: false,
            lki_power: None,
            lki_toughness: None,
            sacrificed_toughness: None,
            sacrificed_stats: [0; 3],
            sacrificed: Vec::new(),
            sacrificed_def: None,
            tapped_for_cost: Vec::new(),
            target_amounts: Vec::new(),
            delayed: None,
            delayed_modes: Vec::new(),
            reflexive_modes: None,
            modes: Vec::new(),
            x: 0,
            ward_of: None,
            entering: None,
            gift_promised: false,
            gift_to: None,
            def: None,
            spliced: Vec::new(),
            cast_spell: None,
            died: None,
            died_counters: 0,
            left: None,
            sacrificed_permanent: None,
            cost_discarded: Vec::new(),
            discarded: None,
            cost_revealed: Vec::new(),
            cost_exiled: Vec::new(),
            explored: None,
            batch: Vec::new(),
            exiled_hand_zcc: None,
            from_delayed: None,
            attached_source: None,
            combat_damager: None,
            source_transform_count: None,
            spent_colors: 0,
            counter_name: None,
            discarded_cost_mv: 0,
            single_creature_target: None,
            damaged_player: None,
            target_changed: false,
        }
    }
}

/// A continuous effect from a resolved spell or ability: +power/+toughness for one object.
#[derive(Clone, Debug, PartialEq)]
pub struct Boost {
    pub target: ObjId,
    pub zcc: u32,
    pub power: i32,
    pub toughness: i32,
    /// ends in the cleanup step (otherwise, when the object leaves the battlefield)
    pub until_end_of_turn: bool,
    /// "until your next turn": ends as that player's turn begins
    pub until_turn_of: Option<Seat>,
    /// it changes the permanent even while it isn't a creature (`BoostAllEffect` boosts the objects it locked in:
    /// a Vehicle crewed as Mouth of the Storm's trigger resolved keeps its -3/-0)
    pub noncreature_too: bool,
    /// it switches the object's power and toughness instead (layer 7d, after every boost:
    /// `SwitchPowerToughnessSourceEffect`); two switches undo each other
    pub switch: bool,
}

/// What a game event is (`GameEventKind`, what the web client's effects play from)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Damage,
    LifeGain,
    LifeLoss,
    Draw,
    Zone,
    // what only the Career's tally counts (`CareerTally.Recorder`): the client gets none of these
    /// a turn begins: `player` is the active player (`BEGIN_TURN`)
    Turn,
    /// `player` cast `target` (`SPELL_CAST`)
    Cast,
    /// `source`'s effect countered `target`, `player`'s spell (`COUNTERED`)
    Countered,
    /// `player` activated `source`'s loyalty ability (`ACTIVATED_ABILITY` of a planeswalker)
    Loyalty,
    /// `source` became attached to `target` (`ATTACHED`)
    Attached,
    /// `player` sacrificed `target` (`SACRIFICED_PERMANENT`)
    Sacrificed,
    /// `player` discarded `target` (`DISCARDED_CARD`)
    Discarded,
    /// `player` milled `amount` cards (`MILLED_CARD`)
    Milled,
    /// `player` made `amount` mana (`MANA_ADDED`)
    Mana,
    /// `player` played a land (`LAND_PLAYED`)
    Land,
    /// `source` attacks (`ATTACKER_DECLARED`)
    Attack,
    /// `source` blocks (`BLOCKER_DECLARED`)
    Block,
    /// `player` put `amount` counters on `target` (`COUNTERS_ADDED`)
    Counters,
}

impl EventKind {
    /// whether the client gets it (`GameEventView`): the others are the Career tally's
    pub fn shown(self) -> bool {
        matches!(
            self,
            EventKind::Damage | EventKind::LifeGain | EventKind::LifeLoss | EventKind::Draw | EventKind::Zone
        )
    }
}

/// One game event (`GameEventView`): damage dealt, life gained or lost, a card drawn, a zone change
#[derive(Clone, Debug, PartialEq)]
pub struct GameEvent {
    pub kind: EventKind,
    pub target: Option<Target>,
    pub source: Option<ObjId>,
    pub player: Option<Seat>,
    pub amount: i32,
    pub from: Option<Zone>,
    pub to: Option<Zone>,
    pub combat: bool,
    /// the turn it happened on (`Game::record` sets it)
    pub turn: u32,
}

impl GameEvent {
    pub fn new(kind: EventKind) -> GameEvent {
        GameEvent {
            kind,
            target: None,
            source: None,
            player: None,
            amount: 0,
            from: None,
            to: None,
            combat: false,
            turn: 0,
        }
    }
}

/// A game: everything the rules look at. Cloning one is cheap (see the module docs).
/// Context of an open `CrewCost` / `SaddleCost` choice, for the host's prompt (`CrewAbility` / `SaddleAbility`):
/// the creatures selected so far, their crew/saddle power, the power needed, and whether the player already clicked
/// Done once (`TargetImpl.choose`'s second round).
#[derive(Clone, Debug, PartialEq)]
pub struct CrewPrompt {
    pub saddle: bool,
    pub need: i32,
    pub selected_power: i32,
    pub chosen: Vec<ObjId>,
    pub confirmed: bool,
}

/// Transient context for an open `Query::ChooseMode` prompt so `playmat-host` can show selection progress
/// and offer the "Done" (`MD`) choice once enough modes are picked.
#[derive(Clone, Debug, Default)]
pub struct ModePrompt {
    pub selected: usize,
    pub min: usize,
    pub max: usize,
    pub can_end: bool,
    pub max_paws: u32,
    pub paws_used: u32,
}

/// A spell that resolved with Epic (`EpicEffect`): copied at the beginning of each of its controller's upkeeps,
/// preserving original targets, X, and modes.
#[derive(Clone, Debug)]
pub struct EpicSpell {
    pub controller: Seat,
    pub card: ObjId,
    pub zcc: u32,
    pub targets: Vec<Vec<Target>>,
    pub target_zcc: Vec<Vec<u32>>,
    pub x: i32,
    pub modes: Vec<usize>,
}

/// Transient progress for an open `Query::Target` or `Query::Cards` prompt so `playmat-host` can expose
/// `chosenTargets` and `"UI.right.btn.text": "Done"` when the player has met the minimum and may stop.
#[derive(Clone, Debug, Default)]
pub struct TargetProgress {
    pub chosen_players: Vec<Seat>,
    pub chosen_objs: Vec<ObjId>,
    pub can_done: bool,
}

/// Transient context for an off-board `Query::Cards` prompt (`Surveil`, `Scry`, `put_on_library`, graveyard search),
/// so `playmat-host` can show clear instructions and keep all `shown` cards visible with `chosen` highlighted.
#[derive(Clone, Debug, Default)]
pub struct CardPrompt {
    pub message: String,
    pub shown: Vec<ObjId>,
    pub chosen: Vec<ObjId>,
}

impl Game {
    /// Sets transient instructions and shown cards for the next off-board `Query::Cards` prompt.
    #[inline(never)]
    pub fn set_card_prompt(&mut self, message: &str, shown: &[ObjId]) {
        self.card_prompt =
            Some(Box::new(CardPrompt { message: message.to_string(), shown: shown.to_vec(), chosen: Vec::new() }));
    }
}

/// `Tawnos's Coffin`: exiled creature, attached Auras, and noted counters
#[derive(Clone, Debug)]
pub struct TawnosCoffinExile {
    pub coffin: ObjId,
    pub coffin_zcc: u32,
    pub creature: ObjId,
    pub auras: Vec<ObjId>,
    pub counters: Vec<(String, i32)>,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub rng: JavaRandom,
    /// each starting card's printing (`SET:number`), by object id, for its view (docs/rust/Views.md)
    pub printings: Arc<Vec<String>>,
    /// each player's life as the game began (`Game.getStartingLife`): 20, or the table's
    pub starting_life: i32,
    /// how each seat's pool pays (`ManaPool.autoPayment`, `autoPaymentRestricted`), two bits a seat: manual (only the
    /// type the player unlocks pays), unrestricted (all of the pool pays). Shared by the game's copies, so a player
    /// who changes it mid-game changes it for the game being played (the host's copy of it, as it asks, sets it)
    pub pool_modes: Arc<std::sync::atomic::AtomicU32>,
    pub turn: u32,
    /// day (true) or night (false), once a daybound or nightbound permanent appeared
    pub day: Option<bool>,
    /// the current monarch, if anyone has become the monarch
    pub monarch: Option<Seat>,
    /// who was the monarch as the current turn began (`KnightsOfTheBlackRoseWatcher`)
    pub monarch_at_turn_start: Option<Seat>,
    /// the player who currently has the initiative, if anyone has taken it
    pub initiative: Option<Seat>,
    /// creatures assigning no combat damage: `(ObjId, zcc, end_of_combat)`
    pub no_combat_damage: Vec<(ObjId, u32, bool)>,
    pub step: Option<Step>,
    pub active: Option<Seat>,
    pub priority: Option<Seat>,
    pub players: Arc<Vec<Player>>,
    pub objs: Arc<Vec<Arc<Obj>>>,
    pub battlefield: Arc<Vec<ObjId>>,
    /// the phased-out permanents (702.26): on the battlefield, but off `battlefield`, so what reads it doesn't see
    /// them (Java's `getActivePermanents`); `all_permanents` puts them back in their places
    pub phased: Arc<Vec<ObjId>>,
    pub exile: Arc<Vec<ObjId>>,
    /// emblems, in the order they were made
    pub command: Arc<Vec<ObjId>>,
    /// bottom first: the top is the last
    pub stack: Arc<Vec<StackItem>>,
    pub boosts: Arc<Vec<Boost>>,
    /// boosts lasting until end of combat (`Duration::EndOfCombat`)
    pub boosts_eoc: Vec<Boost>,
    /// granted abilities lasting until end of combat (`Duration::EndOfCombat`)
    pub grants_eoc: Vec<Grant>,
    /// granted abilities lasting until end of `seat`'s next turn (`Duration::UntilEndOfYourNextTurn`)
    pub grants_until_next_eot: Vec<(Seat, u32, Grant)>,
    /// defs replaced until end of combat (`BecomesCreatureSourceEffect(..., Duration::EndOfCombat)`)
    pub eoc_defs: Vec<(ObjId, Arc<CardDef>)>,
    /// triggered abilities waiting to be put on the stack, in the order they triggered
    pub pending: Vec<StackItem>,
    /// delayed triggers waiting for the end of combat
    pub at_end_of_combat: Vec<StackItem>,
    /// delayed triggers waiting for `END_COMBAT_STEP_POST` (after end of combat priority: Tolarian Entrancer)
    pub at_end_of_combat_post: Vec<StackItem>,
    /// "at the beginning of the next end step" delayed triggers
    pub at_next_end_step: Vec<StackItem>,
    /// "at the beginning of your next end step" delayed triggers: each waits for its controller's end step
    pub at_your_next_end_step: Vec<StackItem>,
    /// "at the beginning of the next cleanup step" delayed triggers (`Thawing Glaciers`)
    pub at_next_cleanup: Vec<StackItem>,
    /// cards' own delayed triggered abilities waiting for their events, in the order they were created
    pub delayed_triggers: Vec<DelayedTrigger>,
    /// "until your next turn, if a source would deal damage to that player or a permanent that player controls, it
    /// deals double that damage instead" (Lightning, Army of One): the player, and whose next turn ends it
    pub damage_doubled_to: Vec<(Seat, Seat)>,
    /// "when that creature dies this turn" delayed triggers: the creature as it was, the turn, whether its target is
    /// the creature's controller, the trigger
    pub when_dies: Vec<(ObjId, u32, u32, bool, StackItem)>,
    /// the `when_dies` triggers that only trigger when it dies under their controller's control ("when that
    /// creature dies under your control this turn"), by the trigger's source and the creature
    pub when_dies_controlled: Vec<(ObjId, ObjId, u32)>,
    /// the `when_dies` triggers that only trigger when put into their controller's (owner's) graveyard (`Saffi Eriksdotter`)
    pub when_dies_owned: Vec<(ObjId, ObjId, u32)>,
    /// the `when_dies` triggers with `SetTargetPointer.CARD` (points at the card in the graveyard)
    pub when_dies_card: Vec<(ObjId, ObjId, u32)>,
    /// the `when_dies` triggers with `SetTargetPointer.PERMANENT` (points at the permanent's LKI)
    pub when_dies_perm: Vec<(ObjId, ObjId, u32)>,
    /// the `when_dies` triggers requiring a counter type on the dying creature (`Xira, the Golden Sting`)
    pub when_dies_counter: Vec<(ObjId, ObjId, u32, String)>,
    /// haunted links (`HauntAbility`): (haunting_card, exile_zcc, haunted_creature, creature_zcc)
    pub haunting: Vec<(ObjId, u32, ObjId, u32)>,
    /// `NextSpellCastHasAbilityEffect`: (player, source, ability, filter), cleared on matching spell cast or cleanup
    pub next_spell_grants: Vec<(Seat, ObjId, AbilityDef, crate::card::Filter)>,
    /// `GainAbilityTurnSpellsEffect`: (player, source, ability, filter), cleared at cleanup (Yidris)
    pub turn_spell_grants: Vec<(Seat, ObjId, AbilityDef, crate::card::Filter)>,
    /// mana sources tapped/activated to pay for a spell on the stack: `(spell, mana_source)`
    pub mana_paid_sources: Vec<(ObjId, ObjId)>,
    /// delayed lose-control tap (`Magus of the Unseen`, `Ray of Command`): `(permanent, zcc, former_controller, rule)`
    pub tap_on_lose_control: Vec<(ObjId, u32, Seat, String)>,
    /// delayed lose-control unattach this turn (`Stolen Uniform`): `(equipment, zcc, former_controller)`
    pub unattach_on_lose_control: Vec<(ObjId, u32, Seat)>,
    /// delayed leaves-BF sacrifice (`Heart Wolf` EOT=true, `Animate Dead`/`Dance of the Dead` EOT=false):
    /// `(watched, watched_zcc, sac_target, sac_zcc, controller, eot)`
    pub delayed_leaves_sac: Vec<(ObjId, u32, ObjId, u32, Seat, bool)>,
    /// `ChooseBlockersEffect` until end of turn / end of combat: seat choosing blockers
    pub choose_blockers_eot: Option<Seat>,
    pub choose_blockers_eoc: Option<Seat>,
    /// `Melee` delayed triggers active this combat: `(source, zcc, controller)`
    pub melee_delayed: Vec<(ObjId, u32, Seat)>,
    /// temporary copy effects lasting until `seat`'s next turn (`Absorbing Man`): `(perm, zcc, seat, saved_def)`
    pub copy_until_next_turn: Vec<(ObjId, u32, Seat, Arc<CardDef>)>,
    /// `EpicEffect`: spells copied at the beginning of that player's upkeep
    pub epic_spells: Vec<EpicSpell>,
    /// per-card game-scoped watcher counters (`get_game_watch` / `inc_game_watch`)
    pub game_watch: Vec<(String, ObjId, i32)>,
    /// "at the beginning of the next turn's upkeep" delayed triggers
    pub at_next_upkeep: Vec<StackItem>,
    /// "at the beginning of the next combat" delayed triggers (`AtTheBeginOfCombatDelayedTriggeredAbility`)
    pub at_next_combat: Vec<StackItem>,
    /// "the legend rule doesn't apply to <filter>" until end of turn (`LegendRuleDoesntApplyUntilEotEffect`)
    pub legend_rule_off_eot: Vec<(Seat, ObjId, crate::card::Filter)>,
    /// `PreventDamageAndRemoveCountersWatcher`: the sources whose `PreventDamageAndRemoveCountersEffect` removed a
    /// counter in this damage batch (cleared as the simultaneous events are handled,
    /// `DAMAGED_BATCH_COULD_HAVE_FIRED`)
    pub counter_removed_batch: Vec<ObjId>,
    /// "at the beginning of your next main phase" delayed triggers: the phase it waits for (as
    /// `CreateNextMainPhaseDelayedEffect`'s), the turn it was made, the trigger
    pub at_next_main: Vec<(String, u32, StackItem)>,
    /// cards exiled by rebound: (card, its exile zcc, owner), offered at the owner's next upkeep
    pub rebound: Vec<(ObjId, u32, Seat)>,
    /// first resolved paradigm spell per (controller, card name): (card, its exile zcc, controller, name)
    pub paradigm: Vec<(ObjId, u32, Seat, String)>,
    /// "when you next cast a creature spell this turn" delayed triggers: whose, the turn, the trigger, and optional filter
    pub next_creature_spell: Vec<(Seat, u32, StackItem, crate::card::Filter)>,
    /// "when you next cast an instant or sorcery spell this turn": the player, the turn, the delayed trigger, and the
    /// spells it waits for when they aren't instants and sorceries (`CastNextSpellDelayedTriggeredAbility`'s filter)
    pub next_instant_sorcery: Vec<(Seat, u32, StackItem, Option<crate::card::Filter>)>,
    /// "until your next turn, whenever one or more creatures attack one of your opponents" delayed triggers: whose,
    /// and the trigger (its `fixed` set to the attackers)
    pub attacks_opponent: Vec<(Seat, StackItem)>,
    /// spells that enter with more +1/+1 counters: the card as it was on the stack (or in the zone it enters from),
    /// and how many
    pub enter_counters: Vec<(ObjId, u32, i32)>,
    /// of `enter_counters`, the ones a replacement effect gives (Drana, the Last Bloodchief's counter effect), not
    /// `setEnterWithCounters`: one more replacement whose order its controller picks as the card enters
    pub enter_counters_replacing: Vec<(ObjId, u32)>,
    /// the stack position of the spell or ability being cast or activated: not paid for yet (a view shows it unpaid)
    pub unpaid: Option<usize>,
    /// `unpaid` once its mana is paid, while its other costs are (the view shows it paid)
    pub mana_paid: Option<usize>,
    /// this combat's groups, for views
    pub combat_groups: Vec<CombatGroup>,
    /// cards revealed while the object resolving resolves, for views
    pub revealed: Vec<Revealed>,
    /// cards looked at while the object resolving resolves, for the viewer's views
    pub looked_at: Vec<LookedAt>,
    /// the piles (`Cards` locals) of the card's own effect resolving now, by slot name (`EffectDef::Effects`)
    pub piles: Vec<(String, Vec<ObjId>)>,
    /// counts attachments, for their order; also the timestamp of permanents entering and of base power and
    /// toughness set as an effect resolves (`Game::timestamp`)
    pub attach_clock: u64,
    /// continuous effects that started as a spell or ability resolved and last until end of turn, with no object
    /// locked in (Java's `RestrictionEffect`s): the effect, its controller, its source
    pub eot_effects: Vec<(EffectDef, Seat, ObjId)>,
    /// `(src, src_zcc, target, target_zcc, power, toughness)`: boosts active while `src` remains tapped
    pub while_tapped_boosts: Vec<(ObjId, u32, ObjId, u32, i32, i32)>,
    /// `(src, src_zcc, target, target_zcc, ability)`: granted abilities active while `src` remains tapped
    pub while_tapped_grants: Vec<(ObjId, u32, ObjId, u32, AbilityDef)>,
    /// static handlers' effects (`EffectDef::CardStatic`) that resolved, until the turn's cleanup
    pub card_statics: Vec<ResolvedStatic>,
    /// what's left of a static handler's amount (a prevention shield's), by its source and timestamp
    pub static_amounts: Vec<(ObjId, u64, i32)>,
    /// layer 7b until end of turn: the permanent, its zone change count, the base power and toughness, the timestamp
    pub base_pt_until_eot: Vec<(ObjId, u32, i32, i32, u64)>,
    /// layer 7b effects worked out as they're read (`EffectDef::SetBasePtEffect` resolved)
    pub base_pt_sets: Vec<BasePtSet>,
    /// `SetBasePtEffect` lasting until a player's next turn (`Duration::UntilYourNextTurn`)
    pub base_pt_sets_until_turn: Vec<(Seat, BasePtSet)>,
    /// `SetBasePtEffect` lasting until a player's next upkeep (`Duration::UntilYourNextUpkeepStep`, `Cycle of Life`)
    pub base_pt_sets_until_upkeep: Vec<(Seat, BasePtSet)>,
    /// "prevent the next N damage that would be dealt to target …" this turn: the target, its zone change count,
    /// what's left to prevent (`i32::MAX`: all), combat damage only, the effect's source
    pub prevent_to_target: Vec<(Target, u32, i32, bool, ObjId)>,
    /// EOT spell cost reductions from `SpellsCostReductionControllerEffect` with `Duration::EndOfTurn`
    pub eot_spell_reductions: Vec<(Seat, ObjId, crate::card::Filter, i32)>,
    /// `RedirectDamageFromSourceToTargetEffect`: (source, source_zcc, target, target_zcc, remaining, one_usage)
    pub redirect_from_source: Vec<(ObjId, u32, Target, u32, i32, bool)>,
    /// CR 605.3c (`GameState.isActivatingManaAbility`): mana abilities currently paying their costs.
    pub activating_mana_abilities: Vec<(ObjId, usize)>,
    /// abilities that resolved (`AbilityResolvedWatcher`): the source, the ability's index, the source's zone change
    /// count then, the turn
    pub abilities_resolved: Vec<(ObjId, usize, u32, u32)>,
    /// the step's start, before its priority round (Java's `StepPart.PRE`): declaring attackers shows nothing playable
    pub step_start: bool,
    /// `GameImpl.checkInfiniteLoop`'s state: the sources of the last resolved stack objects (up to four), the stack's
    /// size after the last resolution, the players' life when the count started, the count (reset at each priority
    /// round) and how many times in a row the players declined to call it a draw
    pub loop_sources: Vec<ObjId>,
    /// while a mana payment is asked: the spell can be paid with a special action (delve, convoke, improvise), the
    /// "Special" button (`GameView.special`)
    pub special_mana: bool,
    /// while a mana payment is asked (`PlayerImpl.isInPayManaMode`): what's playable is worked out even while
    /// attackers are declared, for an attack tax's payment
    pub paying_mana: bool,
    /// while a library is searched (`TargetCardInLibrary.choose`): the whole library as the client is shown it,
    /// sorted by name, and the cards chosen so far. The question's cards are the ones that can still be picked
    /// (Java's `possibleTargets`).
    pub searching: Option<(Vec<ObjId>, Vec<ObjId>)>,
    pub loop_stack: usize,
    pub loop_lives: Option<Vec<i32>>,
    pub loop_count: u32,
    pub loop_declined: u32,
    /// the spell whose mana cost is being paid (or checked): conditional mana can be spent only on some spells
    pub paying_for: std::cell::Cell<Option<ObjId>>,
    /// an activated ability's playable check: X isn't announced yet, so "power X or less" holds for any power
    /// (Java's `PowerTargetAdjuster` sets the filter only as it's activated)
    pub checking_activatable: std::cell::Cell<bool>,
    /// what's being paid for is an activated ability of `paying_for` (not a spell)
    pub paying_ability: std::cell::Cell<bool>,
    /// a replayed answer that named a stack object by its place: that place from the bottom of Java's stack (what's
    /// resolving still on it). Stack objects go by their card here, so this tells a copy from its original
    pub picked_stack: std::cell::Cell<Option<usize>>,
    /// the ability of `paying_for` being paid for, by its index, when it's an activated ability or a special action
    /// (turning face up, unlocking a door, plot, foretell): what a spend handler can ask
    pub paying_index: std::cell::Cell<Option<usize>>,
    /// a spell cast while an effect resolves ("you may cast"): timing doesn't apply
    pub any_time: std::cell::Cell<bool>,
    /// the card being played from a graveyard or exile by an as-though handler's way (`AsThough::Play`), and that
    /// way: its other mana and extra costs, read as the spell's costs are paid
    pub cast_permit: Option<(ObjId, crate::rules::cards::PlayWay)>,
    /// paying a forage cost: its rule reads "forage" (no feel-bad word for the auto-choice)
    pub foraging: std::cell::Cell<bool>,
    pub cumulative_upkeep: std::cell::Cell<bool>,
    /// recursion guard while computing enchanted creature's toughness for `Value::Snowblind`
    pub snowblind_guard: std::cell::Cell<bool>,
    /// the mana spent on payments so far, by kind (WUBRG, colorless): a spell's colors spent are read from it
    pub spent_tally: [u32; 6],
    /// of `spent_tally`, the mana a Treasure made
    pub spent_treasure: u32,
    pub spent_desert: u32,
    pub spent_cave: u32,
    pub spent_artifact: u32,
    pub spent_creature: u32,
    pub spent_snow: u32,
    pub spent_snow_colors: [u32; 5],
    /// of `spent_tally`, what paid a mana ability's own mana cost while paying for something else (Guild Globe's
    /// {2}): not spent on that spell, for its colors spent
    pub nested_spent: [u32; 6],
    /// "damage can't be prevented this turn" (Stomp): the turn it was said
    pub no_prevention_turn: Option<u32>,
    /// "prevent all damage that would be dealt to it this turn": the permanent, its zone-change count, the turn
    pub prevent_all_to: Vec<(ObjId, u32, u32)>,
    /// "prevent all combat damage a source of your choice would deal this turn": the source, its zone-change count,
    /// the turn
    pub prevent_combat_from: Vec<(ObjId, u32, u32)>,
    /// "prevent all damage a source of your choice would deal this turn" (`Burrenton Forge-Tender`)
    pub prevent_all_from: Vec<(ObjId, u32, u32)>,
    /// `PreventNextDamageFromChosenSourceEffect` entries
    pub prevent_next_from_chosen: Vec<PreventNextChosen>,
    /// `PreventNextDamageFromChosenSourceToTargetEffect`: `(src, src_zcc, target, target_zcc, only_combat, turn)`
    #[allow(clippy::type_complexity)]
    pub prevent_next_from_chosen_to: Vec<(ObjId, u32, Target, u32, bool, u32)>,
    /// `PreventNextDamageFromSourceToSourceEffect` (`Torrent of Lava`): `(src, src_zcc, target, target_zcc, remaining, turn)`
    #[allow(clippy::type_complexity)]
    pub prevent_next_n_from_to: Vec<(ObjId, u32, ObjId, u32, i32, u32)>,
    /// `ShieldmageAdvocateEffect`: prevent all damage from `(src, src_zcc)` to `(target, target_zcc)` during `turn`
    #[allow(clippy::type_complexity)]
    pub prevent_all_from_to: Vec<(ObjId, u32, Target, u32, u32)>,
    /// `UndiscoveredParadiseEffect`: return `(obj, zcc)` to owner's hand during `seat`'s next untap step
    pub return_at_next_untap: Vec<(ObjId, u32, Seat)>,
    /// `ArcumsWeathervane`: permanent supertype changes `(obj, zcc, supertype, add)`
    pub supertype_changes: Vec<(ObjId, u32, String, bool)>,
    /// `HuntingWildsEffect`: permanents put onto the battlefield by the most recent `SearchLibraryEffect`
    pub last_searched_into_play: Vec<ObjId>,
    /// `SkipNextTurnSourceEffect`: seats whose next turn is skipped (one entry per turn)
    pub skip_turns: Vec<Seat>,
    /// `SkipCombatStepEffect`: `(seat, end_of_turn)` whose next combat phase is skipped
    pub skip_combat: Vec<(Seat, bool)>,
    /// `CastAsThoughItHadFlashAllEffect(Duration.EndOfTurn, filter)`: `(seat, filter, source)`
    pub flash_eot: Vec<(Seat, Filter, ObjId)>,
    /// `PermanentsEnterBattlefieldTappedEffect(Duration.UntilYourNextTurn)`: `(controller, filter, source)`
    pub enter_tapped_until_turn: Vec<(Seat, crate::card::Filter, ObjId)>,
    /// `CantAttackYouAllEffect(Duration.UntilYourNextTurn)`: `(defender, filter, source)`
    pub cant_attack_you_until_turn: Vec<(Seat, crate::card::Filter, ObjId)>,
    /// `ChampionsOfMinasTirithEffect`: `(attacker_controller, defender)` who can't attack `defender` this combat
    pub cant_attack_player_eoc: Vec<(Seat, Seat)>,
    /// `JaredCarthalionTrueHeirMonarchEffect`: seats that can't become the monarch this turn
    pub cant_become_monarch_eot: Vec<Seat>,
    /// `ChaosDragonRestrictionEffect`: `(attacker, zcc, defender_seat)` that `attacker` can't attack (nor their planeswalkers) this combat
    pub cant_attack_player_by_obj_eoc: Vec<(ObjId, u32, Seat)>,
    /// `FatespinnerSkipEffect`: `(seat, kind)` to skip this turn (0 = draw, 1 = main, 2 = combat)
    pub fatespinner_skip_eot: Vec<(Seat, u8)>,
    /// `MeanderingTowershellEffect`: `(card_id, exile_zcc, controller, exiled_turn)` returning tapped and attacking next declare attackers
    pub meandering_return: Vec<(ObjId, u32, Seat, u32)>,
    /// `GideonJuraEffect`: `(opponent_seat, gideon_id, gideon_zcc, created_turn)` creatures opponent controls must attack Gideon on their next turn
    pub gideon_must_attack: Vec<(Seat, ObjId, u32, u32)>,
    /// `NahiriTheUnforgivingRestrictionEffect`: `(creature_id, creature_zcc, nahiri_controller)` can't attack planeswalkers/battles until next turn
    pub nahiri_cant_attack_pw: Vec<(ObjId, u32, Seat)>,
    /// `BiomancersFamiliarReplacementEffect`: `(creature, zcc)` adapting as though no +1/+1 counters once this turn
    pub adapt_ignore_counters_eot: Vec<(ObjId, u32)>,
    /// `SirensCallMustAttackEffect`: active player's creatures must attack this turn if able
    pub active_must_attack_eot: bool,
    /// `HarshJusticeTriggeredAbility`: `(source_card, controller)` delayed triggers active this turn
    pub harsh_justice_eot: Vec<(ObjId, Seat)>,
    /// `AladdinsLampEffect`: `(seat, x)` next draw replacement active this turn
    pub aladdins_lamp_eot: Vec<(Seat, usize)>,
    /// `MagusLuceaKaneTriggeredAbility`: `(source, source_zcc, controller)` next X spell/ability copied this turn
    pub lucea_kane_eot: Vec<(ObjId, u32, Seat)>,
    /// `GazeOfPainDelayedTriggeredAbility`: `(source, source_zcc, controller)` active this turn
    pub gaze_of_pain_eot: Vec<(ObjId, u32, Seat)>,
    /// `GlyphOfLifeTriggeredAbility`: `(wall_id, wall_zcc, glyph_source, controller)` active this turn
    pub glyph_of_life_eot: Vec<(ObjId, u32, ObjId, Seat)>,
    /// `GatherSpecimensReplacementEffect`: controllers taking creatures entering under opponents' control this turn
    pub gather_specimens_eot: Vec<Seat>,
    /// `FalseDawnManaAddEffect`: seats whose colored mana additions become white until EOT
    pub false_dawn_add_eot: Vec<Seat>,
    /// `FalseDawnManaSpendEffect`: seats that can spend white mana as any color until EOT
    pub false_dawn_spend_eot: Vec<Seat>,
    /// `DynaheirInvokerAdeptTriggeredAbility`: `(source, zcc, controller)` next 4+-mana activated ability copied this turn
    pub dynaheir_eot: Vec<(ObjId, u32, Seat)>,
    /// `RepeatedReverberationTriggeredAbility`: `(source, zcc, controller)` next instant/sorcery/loyalty copied twice this turn
    pub repeated_reverb_eot: Vec<(ObjId, u32, Seat)>,
    /// queued extra-combat attacker restrictions (`Bumi, Unleashed` = None -> land creatures only; `Last Night Together` = Some(objs))
    pub pending_combat_restrictions: Vec<Option<Vec<(ObjId, u32)>>>,
    /// active combat attacker restriction (`Some(None)` = land creatures only; `Some(Some(objs))` = only those objs)
    pub active_combat_restriction: Option<Option<Vec<(ObjId, u32)>>>,
    /// `MarshlandBloodcasterEffect`: seats that may pay life equal to MV for their next spell this turn
    pub marshland_bloodcaster_eot: Vec<Seat>,
    /// `CommanderLiaraPortyrCostEffect`: `(seat, amount)` spells cast from exile cost less until EOT
    pub exile_cost_reduction_eot: Vec<(Seat, u32)>,
    /// `CoffinQueenCreateDelayedTriggerEffect`: `(queen, queen_zcc, controller, creature, creature_zcc)`
    pub coffin_queen_links: Vec<(ObjId, u32, Seat, ObjId, u32)>,
    /// `RipplesOfPotentialEffect`: permanents given a counter during the most recent `proliferate`
    pub last_proliferated: Vec<(ObjId, u32)>,
    /// `DomriChaosBringerEffect`: seats whose next creature spell cast this turn gains riot
    pub domri_riot_eot: Vec<Seat>,
    /// `RevelInSilenceEffect`: seats whose opponents can't cast spells or activate loyalty abilities this turn
    pub revel_in_silence_eot: Vec<Seat>,
    /// `GollumObsessedStalkerWatcher`: `(gollum_controller, damaged_opponent)` pairs for this game
    pub gollum_damaged_opponents: Vec<(Seat, Seat)>,
    /// `FeralEncounterDelayedTriggeredAbility`: `(source, source_zcc, controller)` at beginning of next combat this turn
    pub feral_encounter_combat: Vec<(ObjId, u32, Seat)>,
    /// `CarpetOfFlowersTriggeredAbility`: `(source, source_zcc)` that added mana this turn
    pub carpet_used_this_turn: Vec<(ObjId, u32)>,
    /// `Suncleanser`: `(source, source_zcc, target_perm, target_zcc)` creature can't have counters put on it
    pub suncleanser_perms: Vec<(ObjId, u32, ObjId, u32)>,
    /// `Suncleanser`: `(source, source_zcc, target_seat)` player can't get counters
    pub suncleanser_players: Vec<(ObjId, u32, Seat)>,
    /// `PygmyHippoEffect`: `(source, source_zcc, seat, amount)` colorless mana to add at next main phase this turn
    pub pygmy_hippo_mana: Vec<(ObjId, u32, Seat, u32)>,
    /// `PalaceJailerExileEffect`: `(source, source_zcc, controller)` whose exiled cards return when an opponent becomes monarch
    pub palace_jailer_exiles: Vec<(ObjId, u32, Seat)>,
    /// `AcidicDagger`: creatures whose combat damage to non-Wall creatures destroys them this turn
    pub acidic_dagger_damage: Vec<(ObjId, u32)>,
    /// `AcidicDagger`: `(target, target_zcc, source, source_zcc)` sacrifice source when target leaves this turn
    pub acidic_dagger_leave: Vec<(ObjId, u32, ObjId, u32)>,
    /// `HopeOfGhirapurCantCastEffect`: `(target_player, controller)` target_player can't cast noncreature spells until controller's next turn
    pub hope_of_ghirapur_cant_cast: Vec<(Seat, Seat)>,
    /// `GarlandRoyalKidnapperControlEffect`: `(creature, zcc, monarch_seat, prev_controller)` reverts when monarch_seat loses monarch
    pub garland_control: Vec<(ObjId, u32, Seat, Seat)>,
    /// `CallForAidEffect`: `(attacker_seat, protected_player)` can't attack protected_player this turn
    pub call_for_aid_cant_attack: Vec<(Seat, Seat)>,
    /// `CallForAidEffect`: `(creature, zcc)` can't be sacrificed this turn
    pub call_for_aid_cant_sac: Vec<(ObjId, u32)>,
    /// `RideTheAvalancheAsThoughEffect`: seats whose next spell this turn has flash
    pub ride_avalanche_flash_eot: Vec<Seat>,
    /// `RideTheAvalancheTriggeredAbility`: `(controller, source, source_zcc)` next spell puts X +1/+1 counters on creature
    pub ride_avalanche_counters_eot: Vec<(Seat, ObjId, u32)>,
    /// `OgreGeargrabberEffect1`: `(equipment, eq_zcc)` unattach at end of combat
    pub unattach_at_eoc: Vec<(ObjId, u32)>,
    /// `SowerOfDiscord`: `(source, source_zcc, seat_a, seat_b)` chosen player pair
    pub sower_pairs: Vec<(ObjId, u32, Seat, Seat)>,
    /// `TheSeaDevilsTrigger`: `(controller, source, source_zcc)` active until EOT
    pub sea_devils_eot: Vec<(Seat, ObjId, u32)>,
    /// `ElminsterReductionEffect`: `(seat, amount)` next instant or sorcery spell costs `{amount}` less this turn
    pub elminster_reduction_eot: Vec<(Seat, u32)>,
    /// `VodalianWarMachineWatcher`: `(war_machine, wm_zcc, merfolk, m_zcc)` tapped this turn for abilities
    pub vodalian_merfolk_eot: Vec<(ObjId, u32, ObjId, u32)>,
    /// `Tetravus` / `Tombstone Stairwell`: `(source, source_zcc, token_id, token_zcc)` linked tokens
    pub linked_tokens: Vec<(ObjId, u32, ObjId, u32)>,
    /// `PanopticProjektorEffect`: seats whose next face-down creature spell this turn costs `{3}` less
    pub panoptic_discount_eot: Vec<Seat>,
    /// `NoctisHeirApparentExileEffect`: `(noctis, zcc, owner)` returning tapped and attacking at next declare attackers
    pub noctis_returns: Vec<(ObjId, u32, Seat)>,
    /// `Arboria`: seats that cast a spell or had a nontoken permanent enter on their last turn
    pub arboria_acted_last_turn: Vec<Seat>,
    /// `JaceMultiverseArchitect`: `(opponent, controller)` opponent's creatures can't attack controller's Jaces this turn
    pub jace_cant_attack_eot: Vec<(Seat, Seat)>,
    /// `RingOfMarufEffect`: seats whose next draw this turn is replaced (skipped in 2p no-sideboard game)
    pub ring_of_maruf_eot: Vec<Seat>,
    /// `ChannelEffect`: seats that may pay 1 life for `{C}` until end of turn
    pub channel_eot: Vec<Seat>,
    /// `AraumiOfTheDeadTideEffect`: `(card, zcc)` graveyard creatures granted encore until EOT
    pub araumi_encore_eot: Vec<(ObjId, u32)>,
    /// `FoodChain`: mana value of last permanent exiled for `ExileControlledPermanentCost`
    pub last_exiled_cost_mv: u32,
    /// `ZygonInfiltrator`: `(zygon, z_zcc, target, t_zcc)` copies active while target remains tapped
    pub zygon_copies: Vec<(ObjId, u32, ObjId, u32)>,
    /// `WhipgrassEntangler`: `(creature, zcc)` taxed `{1}` per Cleric to attack/block until EOT
    pub whipgrass_tax_eot: Vec<(ObjId, u32)>,
    /// `SoulSculptor`: `(creature, zcc)` turned into enchantment losing all abilities until a creature spell is cast
    pub soul_sculptor: Vec<(ObjId, u32)>,
    /// `AssimilationAegis`: `(equipment, e_zcc, creature, c_zcc)` copies active while attached
    pub aegis_copies: Vec<(ObjId, u32, ObjId, u32)>,
    /// `AquamorphEntity`: `(id, zcc, power, toughness)` chosen base P/T
    pub aquamorph_pt: Vec<(ObjId, u32, i32, i32)>,
    /// `OptimusPrime`: `(bolstered, b_zcc, optimus, o_zcc, controller)` convert on combat damage to player EOT
    pub optimus_convert_eot: Vec<(ObjId, u32, ObjId, u32, Seat)>,
    /// `GiantOyster`: `(oyster, o_zcc, target, t_zcc, controller)`
    pub giant_oyster: Vec<(ObjId, u32, ObjId, u32, Seat)>,
    /// `Seraph`: `(seraph, s_zcc, returned, r_zcc, controller)`
    pub seraph_links: Vec<(ObjId, u32, ObjId, u32, Seat)>,
    /// `UltimaOriginOfOblivion`: `(land, l_zcc)` blighted lands
    pub ultima_blighted: Vec<(ObjId, u32)>,
    /// `MoraugFuryOfAkoum`: `(controller, moraug, zcc)` pending untap delayed trigger at next extra combat
    pub moraug_untap_combats: Vec<(Seat, ObjId, u32)>,
    /// `CantAttackBlockTargetEffect(Duration.WhileControlled)`: `(target, target_zcc, src, src_zcc, controller)`
    pub cant_attack_block_while_controlled: Vec<(ObjId, u32, ObjId, u32, Seat)>,
    /// `SpellsCostIncreasingUntilYourNextTurnEffect`: `(controller, amount, filter, who, source)`
    pub cost_increases_until_turn: Vec<(Seat, u32, crate::card::Filter, String, ObjId)>,
    /// counters to remove at end of turn (`DistributeCountersEffect.withRemoveAtEndOfTurn`): `(obj, zcc, counter, n)`
    pub remove_counters_at_eot: Vec<(ObjId, u32, String, i32)>,
    /// delayed triggers waiting for a player's next draw step (`UnlessPaysDelayedEffect`)
    pub at_next_draw: Vec<(Option<Seat>, StackItem)>,
    /// `MaximumHandSizeControllerEffect(Duration.UntilYourNextTurn)`: `(affected, mod_kind, amount, source_controller)`
    pub max_hand_mods: Vec<(Seat, String, i32, Seat)>,
    /// "players can't gain life this turn" (Skullcrack): the turn it was said
    pub no_lifegain_turn: Option<u32>,
    /// the next Aura put onto the battlefield without being cast enters attached to this permanent (Java's
    /// `"attachTo:" + auraId` state value): the Aura, the permanent and its zone-change count
    pub attach_entering: Option<(ObjId, ObjId, u32)>,
    /// "until your next turn, you may cast spells of the filter as though they had flash": the player, the filter,
    /// the effect's source (Teferi, Time Raveler's +1)
    pub flash_until_next_turn: Vec<(Seat, crate::card::Filter, ObjId)>,
    /// "until your next turn, creatures can't attack you unless their controller pays ...": `(controller, cost, life,
    /// planeswalkers, only_planeswalkers, filter, src)` (Forbidding Spirit, Sivitri, Summon: Yojimbo)
    pub attack_taxes_until_your_next_turn: Vec<(Seat, String, i32, bool, bool, crate::card::Filter, ObjId)>,
    /// "you gain <ability> until your next turn" (`GainAbilityControllerEffect`, The One Ring): player, ability, source
    pub player_abilities_until_next_turn: Vec<(Seat, crate::card::AbilityDef, ObjId)>,
    /// `BecomesColorTargetEffect` overrides: `(target, zcc, colors, retain, until_eot)`
    pub color_overrides: Vec<(ObjId, u32, Vec<crate::card::Color>, bool, bool)>,
    /// `GoadTargetEffect`: `(target, zcc, goader_seat)` — expires at start of `goader_seat`'s next turn
    pub goaded: Vec<(ObjId, u32, Seat)>,
    /// `GoadTargetUntilSourceLeavesEffect`: `(target, target_zcc, source, source_zcc, goader_seat)`
    pub goaded_until_source_leaves: Vec<(ObjId, u32, ObjId, u32, Seat)>,
    /// `RendmawCreakingNestEffect`: `(target, zcc, goader_seat)` goaded for the rest of the game
    pub goaded_forever: Vec<(ObjId, u32, Seat)>,
    /// `GhostArkEffect`: `(card_id, zcc, cost)` cards in graveyard granted unearth until end of turn
    pub granted_unearth_eot: Vec<(ObjId, u32, String)>,
    /// `NukaNukeLauncherDelayedTriggeredAbility`: `(src, src_zcc, controller, victim, victim_turn_seen)`
    pub nuka_nuke_traps: Vec<(ObjId, u32, Seat, Seat, bool)>,
    /// `CurseClothWrappingsEffect`: `(card_id, zcc)` cards in graveyard granted embalm until end of turn
    pub granted_embalm_eot: Vec<(ObjId, u32)>,
    /// `AutumnWillowEffect`: `(permanent, zcc, allowed_player)` may target as though without shroud until EOT
    pub shroud_ignored_for: Vec<(ObjId, u32, Seat)>,
    /// `ConjurersBanEffect`: `(until_turn_of_seat, card_name)` cannot be cast or played
    pub cant_play_or_cast_named_until_turn: Vec<(Seat, String)>,
    /// `CreateDelayedManaTriggerEffect`: `(subtype, color, only_controller)` until end of turn
    pub delayed_mana_triggers: Vec<(String, String, Option<Seat>)>,
    /// `CantPhaseOutTargetUntilYourNextUpkeepEffect`: `(target, zcc, controller)` until controller's next upkeep
    pub cant_phase_out_until_next_upkeep: Vec<(ObjId, u32, Seat)>,
    /// `ConspireAbility` granted by static effects: `(spell_id, zcc)` pairs paid as conspire
    pub conspired_granted: Vec<(ObjId, u32)>,
    /// `AeonEngineEffect`: turn order proceeds counterclockwise when true
    pub reverse_turn_order: bool,
    /// `OrCost` branch index chosen when paying a spell/ability's `OrCost`: `(source_id, zcc, branch_index)`
    pub or_cost_chosen: Vec<(ObjId, u32, usize)>,
    /// `TheNinthDoctorEffect`: extra upkeep steps queued after the current upkeep step
    pub extra_upkeeps_after_step: Vec<Seat>,
    /// `ObekaSplitterOfSecondsEffect`: extra upkeep phases queued after `phase`
    pub extra_upkeeps_after_phase: Vec<(Seat, Step)>,
    /// `GluttonousHellkiteDynamicValue`: number of permanents sacrificed by source's `SacrificeAllEffect`
    pub sacrificed_by_source: Vec<(ObjId, i32)>,
    /// `IllusionOfChoiceEffect`: `(controller, turn)` chooses how each player votes this turn
    pub illusion_of_choice: Option<(Seat, u32)>,
    /// `HarvestMageEffect`: seats whose tapped lands produce 1 mana of any color instead until EOT
    pub harvest_mage_eot: Vec<Seat>,
    /// internal flag set while `EmbalmEffect` (not eternalize) is creating its token copy
    pub creating_embalm_token: bool,
    /// `(source_id, source_zcc, seat)` ignoring source's static restriction until EOT (`Lost in Thought`, `Volrath's Curse`, `Damping Engine`)
    pub ignored_sources_eot: Vec<(ObjId, u32, Seat)>,
    /// last permanent untapped to pay an `UntapTargetCost` (`Benthic Explorers`)
    pub last_untapped_cost: Option<ObjId>,
    /// `(card_id, zcc)` put into a graveyard from a library this turn (`The Fourteenth Doctor`)
    pub library_to_gy_this_turn: Vec<(ObjId, u32)>,
    /// `(source_id, source_zcc, exiled_card)` returned to owner's hand when source leaves (`Intellect Devourer`)
    pub exiled_until_leaves_hand: Vec<(ObjId, u32, ObjId)>,
    /// `ZevlorElturelExileTriggeredAbility`: `(controller, source)` waiting for next single-opponent-target instant/sorcery EOT
    pub zevlor_delayed_eot: Vec<(Seat, ObjId)>,
    /// `DualNature`: `(dual_nature_id, dn_zcc, token_id, token_zcc)`
    pub dual_nature_tokens: Vec<(ObjId, u32, ObjId, u32)>,
    /// `ChissGoriaForgeTyrantWatcher`: `(chiss_goria_id, turn)` already cast 1 artifact spell from exile
    pub chiss_goria_cast_used: Vec<(ObjId, u32)>,
    /// `AvatarAangWatcher`: `(seat, bitmask)` where 1=water, 2=earth, 4=fire, 8=air this turn
    pub bending_this_turn: Vec<(Seat, u8)>,
    /// `GuardianAngel`: `CLEANUP_STEP_PRE` delayed trigger triggers a priority pass in `Step::Cleanup`
    pub guardian_angel_cleanup: bool,
    /// `Camouflage`: defending players assign blockers to random piles this turn
    pub camouflage_eot: bool,
    /// `Master Warcraft`: seat choosing attackers this turn
    pub choose_attackers_eot: Option<Seat>,
    /// `Chorus of the Conclave`: `(spell_id, zcc, extra_counters)` paid when casting a creature spell
    pub chorus_extra_counters: Vec<(ObjId, u32, i32)>,
    /// `Coram, the Undertaker`: `(coram_id, zcc)` used to play a land / cast a spell from graveyard this turn
    pub coram_used_land: Vec<(ObjId, u32)>,
    pub coram_used_spell: Vec<(ObjId, u32)>,
    /// `Cyclopean Tomb`: seats with persistent upkeep triggers removing all mire counters from a land
    pub cyclopean_tomb_upkeeps: Vec<Seat>,
    /// `Apex Observatory`: `(seat, card_type)` next spell of that type cast this turn is free
    pub apex_free_cast_eot: Vec<(Seat, CardType)>,
    /// `Grell Philosopher`: `(seat, artifact_id, artifact_zcc)` Horrors controlled by `seat` gain its activated abilities EOT
    pub grell_grants_eot: Vec<(Seat, ObjId, u32)>,
    /// `Leonin Arbiter`: `(arbiter_id, arbiter_zcc, seat)` paid `{2}` to ignore cant-search EOT
    pub leonin_paid_eot: Vec<(ObjId, u32, Seat)>,
    /// `Krovikan Vampire`: `(vampire_id, vampire_zcc, victim_id, victim_zcc)` dealt damage by vampire and died this turn
    pub krovikan_died: Vec<(ObjId, u32, ObjId, u32)>,
    /// `Kaya, Spirits' Justice`: most recent batch of exiled creature cards
    pub kaya_exiled_creatures: Vec<ObjId>,
    /// `Martyrdom`: `(dest_creature, dest_zcc, protected_target, amount)` redirect next 1 damage EOT
    pub martyrdom_redirects: Vec<(ObjId, u32, Target, i32)>,
    /// `Quicksilver Elemental`: `(source_id, source_zcc, target_id, target_zcc)` EOT activated abilities grant
    pub quicksilver_grants_eot: Vec<(ObjId, u32, ObjId, u32)>,
    /// `Savage Summoning`: seats whose next creature spell this turn has flash, uncounterable, +1/+1 counter
    pub savage_summoning_eot: Vec<Seat>,
    /// `Sen Triplets`: `(controller, opponent)` opponent can't cast/activate EOT, controller may play from opp hand
    pub sen_triplets_eot: Vec<(Seat, Seat)>,
    /// `Share the Spoils`: `(src, src_zcc, seat)` already played 1 exiled card this turn
    pub share_spoils_used: Vec<(ObjId, u32, Seat)>,
    /// `Takklemaggot`: `(src, src_zcc, cursed_player)` non-Aura Takklemaggot dealing 1 damage on cursed player's upkeep
    pub takklemaggot_curse: Vec<(ObjId, u32, Seat)>,
    /// `Tawnos's Coffin`: exiled creature, attached Auras, and noted counters until coffin leaves or untaps
    pub tawnos_coffins: Vec<TawnosCoffinExile>,
    /// `Xanathar, Guild Kingpin`: `(controller, opponent)` opp can't cast spells EOT, ctrl may play top of opp library
    pub xanathar_eot: Vec<(Seat, Seat)>,
    /// `AttackedLastCombatWatcher` (`Territorial Hellkite`): `(attacker, zcc, controller, defending_seat)`
    pub hellkite_last_attacked: Vec<(ObjId, u32, Seat, Seat)>,
    /// each name `ChooseACardNameEffect` chose, by its source (Java's `sourceId + INFO_KEY` state value, which outlives
    /// the object: Comply's "until your next turn" reads it once the spell is gone), the latest last
    pub names_chosen: Vec<(ObjId, String)>,
    /// the stack object resolving: where it was on the stack (from the bottom), and its card
    pub resolving: Option<(usize, ObjId)>,
    /// the stack object resolving, off the stack while it resolves (a view shows it where it was)
    pub resolving_item: Option<StackItem>,
    /// a waiting trigger whose intervening "if" is being checked before it goes on the stack, with its event's
    /// details (`cast_spell`, `died`…): a card's condition reads them here, or in `resolving_item` as it resolves
    pub checking_item: Option<StackItem>,
    /// a triggered ability choosing its mode as it's put on the stack (not on it yet): the prompt's modes are its
    pub moding: Option<StackItem>,
    /// a card entering the battlefield from a hand while its as-enters choices are asked: Java moves it after
    /// them, so it's still in the hand, at this index (`ZonesHandler.moveCard`)
    pub entering_from_hand: Option<(ObjId, Seat, usize)>,
    /// permanent currently receiving its entering counters (its own `ADD_COUNTERS` replacements don't apply: 614.12)
    pub entering_obj: Option<ObjId>,
    /// decision logs name exiled cards in the order the cards were created (`DecisionLog.setStartOrder`), not the
    /// order they were exiled
    pub exile_by_creation: bool,
    /// a creature died this turn (`MorbidWatcher`)
    pub creature_died: bool,
    /// how many creatures died this turn (`CreaturesDiedWatcher`)
    pub creatures_died: u32,
    /// a nonland permanent left the battlefield or a spell was warped this turn (`VoidWatcher`)
    pub void_this_turn: bool,
    /// questions Java asked where the engine has no one to ask (`move_to`): which of several replacement effects
    /// applies, when they all do the same; asked before the next question or trace
    pub owed_choices: Vec<Seat>,
    /// asking whom an attacker attacks (`HumanPlayer.selectDefender`'s `TargetDefender`): the host words the target
    /// question as Java does, "player, planeswalker, or battle to attack"
    pub asking_defender: bool,
    /// choosing the targets of an optional ("you may") triggered ability as it goes on the stack: the host tells the
    /// player the "may" is asked when it resolves (`HumanPlayer.chooseTarget`'s `optionalTrigger` option)
    pub targeting_optional_trigger: bool,
    /// choosing the targets of a triggered ability as it goes on the stack (`put_triggers`): the host names the
    /// trigger's source in the prompt
    pub targeting_trigger: bool,
    /// the triggers a player is asked to order (`Query::PickTrigger`) differ only in which of several permanents that
    /// look the same each is about (`target_looks`): the host needn't ask
    pub picking_alike: bool,
    /// triggers about permanents that look the same count as copies (`target_looks`). Off for a game recorded before
    /// they did: its player answered for each one.
    pub alike_runs: bool,
    /// choosing a single required target (`min == 1 && max == 1`), so the host can expose `targetOutcome`
    pub targeting_single: bool,
    /// custom button labels for the open `Query::YesNo` (`UI.left.btn.text`, `UI.right.btn.text`): `OrCost`'s two
    /// costs ("Discard a card", "Pay 3 life"), "Odd"/"Even", etc.
    pub yes_no_buttons: Option<(String, String)>,
    /// optional `secondMessage` override for the open `Query::YesNo` (e.g. `"dungeon: <Name>"` for room choices)
    pub yes_no_second_message: Option<String>,
    /// while choosing creatures for `CrewCost` or `SaddleCost`: selected creatures, their power, the power needed,
    /// and whether Done was already pressed once
    pub crewing: Option<CrewPrompt>,
    /// transient instructions and shown/chosen cards for off-board `Query::Cards` prompts (Surveil, Scry, library order)
    pub card_prompt: Option<Box<CardPrompt>>,
    /// transient progress for an open `Query::ChooseMode` prompt (selected count, min/max, can_end)
    pub mode_prompt: Option<ModePrompt>,
    /// transient progress for an open `Query::Target` or `Query::Cards` prompt (chosen ids, can_done)
    pub target_progress: Option<TargetProgress>,
    /// a melded permanent's two cards put into a graveyard or library (`move_to`): Java's owner orders them
    /// (`ZonesHandler.chooseOrder`), asked like `owed_choices`. The cards as `move_to` put them there, in order
    pub owed_meld_orders: Vec<(Seat, ObjId, ObjId)>,
    /// the same, owed where the game can't be changed (`Game::triggers`: two or more Panharmonicons applying; two
    /// counter or token doublers)
    pub owed_replacement_choices: std::cell::RefCell<Vec<Seat>>,
    /// what the event triggers are checked for now is (`NumberOfTriggersEvent`'s entered and died permanents)
    pub trigger_cause: Option<TriggerCause>,
    /// the attacking creature currently being checked for attack triggers (`AradeshEnlistedCondition`)
    pub current_attacker: Option<ObjId>,
    /// the replacement effects already applied to damage being redirected (`event.getAppliedEffects()` passed to
    /// `Permanent.damage`), for the next `deal_damage`'s event
    pub damage_applied: Option<Vec<ObjId>>,
    /// combat lifelink life of redirected combat damage, for `deal_hits` to add to its source's
    pub redirected_life: Vec<i32>,
    /// the turn a resolving `ExileUncastCreaturesEffect` works until its end (Mistcaller)
    pub exile_uncast_turn: Option<u32>,
    /// target an Aura spell is entering attached to (CR 303.4f), consumed right after `move_to(Battlefield)` so
    /// ETB triggers with `Condition::AttachedMatches` (e.g. `Ray of Frost`) see the attachment
    pub entering_attach: Option<Target>,
    /// a card entering whose replacement effects see it as it was (Enduring Glimmer's return: Java's type effect
    /// applies once it's there, so "creatures enter tapped" still taps it)
    pub enters_as: Option<(ObjId, Arc<CardDef>)>,
    /// extra turns to take, the last added first (`TurnMod`)
    pub extra_turns: Vec<Seat>,
    /// objects currently in a graveyard that have a `SimpleStaticAbility { graveyard: true, .. }`
    pub graveyard_statics: Vec<ObjId>,
    /// `(index in extra_turns, source, source_zcc)` for extra turns whose controller loses at that turn's end step
    pub extra_turn_lose: Vec<(usize, ObjId, u32)>,
    /// set for the current turn if it was an extra turn with `lose_at_end` (`AddExtraTurnControllerEffect(true)`)
    pub current_turn_lose: Option<(ObjId, u32)>,
    /// extra-turn modifier tags (`(index in extra_turns, tag)`): `"no_damage_prevention"`, `"no_power_up"`
    pub extra_turn_mods: Vec<(usize, String)>,
    /// active extra-turn modifier tags for the current turn
    pub active_extra_turn_mods: Vec<String>,
    /// while extra turns are taken, the player whose turn in the normal order they came after: the normal order goes
    /// on from them (`GameImpl.playExtraTurns`, then `playerList.getNext`)
    pub extra_turns_after: Option<Seat>,
    /// Emrakul, the Promised End: (player, controller) for a player's next turn, controlled by another
    pub control_next_turn: Vec<(Seat, Seat)>,
    /// (player, controller) while a player's turn is controlled by another; an extra turn follows it
    pub controlled_by: Vec<(Seat, Seat)>,
    /// "at the beginning of your first upkeep" delayed triggers (Devourer of Destiny's), each its controller's
    pub at_first_upkeep: Vec<StackItem>,
    /// Chancellor of the Annex delayed triggers waiting for each opponent's first spell: `(opponent, controller, card, zcc)`
    pub chancellor_annex: Vec<(Seat, Seat, ObjId, u32)>,
    pub grants: Arc<Vec<Grant>>,
    /// what conditional mana an effect made can be spent on (`AddConditionalManaEffect`'s ability): a
    /// `conditional_pool` entry names it by `rules::EFFECT_MANA` plus its place here
    pub effect_mana: Arc<Vec<AbilityDef>>,
    /// `conditional_pool` indices (`rules::EFFECT_MANA + k`) that aren't lost as steps and phases end until end of turn
    /// (`Karn, Legacy Reforged`)
    pub eot_conditional_mana: Vec<usize>,
    /// abilities lost until end of turn: (permanent, its zcc, the ability, the turn)
    pub lost_until_eot: Vec<(ObjId, u32, AbilityDef, u32)>,
    /// abilities lost until a player's next turn (`LoseAbilityTargetEffect(…, Duration.UntilYourNextTurn)`: Mu
    /// Yanling's "loses flying"): (permanent, its zcc, the ability, the player whose turn ends it)
    pub lost_until_turn_of: Vec<(ObjId, u32, AbilityDef, Seat)>,
    /// abilities lost while permanent stays on battlefield (`LoseAbilitySourceEffect(…, Duration.WhileOnBattlefield | Custom)`)
    pub lost_while_on_bf: Vec<(ObjId, u32, AbilityDef)>,
    /// `BlocksIfAbleAllEffect(filter, Duration.EndOfTurn)`: `(source, filter, controller)`
    pub blocks_if_able_eot: Vec<(ObjId, Filter, Seat)>,
    /// permanents a "becomes a creature until your next turn" made one (Nissa, Vital Force's land): (permanent, its
    /// zcc, the player whose turn ends it, and what it was before: its card, the card it goes back to as it leaves,
    /// its base power and toughness and their timestamp)
    pub animated_until_turn_of: Vec<AnimatedUntil>,
    /// permanents transformed by `BecomesCreatureTargetEffect(..., Duration::UntilSourceLeaves)` (Kitesail Larcenist)
    pub animated_until_source_leaves: Vec<AnimatedUntilSourceLeaves>,
    /// game-long record of `(source, player_seat)` where `source` dealt damage to `player_seat` (`DiseasedVerminWatcher`)
    pub damaged_players_ever: Vec<(ObjId, Seat)>,
    /// what made a permanent block this turn if able, with the permanent's zone change count (its hint names it)
    pub must_block_from: Vec<(ObjId, u32, ObjId)>,
    /// the game log's lines as Java writes them (`informPlayers`), while it's kept (replays and the AI's copy compare
    /// it with Java's; docs/rust/Views.md)
    pub log: Option<Vec<String>>,
    /// the game's events since they were last taken, while they're kept (a hosted game's views carry them)
    pub events: Option<Vec<GameEvent>>,
    /// permanents exiled instead if they would die this turn
    pub exile_if_dies: Vec<(ObjId, u32)>,
    /// cards exiled instead if they would be put into a graveyard this turn (`ThatSpellGraveyardExileReplacementEffect`:
    /// Torrential Gearhulk's instant, from anywhere)
    pub exile_if_graveyard: Vec<ObjId>,
    /// this combat's attackers as they were declared, each with how many triggers were waiting once it was tapped
    /// for its attack: Java taps each attacker and asks its exert replacement in turn (`Combat.resumeSelectAttackers`),
    /// so an exert trigger waits before a later attacker's "becomes tapped" one
    pub attack_taps: Vec<(ObjId, usize)>,
    /// control changes with a duration, oldest first
    pub control_changes: Vec<ControlChange>,
    /// creatures dealt damage this turn, by source (`DamagedByWatcher`): the source, the creature, its zone change
    /// count (Anger of the Gods exiles each one it damaged)
    pub damaged_by_source: Vec<(ObjId, ObjId, u32)>,
    /// permanents targeted this turn `(obj, zcc)` for `BecomesTargetSourceFirstTimeTriggeredAbility`
    pub targeted_this_turn: Vec<(ObjId, u32)>,
    /// players dealt combat damage this turn, by source (Steel Hellkite's watcher): the source, the player
    pub combat_damaged_players: Vec<(ObjId, Seat)>,
    /// players dealt any damage this turn, by source (`PlayerDamagedBySourceWatcher`): the source, its zone change
    /// count then, the player
    pub damaged_players: Vec<(ObjId, u32, Seat)>,
    /// the permanents that dealt combat damage this game, as the objects they were (Ruric Thar's watcher: a source on
    /// the battlefield, with its zone-change count then)
    pub combat_damage_sources: Vec<(ObjId, u32)>,
    /// the creatures that attacked this turn, as they were (`AttackedThisTurnWatcher.getAttackedThisTurnCreatures`)
    pub attacked_this_turn: Vec<(ObjId, u32)>,
    /// creatures that attacked during each player's last turn (`AttackedLastTurnWatcher`)
    pub attacked_last_turn: Vec<(Seat, Vec<(ObjId, u32)>)>,
    /// the permanents each player put one or more +1/+1 counters on this turn, as they were (Kid Loki's watcher)
    pub p1p1_put_this_turn: Vec<(Seat, ObjId, u32)>,
    /// the cards discarded this turn, as the cards they became in the graveyard (`MayhemWatcher`)
    pub discarded_this_turn: Vec<(ObjId, u32)>,
    /// cards milled into a graveyard this turn (`CardsMilledWatcher`, `MilledThisTurnPredicate`)
    pub milled_this_turn: Vec<(ObjId, u32)>,
    /// reflexive triggers attached to active regeneration shields (`RegenerateSourceWithReflexiveEffect`)
    #[allow(clippy::type_complexity)]
    pub regen_reflexives: Vec<(ObjId, u32, Seat, Vec<EffectDef>, Vec<Vec<Target>>, Vec<Vec<u32>>, String)>,
    /// the players whose lands have all basic land types until end of turn (Energybending)
    pub all_basics_until_eot: Vec<Seat>,
    /// subtypes permanents have until end of turn (Sarkhan, Dragon Ascendant's "becomes a Dragon"): the permanent,
    /// its zone change count, the subtype
    pub subtypes_until_eot: Vec<(ObjId, u32, String)>,
    /// replaced creature types until end of turn (`BecomesChosenCreatureTypeSourceEffect`): `(id, zcc, saved_prev)`
    pub creature_types_until_eot: Vec<(ObjId, u32, Option<Vec<String>>)>,
    /// subtypes permanents have for as long as they stay (amass's `AddCardSubTypeTargetEffect`, `Duration.Custom`)
    pub subtypes_while_there: Vec<(ObjId, u32, String)>,
    /// permanents that don't untap during their controller's next untap step (and their zone change count)
    pub skip_next_untap: Vec<(ObjId, u32)>,
    /// players whose next untap step is skipped, once for each (`SkipNextPlayerUntapStepEffect`'s `TurnMod`)
    pub skip_untap_steps: Vec<Seat>,
    /// `DontUntapInControllersUntapStepTargetEffect`: a permanent (its zone change count) that doesn't untap while its
    /// source (its zone change count) stays on the battlefield under the controller it had (`Some`,
    /// `WhileControlled`), or (None, `DontUntapAsLongAsSourceTappedEffect`) while the source stays tapped
    pub dont_untap_while: Vec<(ObjId, u32, ObjId, u32, Option<Seat>)>,
    /// `DontUntapInControllersUntapStepTargetEffect(Duration.WhileOnBattlefield)`: target doesn't untap while its
    /// source remains on the battlefield regardless of tapped state or controller (Neko-Te, Somnophore, Origin of Iron Man)
    pub dont_untap_while_bf: Vec<(ObjId, u32, ObjId, u32)>,
    /// `CanBlockAdditionalCreatureTargetEffect` this turn: the creature, its zone change count, how many more it can
    /// block (0: any number)
    pub extra_blocks: Vec<(ObjId, u32, i32)>,
    /// combat requirements resolved this turn: what (its zone change count) must be blocked by all able, must attack,
    /// or must block (the attacker named, with its zone change count), and whether it lasts only this combat
    pub requirements: Vec<Requirement>,
    /// extra phases to come (Java's turn mods, kept from turn to turn as Java keeps them): whose turn, the phase
    /// (its first step), the phase it comes after (None: the current one), and whether an extra main phase follows it
    /// (`AddCombatAndMainPhaseEffect`); the last one added is used first
    pub extra_phases: Vec<(Seat, Step, Option<Step>, bool)>,
    /// while an extra phase is played: the step the turn goes on with after it (and the extra phases after it)
    pub resume_step: Option<Step>,
    /// this turn's own combat phase is over (`FirstCombatPhaseCondition`: an extra one doesn't count)
    pub combat_phase_done: bool,
    /// an additional end step has already been entered this turn (Y'shtola Rhul: "if it's the first end step")
    pub extra_end_step_done: bool,
    /// `DontUntapInControllersUntapStepAllEffect` until your next turn: its controller, "you" or "any", the filter,
    /// the source and the turn it resolved; it applies in the next untap step of that player's turn
    pub dont_untap_next: Vec<(Seat, String, Filter, ObjId, u32)>,
    /// `AttacksIfAbleAllEffect` until your next turn: its controller, the filter and the source
    pub attacks_if_able_next: Vec<(Seat, Filter, ObjId)>,
    /// triggered abilities with a limit each turn that triggered this turn: source, its zone changes, ability index
    pub triggered_this_turn: Vec<(ObjId, u32, usize)>,
    /// triggered abilities with a limit each game that triggered: source, its zone changes, ability index
    pub triggered_this_game: Vec<(ObjId, u32, usize)>,
    /// the Career timed twists that have triggered (`crate::career`, once each game): their source and ability index
    pub career_fired: Vec<(ObjId, usize)>,
    /// while triggered abilities go on the stack: what their targets trigger (ward, valiant), which Java's
    /// `addSimultaneousEvent` holds until every player's are on (`GameImpl.checkTriggered`)
    pub targeted_later: Option<Vec<StackItem>>,
    /// permanents sacrificed together: where in `pending` the next one's sacrifice triggers go (before what their
    /// leaving triggers)
    pub sac_insert: Option<usize>,
    /// set by `put_cards(..., BattlefieldTapped)` so `enter_battlefield` marks the permanent tapped before
    /// `EventType::EntersBattlefield` replacements (`EnterUntappedAllEffect`) run
    pub entering_tapped: bool,
    /// the cards an effect is putting onto the battlefield at once, in order (they see each other enter)
    pub entering_together: Vec<ObjId>,
    /// the color the last "any color" mana was made in without asking (one color owed): Java asks it
    pub any_color_made: Option<crate::card::Color>,
    /// combat damage's sources' deathtouch and lifelink as the step started: Java doesn't apply continuous effects
    /// again while the damage is dealt (Skrelv's Hive's corrupted lifelink, the poison counters coming with it)
    pub combat_keywords: Vec<(ObjId, bool, bool)>,
    /// activated abilities with a limit each turn activated this turn: source, ability index
    pub activated_this_turn: Vec<(ObjId, usize)>,
    /// the battlefield as the current action began, for the dies triggers of what it moves all at once
    pub lookback: Vec<ObjId>,
    /// while the state-based actions move permanents: where in `pending` the batch's triggers start. Java queues the
    /// moves' zone-change events as simultaneous events, handled after the batch, so a reflexive trigger a replacement
    /// fires as one moves (Valentin's "When you do") waits before all of them.
    pub simultaneous_from: Option<usize>,
    /// what was sacrificed since Java last reset its short-living LKI (`resetShortLivingLKI`)
    pub short_lki: Vec<ObjId>,
    /// Etchings of Kumano that left the battlefield, with their controller and the turn: one leaving in the same
    /// action as a creature still exiles it, though its card shows the saga by then
    pub etchings_left: Vec<(ObjId, Seat, u32)>,
    /// cards exiled until a permanent (and its zone change count) leaves the battlefield
    pub exiled_until_leaves: Vec<(ObjId, u32, ObjId)>,
    /// the last token class made, as `token_image` picked its image: name, class, set, image; the tokens of it
    /// that enter take it
    pub token_made: Option<(String, String, String, u32)>,
    /// earthbent lands (with their zone change counts): when one dies or is exiled, it returns tapped
    pub earthbent: Vec<(ObjId, u32)>,
    /// cards exiled into a permanent's own exile zone (its id and zone change count), that stay there
    pub exiled_for_source: Vec<(ObjId, u32, ObjId)>,
    /// cards to return now: their exiling permanent left (`OnLeaveReturnExiledAbility`, which uses no stack), with
    /// the seat whose trigger that is
    pub returning: Vec<(Seat, ObjId)>,
    /// damage permanents were dealt since triggers were last checked, in order, combat flag, and excess damage
    /// (`DAMAGED_BATCH_FOR_ONE_PERMANENT`)
    pub damaged_batch: Vec<(ObjId, i32, bool, i32)>,
    /// damage players were dealt since triggers were last checked: source, player, amount, combat
    /// (`DAMAGED_BATCH_FOR_ONE_PLAYER`)
    pub player_damage_batch: Vec<(ObjId, Seat, i32, bool)>,
    /// damage dealt since triggers were last checked: source, amount, combat, and the controller of the source when
    /// it's a spell (`DAMAGED_BATCH_BY_SOURCE`)
    pub source_damage_batch: Vec<(ObjId, i32, bool, Option<Seat>)>,
    /// damage dealt to creatures since triggers were last checked: source, amount, combat (`DealsDamageToOneOrMoreCreatures`)
    pub source_creature_damage_batch: Vec<(ObjId, i32, bool)>,
    /// mana abilities activated so far: each one's damage is its own batch (`processManaAction`)
    pub mana_batch: u64,
    /// "opponents are dealt noncombat damage" sources that triggered, with the mana batch they triggered in
    pub noncombat_fired: Vec<(ObjId, u64)>,
    /// "one or more … enter" triggers since triggers were last checked, after the others (`ZONE_CHANGE_BATCH`)
    pub batch_pending: Vec<StackItem>,
    /// an end-the-turn effect resolved (`Turn.endTurn`, Time Stop): the turn skips to its cleanup step, and no
    /// triggered ability goes on the stack until then (`isEndTurnRequested`)
    pub end_turn: bool,
    /// a card was put into exile from a graveyard or the battlefield since triggers were last checked (Ketramose)
    pub exiled_batch: bool,
    /// the cards that left a graveyard since triggers were last checked (`ZONE_CHANGE_BATCH`)
    pub left_graveyard: Vec<ObjId>,
    /// cards discarded since the last `DISCARDED_CARDS` (`Game::discarded_cards`)
    pub discarded: Vec<(Seat, ObjId)>,
    /// `LOST_LIFE_BATCH_FOR_ONE_PLAYER` triggers waiting for the batch: the player who lost life, and the trigger
    /// with the total as its X
    pub life_batch: Vec<(Seat, StackItem)>,
    /// the spell resolving and its controller, after it's off the stack
    pub resolving_controller: Option<(ObjId, Seat)>,
    /// while a `not_first` target is chosen: the ability's targets chosen before it
    pub chosen_before: Vec<Target>,
    /// while a player is chosen, not targeted (`TargetPlayer.withNotTarget(true)`: `PromiseGiftCost`'s opponent):
    /// hexproof and protection don't leave a player out
    pub choosing_player: bool,
    /// while an Aura enters the battlefield without being cast (CR 303.4f / CR 303.4g): skip targeting-only
    /// restrictions (shroud, hexproof, Flagbearer, etc.), while keeping enchant filters, protection, and can_attach_to
    pub choosing_aura_attach: bool,
    /// lands that are a basic land type (`TideShaperEffect` and `BecomesBasicLandTargetEffect`)
    pub land_becomes: Vec<LandBecomes>,
    /// `GiveManaAbilityAndCastSourceAbility`: (land, land_zcc, card, card_zcc, granted mana abilities)
    pub exile_mana_grants: Vec<(ObjId, u32, ObjId, u32, Vec<AbilityDef>)>,
    /// cards exiled until something leaves that go back to their owner's hand, not the battlefield (Kitesail
    /// Freebooter's)
    pub return_to_hand: Vec<ObjId>,
    /// this combat has a first-strike damage step
    pub first_strike_step: bool,
    /// `FirstStrikeWatcher`: the creatures that dealt damage in this combat's first-strike step (702.7c: only double
    /// strike deals damage again)
    pub first_strikers: Vec<ObjId>,
    /// the game is over (a player lost, or it reached its last turn)
    pub over: bool,
    /// multiplayer attack direction (`LEFT`, `RIGHT`, `MULTIPLE`)
    pub attack_option: MultiplayerAttackOption,
    /// Commander / Brawl / Oathbreaker command-zone rules
    pub commander_rules: CommanderRules,
    /// end the game once all human seats have lost (multiplayer vs AI)
    pub ends_when_humans_out: bool,
    /// seats controlled by human players (used with `ends_when_humans_out`)
    pub human_seats: Vec<Seat>,
    /// optional team id per seat (empty = FFA / 2P; equal ids = allies, e.g. Two-Headed Giant)
    pub ally_teams: Vec<u8>,
    /// Career Horde wave counter
    pub horde_turns: i32,
    /// Career Archenemy next scheme index
    pub archenemy_index: usize,
    /// Currently resolving Archenemy scheme `(name, text)` for view/prompt context (#716)
    pub active_scheme: Option<(String, String)>,
    /// Transient hand-card prompt action (e.g. `"discard"`) so hosts render clear instructions
    pub hand_action: Option<&'static str>,
    /// (viewer, owner) pairs granted permission to see `owner`'s hand (`watchedHands`)
    pub watched_hands: Vec<(Seat, Seat)>,
    /// what Java's per-turn watchers saw this turn (`TurnWatch`), cleared as each turn begins
    pub watch: TurnWatch,
}

/// A spell cast this turn, as `SpellsCastWatcher` keeps it: its characteristics as it was cast
#[derive(Clone, Debug, PartialEq)]
pub struct SpellSeen {
    pub caster: Seat,
    pub card: ObjId,
    pub card_zcc: u32,
    pub from: Option<Zone>,
    pub creature: bool,
    /// artifact, legendary or Saga (`HistoricPredicate`)
    pub historic: bool,
    /// its mana value as cast, X included (`Spell.getManaValue`)
    pub mv: i32,
}

/// A resolved layer 7b effect whose numbers are worked out each time they're read (`SetBasePtEffect`): on `id`
/// while it's that object (`zcc`), from `source` for `controller` with the ability's `x`; `None` leaves that
/// characteristic to the others; `until_eot` ends it in cleanup
#[derive(Clone, Debug, PartialEq)]
pub struct BasePtSet {
    pub id: ObjId,
    pub zcc: u32,
    pub power: Option<crate::card::Amount>,
    pub toughness: Option<crate::card::Amount>,
    pub source: ObjId,
    pub controller: Seat,
    pub x: i32,
    pub at: u64,
    pub until_eot: bool,
}

/// A resolved `BecomesBasicLandTargetEffect` or `TideShaperEffect` on `land` (`land_zcc`): kept while `land` is on
/// the battlefield (`source`, if set, must also stay), cleared at cleanup when `until_eot` is true.
#[derive(Clone, Debug, PartialEq)]
pub struct LandBecomes {
    pub land: ObjId,
    pub land_zcc: u32,
    pub source: Option<(ObjId, u32)>,
    pub until_eot: bool,
    pub lose_other: bool,
    pub land_types: Vec<String>,
}

/// An object as it was: its id and zone-change count (Java's `MageObjectReference`)
pub type ObjRef = (ObjId, u32);

/// What Java's watchers that reset each turn saw this turn, for the conditions, values and predicates that read them
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurnWatch {
    /// per-card turn-scoped watcher counters (`get_turn_watch` / `inc_turn_watch`)
    pub card_watch: Vec<(String, ObjId, i32)>,
    /// the players who ventured into the dungeon this turn (`VENTURED`: `KeenEaredSentryWatcher`)
    pub ventured: Vec<Seat>,
    /// `(controller, subtypes)` of creatures that dealt combat damage to a player this turn (`Freerunning`/`Prowl`)
    pub combat_damaged_subtypes: Vec<(Seat, Vec<String>)>,
    /// the players who activated an equip ability this turn (`ACTIVATED_ABILITY` of an `EquipAbility`:
    /// `BruenorBattlehammerWatcher`)
    pub equip_activated: Vec<Seat>,
    /// `ExertedThisTurnWatcher`: the creatures exerted this turn, as they were
    pub exerted: Vec<(ObjId, u32)>,
    /// the players each attacker was declared attacking this turn (`ATTACKER_DECLARED` with a player as its
    /// defender: Angel of Destiny's watcher), the attacker as it was
    pub attacked_players: Vec<(ObjId, u32, Seat)>,
    /// (attacker controller, defending opponent seat) declared this combat (`MeleeWatcher`)
    pub attacked_players_combat: Vec<(Seat, Seat)>,
    /// `SpellsCastWatcher`, in the order they were cast
    pub spells: Vec<SpellSeen>,
    /// the controllers of face-down creatures that entered the battlefield this turn (Tunnel Tipster's watcher)
    pub face_down_creature_entered: Vec<Seat>,
    /// who played a land or cast a spell from exile this turn (Visions of Phyrexia's watcher)
    pub played_from_exile: Vec<Seat>,
    /// who cast a kicked spell this turn (Vine Gecko's watcher)
    pub kicked_cast: Vec<Seat>,
    /// creature and planeswalker cards put into a graveyard since the last beginning of combat this turn, as the
    /// cards they became there (Storrev, Devkarin Lich's watcher)
    pub to_graveyard_this_combat: Vec<(ObjId, u32)>,
    /// spells cast this turn while their caster controlled a Mount, as the spells they were (Steer Clear's watcher)
    pub cast_with_mount: Vec<(ObjId, u32)>,
    /// permanents turned face up this turn and the player who turned each (`TURNED_FACE_UP`'s player: Growing Dread)
    pub turned_face_up_by: Vec<(ObjId, Seat)>,
    /// `PermanentsSacrificedWatcher`: who sacrificed, and whether it was an artifact
    pub sacrificed: Vec<(Seat, bool)>,
    /// `CardsLeftGraveyardWatcher`: the owner of each card that left a graveyard
    pub left_graveyard: Vec<Seat>,
    /// `RamsesAssassinLordWatcher`: `(defending_player, attacker_controller)` pairs attacked by an Assassin this turn
    pub attacked_by_assassin: Vec<(Seat, Seat)>,
    /// `ParadoxHazeWatcher`: whether an upkeep step has already ended this turn
    pub had_upkeep: bool,
    /// `PowerSurgeWatcher`: number of untapped lands active player controlled at the beginning of this turn
    pub untapped_lands_at_turn_start: i32,
    /// `MindstormCrownWatcher`: number of cards active player had in hand at the beginning of this turn
    pub active_hand_at_turn_start: usize,
    /// `SpiderMan2099Watcher`: seats that played a land or cast a spell from a non-hand zone this turn
    pub played_from_non_hand: Vec<Seat>,
    /// `DesolationWatcher`: seats that tapped a land for mana this turn
    pub tapped_land_for_mana_this_turn: Vec<Seat>,
    /// `KadenaSlinkingSorcererWatcher`: seats that cast a face-down creature spell this turn
    pub cast_face_down_creature: Vec<Seat>,
    /// `SilumgarScavengerExploitedWatcher`: `(creature, zcc)` exploited this turn
    pub exploited_creatures: Vec<(ObjId, u32)>,
    /// `Kalamax`: instant spells cast this turn, one entry per cast
    pub instants_cast: Vec<Seat>,
    /// `StaticAlternativeCostEffect { once_each_turn: true }`: `(source, zcc)` used this turn
    pub used_alt_cost_sources: Vec<(ObjId, u32)>,
    /// `ForetoldWatcher`: seats that foretold a card this turn
    pub foretold_this_turn: Vec<Seat>,
    /// `SentinelTowerWatcher`: total instant and sorcery spells cast this turn
    pub instants_sorceries_cast: i32,
    /// `Dargo`: seats that sacrificed an artifact or creature this turn (one entry per sacrifice)
    pub artifacts_or_creatures_sacrificed: Vec<Seat>,
    /// `TaleOfKataraAndTophWatcher`: `(creature, zcc)` tapped this turn
    pub tapped_creatures: Vec<(ObjId, u32)>,
    /// `ElvishRefuelerWatcher`: seats that activated an exhaust ability this turn
    pub exhaust_activated: Vec<Seat>,
    /// `AnheloThePainterWatcher`: seats that cast an instant or sorcery spell this turn
    pub instant_or_sorcery_cast_by: Vec<Seat>,
    /// `AdvancingTheSpiritWatcher`: seats that activated a power-up ability this turn
    pub powerup_activated: Vec<Seat>,
    /// `MightyServantOfLeukOWatcher`: `(vehicle, zcc)` already crewed this turn
    pub crewed_vehicles: Vec<(ObjId, u32)>,
    /// `AlaniaDivergentStormWatcher`: seats that cast an instant, sorcery, or Otter spell this turn
    pub instant_cast_by: Vec<Seat>,
    pub sorcery_cast_by: Vec<Seat>,
    pub otter_cast_by: Vec<Seat>,
    /// `ZurzothChaosRiderDrawAbility`: seats that already drew a card this turn
    pub drew_card_this_turn: Vec<Seat>,
    /// `Erayo`: total spells cast this turn (all players)
    pub total_spells_cast_turn: i32,
    /// `ErayosEssence`: seats that have cast a spell this turn
    pub cast_spell_this_turn: Vec<Seat>,
    /// `ProfessorHojoWatcher`: seats that already activated an ability targeting own creature this turn
    pub hojo_activated: Vec<Seat>,
    /// `MoraugFuryOfAkoumWatcher`: attack count per `(creature, zcc)` this turn
    pub creature_attack_count: Vec<(ObjId, u32)>,
    /// `TheTwelfthDoctorWatcher`: seats that cast a spell from non-hand this turn
    pub cast_from_non_hand: Vec<Seat>,
    /// `TheFourthDoctorWatcher`: seats that played a historic card from top of library this turn
    pub fourth_doctor_used: Vec<Seat>,
    /// `Arboria`: whether active player cast a spell or had a nontoken permanent enter this turn
    pub active_acted_for_arboria: bool,
    /// `SurveilWatcher`: `(card, zcc, seat)` cards put into graveyard by surveil this turn
    pub surveilled_to_gy: Vec<(ObjId, u32, Seat)>,
    /// `BlockedAttackerWatcher`: `(blocker, b_zcc, attacker, a_zcc, attacker_ctrl)` pairs this turn
    pub blocked_pairs: Vec<(ObjId, u32, ObjId, u32, Seat)>,
    /// `BellBorcaSpectralSergeantWatcher`: greatest MV among face-up cards put into exile this turn
    pub max_exiled_mv_this_turn: i32,
    /// `CaptainAmericaLivingLegendWatcher`: tapped count per `(obj, zcc)` this turn
    pub tapped_count: Vec<(ObjId, u32)>,
    /// `TheHolodeckWatcher`: `(holodeck, zcc)` used this turn
    pub holodeck_used: Vec<(ObjId, u32)>,
    /// `DiscardedCardWatcher`: who discarded, once a card
    pub discarded: Vec<Seat>,
    /// who discarded one or more cards together, once each `DISCARDED_CARDS` event (Rielle's watcher)
    pub discard_batches: Vec<Seat>,
    /// `ScryOrSurveilWatcher`: who scried or surveilled
    pub scried: Vec<Seat>,
    /// `InvestigatedWatcher`: who investigated this turn (`Erdwal Illuminator`)
    pub investigated: Vec<Seat>,
    /// `RasputinDreamweaverWatcher`: permanents that started this turn untapped
    pub started_untapped: Vec<ObjId>,
    /// `ChurningReservoirWatcher`: an oil counter was removed this turn, or a permanent with an oil counter died
    pub oil_removed: bool,
    pub oil_died: Vec<Seat>,
    /// `SyrixCarrierOfTheFlameCondition`: owners whose creature card left their graveyard this turn
    pub creature_left_gy: Vec<Seat>,
    /// `TheSpaceFamilyGoblinsonWatcher`: who rolled a die this turn (one entry per roll)
    pub dice_rolled: Vec<Seat>,
    /// `FacedDilemmaWatcher`: who faced a dilemma this turn (one entry per dilemma, CR 700.17)
    pub faced_dilemma: Vec<Seat>,
    /// `SpinyStarfishWatcher`: `(obj, zcc)` each time a permanent regenerated this turn
    pub regenerated: Vec<(ObjId, u32)>,
    /// `JandorsRingWatcher`: cards drawn this turn
    pub drawn_cards: Vec<ObjId>,
    /// `JabarisInfluenceWatcher`: `(attacker, zcc, defender)` declared attacking this turn
    pub attacked_player: Vec<(ObjId, u32, Seat)>,
    /// `EldaConjurerofSpectacleWatcher`: who cast a nonlegendary creature spell this turn
    pub nonlegendary_creatures_cast: Vec<Seat>,
    /// `CaptainNghathrodWatcher` / `GhostOfRamirezDePietroWatcher`: `(card, zcc)` put into graveyard from library or discarded this turn
    pub library_to_gy_cards: Vec<(ObjId, u32)>,
    pub discarded_cards: Vec<(ObjId, u32)>,
    /// `CreatedTokenWatcher`: `(controller, subtype)` for tokens created this turn
    pub tokens_created_subtypes: Vec<(Seat, String)>,
    /// `CardsPutIntoGraveyardWatcher`: each card put into a graveyard, its zone-change count there, and whether it
    /// came from the battlefield
    pub to_graveyard: Vec<(ObjId, u32, bool)>,
    /// `CruelCalculationsWatcher`: the owner of each card put into a graveyard from a library (milled or otherwise)
    pub library_to_graveyard: Vec<Seat>,
    /// `CrewedVehicleWatcher`: (vehicle, its zone-change count, a creature that crewed it, its count)
    pub crewed: Vec<(ObjId, u32, ObjId, u32)>,
    /// `LifeLostThisTurnWatcher`: a `LOST_LIFE_BATCH_FOR_ONE_PLAYER` for each, once a batch
    pub life_loss_batches: Vec<Seat>,
    /// the players who lost life since the last batch
    pub life_loss_unbatched: Vec<Seat>,
    /// `CommittedCrimeWatcher`: who committed a crime
    pub crimes: Vec<Seat>,
    /// `CreaturesDiedWatcher`: the controller of each creature that died
    pub died: Vec<Seat>,
    /// `ZuberasDiedWatcher`: number of Zuberas that died this turn
    pub zuberas_died: i32,
    /// number of lands returned by the resolving `SweepEffect` (`SweepNumber`)
    pub sweep_count: i32,
    /// each permanent put into a graveyard from the battlefield (a dies event, `ZoneChangeEvent.isDiesEvent`), as
    /// (its controller, an artifact, a creature, a token): Ichor Shade's and Gadrak's watchers
    pub dies: Vec<(Seat, bool, bool, bool)>,
    /// `PermanentsEnteredBattlefieldWatcher` and the like: each permanent that entered, as (its controller, an
    /// artifact, a creature, a Goblin)
    pub entered: Vec<(Seat, bool, bool, bool)>,
    /// the same permanents, with their zone-change counts as they entered and their controllers then
    /// (`PermanentsEnteredBattlefieldWatcher.getThisTurnEnteringPermanents`)
    pub entered_permanents: Vec<(ObjId, u32, Seat)>,
    /// `PermanentsEnteredBattlefieldWatcher`'s `enteringBattlefieldLastTurn`: each permanent that entered last turn,
    /// as (its controller then, whether it was a creature, the object), kept as this turn's watch begins
    pub entered_last_turn: Vec<(Seat, bool, ObjId)>,
    /// `COUNTER_ADDED` for +1/+1 counters: who put them, and how many (Iridescent Hornbeetle's watcher)
    pub p1p1_put: Vec<(Seat, i32)>,
    /// `CardsExiledThisTurnWatcher`: objects put into exile
    pub exiled: u32,
    /// the controller of each creature exiled from the battlefield (Vren, the Relentless' watcher)
    pub exiled_creatures: Vec<Seat>,
    /// `TriggeredAbility.setDidThisTurn`: the "do this only once each turn" abilities done this turn (the source, its
    /// zone-change count, the ability's index)
    pub did_this_turn: Vec<(ObjId, u32, usize)>,
    /// `CastFromGraveyardOnceWatcher`: the permanents (and their zone-change counts) whose "once during each of your
    /// turns, cast from your graveyard" was used this turn
    pub graveyard_once: Vec<(ObjId, u32)>,
    /// `BlockedThisTurnWatcher`: each creature declared as a blocker this turn, as it was
    pub blocked: Vec<(ObjId, u32)>,
    /// `BLOCKER_DECLARED` this turn: each blocker and the attacker it blocked, as they were then (Triton Tactics'
    /// watcher)
    pub blocks: Vec<((ObjId, u32), (ObjId, u32))>,
    /// Triton Tactics' delayed tap: each resolved spell (as it was) and the creatures it untapped, as they were, for
    /// its end of combat trigger to read even once they're gone (Java's `MageObjectReference`s)
    pub triton_tactics: Vec<(ObjRef, Vec<ObjRef>)>,
    /// `DAMAGED_PLAYER` and `DAMAGED_PERMANENT` this turn, in order
    pub damage: Vec<DamageSeen>,
    /// each permanent that left the battlefield this turn (`ZONE_CHANGE` from it)
    pub left_battlefield: Vec<LeftSeen>,
    /// `COUNTER_ADDED` this turn: who put them (when known), on what, as it was, which counter, how many, and
    /// whether it was a creature
    pub counters_put: Vec<(Option<Seat>, ObjId, u32, String, i32, bool)>,
    /// `SURVEILED`: who surveilled
    pub surveiled: Vec<Seat>,
    /// `SACRIFICED_PERMANENT`: who sacrificed, and the permanent as it was (the card or token it became, its count)
    pub sacrificed_objs: Vec<(Seat, ObjId, u32)>,
    /// `SACRIFICED_PERMANENT`: who sacrificed, and the subtypes it had on the battlefield (Briarbridge Patrol)
    pub sacrificed_subtypes: Vec<(Seat, Vec<String>)>,
    /// `ACTIVATED_ABILITY` of a loyalty ability: who activated it, once each (Kiora of Salt and Sand's watcher)
    pub loyalty_activated: Vec<Seat>,
    /// `ACTIVATED_ABILITY` of a cycling ability: who cycled which card, in order (Valiant Rescuer's watcher)
    pub cycled: Vec<(Seat, ObjId)>,
    /// creatures that fought this turn (`BoxingRingWatcher`)
    pub fought_this_turn: Vec<ObjId>,
    /// attackers that enlisted a creature this combat (`AradeshEnlistWatcher`)
    pub enlisted_this_combat: Vec<(ObjId, u32)>,
    /// players who searched their own library this turn (`ArchiveTrapWatcher`)
    pub searched_own_library: Vec<Seat>,
    /// players whose noncreature permanent was destroyed this turn by an opponent's spell or ability (`CobraTrapWatcher`)
    pub noncreature_destroyed_by_opponent: Vec<Seat>,
    /// players whose creature spell was countered this turn by an opponent's spell or ability (`SummoningTrapWatcher`)
    pub creature_spell_countered_by_opponent: Vec<Seat>,
    /// attackers declared in the most recent combat (`AttackingBlockingDelayedWatcher`)
    pub attackers_combat: Vec<ObjId>,
    /// blockers declared in the most recent combat (`AttackingBlockingDelayedWatcher`)
    pub blockers_combat: Vec<ObjId>,
    /// life lost via `BloodTributeLoseLifeEffect`, keyed by source `ObjId`
    pub blood_tribute_lost: Vec<(ObjId, i32)>,
    /// players who cast a spell from a graveyard or activated an ability of a card in a graveyard this turn (`LaboratoryDrudgeWatcher`)
    pub used_graveyard: Vec<Seat>,
    /// controlled modified creature count as spell `(id, zcc)` was cast (`ControlledModifiedCreatureAsSpellCastWatcher`)
    pub modified_at_cast: Vec<(ObjId, u32, i32)>,
}

/// One damage event a `TurnWatch` keeps: the source as it was and its controller then, what was dealt damage (a
/// permanent with its zone-change count, or a player), how much, and whether it was combat damage
#[derive(Clone, Debug, PartialEq)]
pub struct DamageSeen {
    pub source: ObjId,
    pub source_zcc: u32,
    pub source_controller: Seat,
    pub to: Target,
    pub to_zcc: u32,
    pub amount: i32,
    pub combat: bool,
    pub to_creature: bool,
    /// damage to a permanent beyond what was lethal to it as it was dealt (`DamagedEvent.getExcess`: past its
    /// toughness less its damage, 1 from a deathtouch source, its loyalty or defense); 0 or less for none, and for
    /// a player
    pub excess: i32,
}

/// A permanent that left the battlefield (`ZoneChangeEvent` from it): the object (with its zone-change count as the
/// permanent it was), its controller and owner then, where it went, and its types and counters then
#[derive(Clone, Debug, PartialEq)]
pub struct LeftSeen {
    pub id: ObjId,
    pub zcc: u32,
    pub controller: Seat,
    pub owner: Seat,
    pub to: Zone,
    pub creature: bool,
    pub token: bool,
    pub subtypes: Vec<String>,
    /// it went to a graveyard (a dies event, `ZoneChangeEvent.isDiesEvent`)
    pub died: bool,
    /// the counters it had, by name
    pub counters: Vec<(String, i32)>,
    /// whether it was attacking as it left the battlefield (`TargetWasAttackingCondition`)
    pub attacking: bool,
    /// its toughness as it left the battlefield (`ColfenorTheLastYewTargetAdjuster`)
    pub toughness: i32,
}

impl Game {
    /// `DontCauseTriggerEffect` (`NUMBER_OF_TRIGGERS` replaced): `id` entering (or, `dying`, dying) doesn't cause the
    /// abilities of `sources` to trigger, of every one (Torpor Orb, Hushbringer) or of permanents of a filter (Elesh
    /// Norn, Mother of Machines). Cards in graveyards aren't permanents: only the filterless ones stop theirs
    /// (`filterTriggering` null).
    pub fn dont_cause_triggers(&self, id: ObjId, dying: bool, sources: &mut Vec<ObjId>) {
        for s in self.battlefield.iter() {
            let o = self.obj(*s);
            for a in &o.def.abilities {
                let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                for e in effects {
                    let EffectDef::DontCauseTriggerEffect { entering, or_dying, triggering } = e else { continue };
                    if dying && !*or_dying {
                        continue;
                    }
                    let matches = match entering {
                        None => self.has_type(id, CardType::Creature),
                        Some(f) => self.filter_matches(f, o.controller, Some(*s), id),
                    };
                    if !matches {
                        continue;
                    }
                    match triggering {
                        None => sources.clear(),
                        Some(f) => sources.retain(|t| {
                            !(self.obj(*t).zone == Zone::Battlefield || *t == id)
                                || !self.filter_matches(f, o.controller, Some(*s), *t)
                        }),
                    }
                }
            }
        }
    }

    /// a snow permanent (`SuperType.SNOW`): its mana pays snow symbols
    pub fn is_snow(&self, id: ObjId) -> bool {
        self.has_supertype(id, "SNOW")
    }

    pub fn has_supertype(&self, id: ObjId, s: &str) -> bool {
        thread_local! {
            static SUPERTYPE_BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        let o = self.obj(id);
        let mut has = o.def.supertypes.iter().any(|x| x == s)
            || (s == "LEGENDARY"
                && o.zone == Zone::Battlefield
                && o.ring_bearer
                && self.player(o.controller).tempted_count >= 1)
            || (o.zone == Zone::Battlefield && crate::rules::cards::has_supertype(self, id, s));
        if SUPERTYPE_BUSY.with(|b| b.get()) {
            return has;
        }
        SUPERTYPE_BUSY.with(|b| b.set(true));
        if s == "BASIC"
            && !has
            && ((o.zone == Zone::Battlefield
                && self.has_type(id, CardType::Land)
                && self.any_static(|g, src, e| {
                    matches!(e, EffectDef::LandsAndLibraryLandsBasicEffect) && g.obj(src).controller == o.controller
                }))
                || (o.zone == Zone::Library
                    && o.def.is(CardType::Land)
                    && self.any_static(|g, src, e| {
                        matches!(e, EffectDef::LandsAndLibraryLandsBasicEffect) && g.obj(src).controller == o.owner
                    })))
        {
            has = true;
        }
        if has && o.zone == Zone::Battlefield {
            let removed = self.any_static(|g, src, e| match e {
                EffectDef::RemoveSupertypeAllEffect { filter, supertype } if supertype == s => {
                    g.filter_matches(filter, g.obj(src).controller, Some(src), id)
                }
                EffectDef::RemoveSupertypeSourceIfTokenEffect { supertype } if supertype == s => src == id && o.token,
                _ => false,
            });
            if removed {
                has = false;
            }
        }
        if o.zone == Zone::Battlefield && !self.supertype_changes.is_empty() {
            for (tid, tz, st, add) in &self.supertype_changes {
                if *tid == id && *tz == o.zcc && st == s {
                    has = *add;
                }
            }
        }
        SUPERTYPE_BUSY.with(|b| b.set(false));
        has
    }

    pub fn new(seats: usize, seed_state: i64) -> Game {
        let mut rng = JavaRandom::new(0);
        rng.set_state(seed_state);
        Game {
            rng,
            starting_life: 20,
            pool_modes: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            turn: 0,
            step: None,
            active: None,
            priority: None,
            players: Arc::new(
                (0..seats).map(|_| Player { life: 20, start_of_turn_life: 20, ..Player::default() }).collect(),
            ),
            objs: Arc::new(Vec::new()),
            battlefield: Arc::new(Vec::new()),
            phased: Arc::new(Vec::new()),
            command: Arc::new(Vec::new()),
            exile: Arc::new(Vec::new()),
            stack: Arc::new(Vec::new()),
            boosts: Arc::new(Vec::new()),
            boosts_eoc: Vec::new(),
            grants_eoc: Vec::new(),
            grants_until_next_eot: Vec::new(),
            eoc_defs: Vec::new(),
            pending: Vec::new(),
            at_end_of_combat: Vec::new(),
            at_end_of_combat_post: Vec::new(),
            at_next_end_step: Vec::new(),
            at_your_next_end_step: Vec::new(),
            at_next_cleanup: Vec::new(),
            delayed_triggers: Vec::new(),
            damage_doubled_to: Vec::new(),
            when_dies: Vec::new(),
            when_dies_controlled: Vec::new(),
            when_dies_owned: Vec::new(),
            when_dies_card: Vec::new(),
            when_dies_perm: Vec::new(),
            when_dies_counter: Vec::new(),
            haunting: Vec::new(),
            next_spell_grants: Vec::new(),
            turn_spell_grants: Vec::new(),
            mana_paid_sources: Vec::new(),
            tap_on_lose_control: Vec::new(),
            unattach_on_lose_control: Vec::new(),
            delayed_leaves_sac: Vec::new(),
            choose_blockers_eot: None,
            choose_blockers_eoc: None,
            melee_delayed: Vec::new(),
            copy_until_next_turn: Vec::new(),
            epic_spells: Vec::new(),
            game_watch: Vec::new(),
            at_next_upkeep: Vec::new(),
            at_next_combat: Vec::new(),
            legend_rule_off_eot: Vec::new(),
            at_next_main: Vec::new(),
            counter_removed_batch: Vec::new(),
            rebound: Vec::new(),
            paradigm: Vec::new(),
            attacks_opponent: Vec::new(),
            next_creature_spell: Vec::new(),
            next_instant_sorcery: Vec::new(),
            enter_counters: Vec::new(),
            enter_counters_replacing: Vec::new(),
            unpaid: None,
            mana_paid: None,
            combat_groups: Vec::new(),
            revealed: Vec::new(),
            looked_at: Vec::new(),
            piles: Vec::new(),
            attach_clock: 0,
            eot_effects: Vec::new(),
            while_tapped_boosts: Vec::new(),
            while_tapped_grants: Vec::new(),
            cast_permit: None,
            card_statics: Vec::new(),
            static_amounts: Vec::new(),
            base_pt_until_eot: Vec::new(),
            base_pt_sets: Vec::new(),
            base_pt_sets_until_turn: Vec::new(),
            base_pt_sets_until_upkeep: Vec::new(),
            prevent_to_target: Vec::new(),
            eot_spell_reductions: Vec::new(),
            redirect_from_source: Vec::new(),
            activating_mana_abilities: Vec::new(),
            abilities_resolved: Vec::new(),
            step_start: false,
            loop_sources: Vec::new(),
            special_mana: false,
            paying_mana: false,
            searching: None,
            loop_stack: 0,
            loop_lives: None,
            loop_count: 0,
            loop_declined: 0,
            paying_for: std::cell::Cell::new(None),
            checking_activatable: std::cell::Cell::new(false),
            paying_ability: std::cell::Cell::new(false),
            picked_stack: std::cell::Cell::new(None),
            paying_index: std::cell::Cell::new(None),
            any_time: std::cell::Cell::new(false),
            foraging: std::cell::Cell::new(false),
            cumulative_upkeep: std::cell::Cell::new(false),
            snowblind_guard: std::cell::Cell::new(false),
            spent_tally: [0; 6],
            spent_treasure: 0,
            spent_desert: 0,
            spent_cave: 0,
            spent_artifact: 0,
            spent_creature: 0,
            spent_snow: 0,
            spent_snow_colors: [0; 5],
            nested_spent: [0; 6],
            no_prevention_turn: None,
            prevent_all_to: Vec::new(),
            prevent_combat_from: Vec::new(),
            prevent_all_from: Vec::new(),
            prevent_next_from_chosen: Vec::new(),
            prevent_next_from_chosen_to: Vec::new(),
            prevent_next_n_from_to: Vec::new(),
            prevent_all_from_to: Vec::new(),
            return_at_next_untap: Vec::new(),
            supertype_changes: Vec::new(),
            last_searched_into_play: Vec::new(),
            skip_turns: Vec::new(),
            skip_combat: Vec::new(),
            flash_eot: Vec::new(),
            enter_tapped_until_turn: Vec::new(),
            cant_attack_you_until_turn: Vec::new(),
            cant_attack_player_eoc: Vec::new(),
            cant_become_monarch_eot: Vec::new(),
            cant_attack_player_by_obj_eoc: Vec::new(),
            fatespinner_skip_eot: Vec::new(),
            meandering_return: Vec::new(),
            gideon_must_attack: Vec::new(),
            nahiri_cant_attack_pw: Vec::new(),
            adapt_ignore_counters_eot: Vec::new(),
            active_must_attack_eot: false,
            harsh_justice_eot: Vec::new(),
            aladdins_lamp_eot: Vec::new(),
            lucea_kane_eot: Vec::new(),
            gaze_of_pain_eot: Vec::new(),
            glyph_of_life_eot: Vec::new(),
            gather_specimens_eot: Vec::new(),
            false_dawn_add_eot: Vec::new(),
            false_dawn_spend_eot: Vec::new(),
            dynaheir_eot: Vec::new(),
            repeated_reverb_eot: Vec::new(),
            pending_combat_restrictions: Vec::new(),
            active_combat_restriction: None,
            marshland_bloodcaster_eot: Vec::new(),
            exile_cost_reduction_eot: Vec::new(),
            coffin_queen_links: Vec::new(),
            last_proliferated: Vec::new(),
            domri_riot_eot: Vec::new(),
            revel_in_silence_eot: Vec::new(),
            gollum_damaged_opponents: Vec::new(),
            feral_encounter_combat: Vec::new(),
            carpet_used_this_turn: Vec::new(),
            suncleanser_perms: Vec::new(),
            suncleanser_players: Vec::new(),
            pygmy_hippo_mana: Vec::new(),
            palace_jailer_exiles: Vec::new(),
            acidic_dagger_damage: Vec::new(),
            acidic_dagger_leave: Vec::new(),
            hope_of_ghirapur_cant_cast: Vec::new(),
            garland_control: Vec::new(),
            call_for_aid_cant_attack: Vec::new(),
            call_for_aid_cant_sac: Vec::new(),
            ride_avalanche_flash_eot: Vec::new(),
            ride_avalanche_counters_eot: Vec::new(),
            unattach_at_eoc: Vec::new(),
            sower_pairs: Vec::new(),
            sea_devils_eot: Vec::new(),
            elminster_reduction_eot: Vec::new(),
            vodalian_merfolk_eot: Vec::new(),
            linked_tokens: Vec::new(),
            panoptic_discount_eot: Vec::new(),
            noctis_returns: Vec::new(),
            arboria_acted_last_turn: Vec::new(),
            jace_cant_attack_eot: Vec::new(),
            ring_of_maruf_eot: Vec::new(),
            channel_eot: Vec::new(),
            araumi_encore_eot: Vec::new(),
            last_exiled_cost_mv: 0,
            zygon_copies: Vec::new(),
            whipgrass_tax_eot: Vec::new(),
            soul_sculptor: Vec::new(),
            aegis_copies: Vec::new(),
            aquamorph_pt: Vec::new(),
            optimus_convert_eot: Vec::new(),
            giant_oyster: Vec::new(),
            seraph_links: Vec::new(),
            ultima_blighted: Vec::new(),
            moraug_untap_combats: Vec::new(),
            cant_attack_block_while_controlled: Vec::new(),
            cost_increases_until_turn: Vec::new(),
            remove_counters_at_eot: Vec::new(),
            at_next_draw: Vec::new(),
            max_hand_mods: Vec::new(),
            no_lifegain_turn: None,
            attach_entering: None,
            flash_until_next_turn: Vec::new(),
            attack_taxes_until_your_next_turn: Vec::new(),
            player_abilities_until_next_turn: Vec::new(),
            color_overrides: Vec::new(),
            goaded: Vec::new(),
            goaded_until_source_leaves: Vec::new(),
            goaded_forever: Vec::new(),
            granted_unearth_eot: Vec::new(),
            nuka_nuke_traps: Vec::new(),
            granted_embalm_eot: Vec::new(),
            shroud_ignored_for: Vec::new(),
            cant_play_or_cast_named_until_turn: Vec::new(),
            delayed_mana_triggers: Vec::new(),
            cant_phase_out_until_next_upkeep: Vec::new(),
            conspired_granted: Vec::new(),
            reverse_turn_order: false,
            or_cost_chosen: Vec::new(),
            extra_upkeeps_after_step: Vec::new(),
            extra_upkeeps_after_phase: Vec::new(),
            sacrificed_by_source: Vec::new(),
            illusion_of_choice: None,
            harvest_mage_eot: Vec::new(),
            creating_embalm_token: false,
            ignored_sources_eot: Vec::new(),
            last_untapped_cost: None,
            library_to_gy_this_turn: Vec::new(),
            exiled_until_leaves_hand: Vec::new(),
            zevlor_delayed_eot: Vec::new(),
            dual_nature_tokens: Vec::new(),
            chiss_goria_cast_used: Vec::new(),
            bending_this_turn: Vec::new(),
            guardian_angel_cleanup: false,
            camouflage_eot: false,
            choose_attackers_eot: None,
            chorus_extra_counters: Vec::new(),
            coram_used_land: Vec::new(),
            coram_used_spell: Vec::new(),
            cyclopean_tomb_upkeeps: Vec::new(),
            apex_free_cast_eot: Vec::new(),
            grell_grants_eot: Vec::new(),
            leonin_paid_eot: Vec::new(),
            krovikan_died: Vec::new(),
            kaya_exiled_creatures: Vec::new(),
            martyrdom_redirects: Vec::new(),
            quicksilver_grants_eot: Vec::new(),
            savage_summoning_eot: Vec::new(),
            sen_triplets_eot: Vec::new(),
            share_spoils_used: Vec::new(),
            takklemaggot_curse: Vec::new(),
            tawnos_coffins: Vec::new(),
            xanathar_eot: Vec::new(),
            hellkite_last_attacked: Vec::new(),
            names_chosen: Vec::new(),
            resolving: None,
            resolving_item: None,
            checking_item: None,
            moding: None,
            entering_from_hand: None,
            entering_obj: None,
            exile_by_creation: false,
            creature_died: false,
            creatures_died: 0,
            void_this_turn: false,
            owed_choices: Vec::new(),
            asking_defender: false,
            targeting_optional_trigger: false,
            targeting_trigger: false,
            picking_alike: false,
            alike_runs: false,
            targeting_single: false,
            yes_no_buttons: None,
            yes_no_second_message: None,
            crewing: None,
            card_prompt: None,
            mode_prompt: None,
            target_progress: None,
            owed_meld_orders: Vec::new(),
            owed_replacement_choices: Default::default(),
            trigger_cause: None,
            current_attacker: None,
            damage_applied: None,
            redirected_life: Vec::new(),
            exile_uncast_turn: None,
            entering_attach: None,
            enters_as: None,
            extra_turns: Vec::new(),
            graveyard_statics: Vec::new(),
            extra_turn_lose: Vec::new(),
            current_turn_lose: None,
            extra_turn_mods: Vec::new(),
            active_extra_turn_mods: Vec::new(),
            extra_turns_after: None,
            control_next_turn: Vec::new(),
            controlled_by: Vec::new(),
            at_first_upkeep: Vec::new(),
            chancellor_annex: Vec::new(),
            grants: Arc::new(Vec::new()),
            effect_mana: Arc::new(Vec::new()),
            eot_conditional_mana: Vec::new(),
            lost_until_eot: Vec::new(),
            lost_until_turn_of: Vec::new(),
            lost_while_on_bf: Vec::new(),
            blocks_if_able_eot: Vec::new(),
            animated_until_turn_of: Vec::new(),
            animated_until_source_leaves: Vec::new(),
            damaged_players_ever: Vec::new(),
            must_block_from: Vec::new(),
            log: None,
            events: None,
            exile_if_dies: Vec::new(),
            exile_if_graveyard: Vec::new(),
            attack_taps: Vec::new(),
            control_changes: Vec::new(),
            damaged_by_source: Vec::new(),
            targeted_this_turn: Vec::new(),
            combat_damaged_players: Vec::new(),
            damaged_players: Vec::new(),
            combat_damage_sources: Vec::new(),
            attacked_this_turn: Vec::new(),
            attacked_last_turn: Vec::new(),
            p1p1_put_this_turn: Vec::new(),
            discarded_this_turn: Vec::new(),
            milled_this_turn: Vec::new(),
            regen_reflexives: Vec::new(),
            all_basics_until_eot: Vec::new(),
            subtypes_until_eot: Vec::new(),
            creature_types_until_eot: Vec::new(),
            subtypes_while_there: Vec::new(),
            skip_next_untap: Vec::new(),
            skip_untap_steps: Vec::new(),
            dont_untap_while: Vec::new(),
            dont_untap_while_bf: Vec::new(),
            extra_blocks: Vec::new(),
            requirements: Vec::new(),
            extra_phases: Vec::new(),
            resume_step: None,
            combat_phase_done: false,
            extra_end_step_done: false,
            dont_untap_next: Vec::new(),
            attacks_if_able_next: Vec::new(),
            triggered_this_turn: Vec::new(),
            triggered_this_game: Vec::new(),
            career_fired: Vec::new(),
            targeted_later: None,
            sac_insert: None,
            entering_tapped: false,
            entering_together: Vec::new(),
            any_color_made: None,
            combat_keywords: Vec::new(),
            activated_this_turn: Vec::new(),
            lookback: Vec::new(),
            simultaneous_from: None,
            short_lki: Vec::new(),
            printings: Arc::new(Vec::new()),
            etchings_left: Vec::new(),
            exiled_until_leaves: Vec::new(),
            token_made: None,
            earthbent: Vec::new(),
            exiled_for_source: Vec::new(),
            returning: Vec::new(),
            day: None,
            monarch: None,
            monarch_at_turn_start: None,
            initiative: None,
            no_combat_damage: Vec::new(),
            damaged_batch: Vec::new(),
            player_damage_batch: Vec::new(),
            source_damage_batch: Vec::new(),
            source_creature_damage_batch: Vec::new(),
            mana_batch: 0,
            noncombat_fired: Vec::new(),
            batch_pending: Vec::new(),
            end_turn: false,
            exiled_batch: false,
            left_graveyard: Vec::new(),
            discarded: Vec::new(),
            life_batch: Vec::new(),
            resolving_controller: None,
            chosen_before: Vec::new(),
            choosing_player: false,
            choosing_aura_attach: false,
            land_becomes: Vec::new(),
            exile_mana_grants: Vec::new(),
            return_to_hand: Vec::new(),
            first_strike_step: false,
            first_strikers: Vec::new(),
            over: false,
            attack_option: MultiplayerAttackOption::Left,
            commander_rules: CommanderRules::default(),
            ends_when_humans_out: false,
            human_seats: Vec::new(),
            ally_teams: Vec::new(),
            horde_turns: 0,
            archenemy_index: 0,
            active_scheme: None,
            hand_action: None,
            watched_hands: Vec::new(),
            watch: TurnWatch::default(),
        }
    }

    pub fn seats(&self) -> usize {
        self.players.len()
    }

    /// Every permanent, the phased-out ones too, in Java's battlefield order (`Battlefield.getAllPermanents`, the
    /// order they entered): what the fingerprint, the decision log's `B` refs and the views list
    pub fn all_permanents(&self) -> Vec<ObjId> {
        let mut all = self.battlefield.to_vec();
        if !self.phased.is_empty() {
            all.extend(self.phased.iter().copied());
            all.sort_by_key(|id| (self.obj(*id).entered_at, id.0));
        }
        all
    }

    /// 702.26: a permanent phases out, and what's attached to it phases out indirectly (`PermanentImpl.phaseOut`);
    /// it leaves combat. False: it was already phased out (or isn't on the battlefield).
    pub fn phase_out(&mut self, id: ObjId, indirect: bool) -> bool {
        if self.obj(id).zone != Zone::Battlefield || self.obj(id).phased_out {
            return false;
        }
        let attached: Vec<ObjId> = self.attachments(id).collect();
        for a in attached {
            self.phase_out(a, true);
        }
        Arc::make_mut(&mut self.battlefield).retain(|x| *x != id);
        Arc::make_mut(&mut self.phased).push(id);
        let o = self.obj_mut(id);
        o.phased_out = true;
        o.phased_indirect = indirect;
        true
    }

    /// A phased-out permanent phases in, and what phased out indirectly with it (`PermanentImpl.phaseIn`)
    pub fn phase_in(&mut self, id: ObjId) {
        if !self.obj(id).phased_out {
            return;
        }
        Arc::make_mut(&mut self.phased).retain(|x| *x != id);
        let key = (self.obj(id).entered_at, id.0);
        let at = self
            .battlefield
            .iter()
            .position(|b| (self.obj(*b).entered_at, b.0) > key)
            .unwrap_or(self.battlefield.len());
        Arc::make_mut(&mut self.battlefield).insert(at, id);
        let o = self.obj_mut(id);
        o.phased_out = false;
        o.phased_indirect = false;
        let attached: Vec<ObjId> = self
            .phased
            .iter()
            .copied()
            .filter(|a| self.obj(*a).phased_indirect && self.obj(*a).attached_to.is_some_and(|(t, _)| t == id))
            .collect();
        let sources = self.trigger_sources();
        let fired = self.triggers(sources, |g, src, you, t| match t {
            Trigger::SourcePhaseIn => src == id,
            Trigger::PhaseInAll { filter } => g.filter_matches(filter, you, Some(src), id),
            _ => false,
        });
        // `PermanentImpl.phaseIn` queues `PHASED_IN` via `addSimultaneousEvent`, so it fires after `UPKEEP_STEP_PRE`.
        self.batch_pending.extend(fired);
        for a in attached {
            self.phase_in(a);
        }
    }

    pub fn obj(&self, id: ObjId) -> &Obj {
        &self.objs[id.0 as usize]
    }

    /// The object's current name after continuous text-changing effects
    pub fn name(&self, id: ObjId) -> String {
        crate::rules::cards::set_name(self, id).unwrap_or_else(|| self.obj(id).name().to_string())
    }

    pub fn obj_mut(&mut self, id: ObjId) -> &mut Obj {
        Arc::make_mut(&mut Arc::make_mut(&mut self.objs)[id.0 as usize])
    }

    pub fn player(&self, seat: Seat) -> &Player {
        &self.players[seat]
    }

    pub fn player_mut(&mut self, seat: Seat) -> &mut Player {
        &mut Arc::make_mut(&mut self.players)[seat]
    }

    pub fn is_ally(&self, a: Seat, b: Seat) -> bool {
        a == b || (self.ally_teams.get(a).is_some() && self.ally_teams.get(a) == self.ally_teams.get(b))
    }

    /// Living seats in seat order
    pub fn living_seats(&self) -> Vec<Seat> {
        (0..self.seats()).filter(|s| !self.player(*s).lost).collect()
    }

    /// Next living seat in turn order after `after` (wraps around; falls back to `(after + 1) % seats`)
    pub fn next_living_seat(&self, after: Seat) -> Seat {
        let n = self.seats();
        if n == 0 {
            return 0;
        }
        for offset in 1..=n {
            let s = if self.reverse_turn_order { (after + n - (offset % n)) % n } else { (after + offset) % n };
            if !self.player(s).lost {
                return s;
            }
        }
        if self.reverse_turn_order {
            (after + n - 1) % n
        } else {
            (after + 1) % n
        }
    }

    /// All living opponents of `seat` in turn order starting after `seat`
    pub fn opponents_of(&self, seat: Seat) -> Vec<Seat> {
        let n = self.seats();
        let mut out = Vec::new();
        for offset in 1..n {
            let s = (seat + offset) % n;
            if !self.player(s).lost && !self.is_ally(seat, s) {
                out.push(s);
            }
        }
        out
    }

    /// Completed Horde turns the defending player has survived (counts only Horde turns, not total turns).
    pub fn horde_turns_survived(&self, horde_seat: Seat) -> u32 {
        let started = self.horde_turns.max(0) as u32;
        if self.active == Some(horde_seat) {
            started.saturating_sub(1)
        } else {
            started
        }
    }

    /// Opponents `seat` may attack under `self.attack_option`
    pub fn attackable_opponents(&self, seat: Seat) -> Vec<Seat> {
        let opps = self.opponents_of(seat);
        if opps.len() <= 1 {
            return opps;
        }
        for &src in self.battlefield.iter() {
            let o = self.obj(src);
            if o.def.abilities.iter().any(|a| {
                matches!(a, AbilityDef::SimpleStaticAbility { effects, .. }
                    if effects.iter().any(|e| matches!(e, EffectDef::PlayerCanOnlyAttackInDirectionRestrictionEffect)))
            }) {
                if let Some(mode) = o.marks.iter().find_map(|m| m.strip_prefix("mode:")) {
                    if mode.eq_ignore_ascii_case("Left") {
                        return vec![opps[0]];
                    }
                    if mode.eq_ignore_ascii_case("Right") {
                        return vec![*opps.last().unwrap()];
                    }
                }
            }
        }
        match self.attack_option {
            MultiplayerAttackOption::Multiple => opps,
            MultiplayerAttackOption::Left => vec![opps[0]],
            MultiplayerAttackOption::Right => vec![*opps.last().unwrap()],
        }
    }

    pub fn opponent(&self, seat: Seat) -> Seat {
        if self.seats() <= 2 {
            return (seat + 1) % self.seats();
        }
        self.opponents_of(seat).first().copied().unwrap_or((seat + 1) % self.seats())
    }

    /// Computes the WUBRG color identity of a card (CR 903.4)
    pub fn card_color_identity(def: &CardDef) -> [bool; 5] {
        fn color_bit(tok: &str) -> Option<usize> {
            match tok {
                "W" => Some(0),
                "U" => Some(1),
                "B" => Some(2),
                "R" => Some(3),
                "G" => Some(4),
                _ => None,
            }
        }
        fn collect_mc(mc: &crate::card::ManaCost, ci: &mut [bool; 5]) {
            for k in 0..5 {
                if mc.colored[k] > 0 || mc.phyrexian[k] > 0 {
                    ci[k] = true;
                }
            }
            for &(a, b) in &mc.hybrid {
                if a < 5 {
                    ci[a] = true;
                }
                if b < 5 {
                    ci[b] = true;
                }
            }
            for &c in &mc.mono {
                if c < 5 {
                    ci[c] = true;
                }
            }
            for &c in &mc.colorless_hybrid {
                if c < 5 {
                    ci[c] = true;
                }
            }
        }
        /// Strips reminder text (`<i>(...)</i>` and `(...)`) so keywords like extort (`{W/B}`) do not add identity.
        fn collect_rule_symbols(rule: &str, ci: &mut [bool; 5]) {
            let mut depth = 0usize;
            let mut buf = String::new();
            let mut in_brace = false;
            for ch in rule.chars() {
                match ch {
                    '(' => {
                        depth += 1;
                        in_brace = false;
                        buf.clear();
                    }
                    ')' => {
                        depth = depth.saturating_sub(1);
                    }
                    '{' if depth == 0 => {
                        in_brace = true;
                        buf.clear();
                    }
                    '}' if depth == 0 && in_brace => {
                        in_brace = false;
                        for part in buf.split('/') {
                            if let Some(idx) = color_bit(part.trim()) {
                                ci[idx] = true;
                            }
                        }
                        buf.clear();
                    }
                    _ if depth == 0 && in_brace => buf.push(ch),
                    _ => {}
                }
            }
        }
        fn collect_effects(effects: &[crate::card::EffectDef], ci: &mut [bool; 5]) {
            for e in effects {
                if let crate::card::EffectDef::BasicManaEffect { colored, .. } = e {
                    for k in 0..5 {
                        if colored[k] > 0 {
                            ci[k] = true;
                        }
                    }
                }
            }
        }
        fn collect(def: &CardDef, ci: &mut [bool; 5]) {
            for c in &def.colors {
                ci[c.index()] = true;
            }
            for sub in &def.subtypes {
                match sub.as_str() {
                    "Plains" => ci[0] = true,
                    "Island" => ci[1] = true,
                    "Swamp" => ci[2] = true,
                    "Mountain" => ci[3] = true,
                    "Forest" => ci[4] = true,
                    _ => {}
                }
            }
            collect_mc(&def.cost, ci);
            collect_effects(&def.spell.effects, ci);
            for a in &def.abilities {
                if let Some(m) = a.mana() {
                    if !matches!(
                        a,
                        AbilityDef::AnyColorManaAbility { .. }
                            | AbilityDef::GraveyardAnyColorManaAbility { .. }
                            | AbilityDef::ExhaustManaAbility {
                                make: crate::card::ManaMake::AnyOneColor { .. } | crate::card::ManaMake::TwoDifferent,
                                ..
                            }
                            | AbilityDef::ActivateIfConditionAnyColorManaAbility { .. }
                            | AbilityDef::NykthosShrineToNyxManaAbility { .. }
                            | AbilityDef::CommanderColorIdentityManaAbility { .. }
                            | AbilityDef::AnyColorPermanentTypesManaAbility { .. }
                            | AbilityDef::AnyColorLandsProduceManaAbility { .. }
                            | AbilityDef::AddEachControlledColorManaAbility { .. }
                            | AbilityDef::CardManaAbility { .. }
                            | AbilityDef::ManaAbility {
                                make: crate::card::ManaMake::AnyOneColor { .. } | crate::card::ManaMake::TwoDifferent,
                                ..
                            }
                            | AbilityDef::ConditionalManaAbility { color: None, mana: None, .. }
                    ) {
                        for k in 0..5 {
                            if m.colored[k] > 0 {
                                ci[k] = true;
                            }
                        }
                    }
                }
                if let Some(rule) = a.rule_text() {
                    collect_rule_symbols(rule, ci);
                }
                collect_effects(a.all_effects(), ci);
                for cost in a.all_costs().iter().chain(a.mana_costs()) {
                    if let crate::card::CostDef::ManaCost { cost: text } = cost {
                        if let Ok(mc) = crate::card::ManaCost::parse(text) {
                            collect_mc(&mc, ci);
                        }
                    }
                }
                if let Some(mc_text) = a.mana_ability_mana_cost() {
                    if let Ok(mc) = crate::card::ManaCost::parse(mc_text) {
                        collect_mc(&mc, ci);
                    }
                }
                if let Some((_, _, _, costs, _)) = a.activated() {
                    for cost in costs {
                        if let crate::card::CostDef::ManaCost { cost: text } = cost {
                            if let Ok(mc) = crate::card::ManaCost::parse(text) {
                                collect_mc(&mc, ci);
                            }
                        }
                    }
                }
            }
            if let Some(back) = &def.back {
                collect(back, ci);
            }
            if let Some(tb) = &def.transform_back {
                collect(tb, ci);
            }
            if let Some(adv) = &def.adventure {
                collect(adv, ci);
            }
            if let Some(prep) = &def.prepare {
                collect(prep, ci);
            }
            for half in &def.room {
                collect(half, ci);
            }
        }
        let mut ci = [false; 5];
        collect(def, &mut ci);
        ci
    }

    /// Registers an object in `Zone::Command` as a commander (or Oathbreaker signature spell) for `seat`
    pub fn register_commander(&mut self, seat: Seat, id: ObjId, is_signature_spell: bool) {
        let ci = Self::card_color_identity(&self.obj(id).def);
        {
            let o = self.obj_mut(id);
            o.is_commander = true;
            o.is_signature_spell = is_signature_spell;
            o.zone = Zone::Command;
            o.controller = seat;
            o.owner = seat;
        }
        if !self.command.contains(&id) {
            Arc::make_mut(&mut self.command).push(id);
        }
        let p = self.player_mut(seat);
        if !p.commanders.contains(&id) {
            p.commanders.push(id);
        }
        for k in 0..5 {
            p.color_identity[k] |= ci[k];
        }
    }

    /// Additional generic mana cost (`+{2}` per prior cast from the command zone, CR 903.8)
    pub fn commander_tax(&self, seat: Seat, id: ObjId) -> u32 {
        let casts = self.player(seat).commander_casts.iter().find(|(c, _)| *c == id).map_or(0, |(_, n)| *n);
        casts * 2
    }

    /// Increments the command-zone cast counter for `id`
    pub fn record_commander_cast(&mut self, seat: Seat, id: ObjId) {
        let p = self.player_mut(seat);
        match p.commander_casts.iter_mut().find(|(c, _)| *c == id) {
            Some((_, n)) => *n += 1,
            None => p.commander_casts.push((id, 1)),
        }
    }

    /// Records combat damage dealt by `commander` to `victim` and returns the new cumulative total
    pub fn record_commander_damage(&mut self, victim: Seat, commander: ObjId, amount: i32) -> i32 {
        if amount <= 0 {
            return 0;
        }
        let p = self.player_mut(victim);
        match p.commander_damage.iter_mut().find(|(c, _)| *c == commander) {
            Some((_, total)) => {
                *total += amount;
                *total
            }
            None => {
                p.commander_damage.push((commander, amount));
                amount
            }
        }
    }

    /// Who makes the seat's decisions: the player controlling its turn (Emrakul, the Promised End), else itself
    pub fn turn_controller(&self, seat: Seat) -> Seat {
        self.controlled_by.iter().find(|(p, _)| *p == seat).map_or(seat, |(_, c)| *c)
    }

    /// Creates a card owned by `owner` in `zone`, without putting it in that zone's list.
    pub fn create_obj(&mut self, def: Arc<CardDef>, owner: Seat, zone: Zone) -> ObjId {
        let id = ObjId(self.objs.len() as u32);
        Arc::make_mut(&mut self.objs).push(Arc::new(Obj {
            id,
            zcc: 0,
            def,
            owner,
            controller: owner,
            zone,
            adventure_zone: zone,
            room: None,
            harmonize_tap: None,
            tapped: false,
            damage: 0,
            transform_count: 0,
            devoured: 0,
            devoured_subtypes: Vec::new(),
            emerged_toughness: None,
            played_as_land: false,
            convoked: Vec::new(),
            counters: Vec::new(),
            lki_counters: Vec::new(),
            lki_controller: None,
            lki_keywords: Vec::new(),
            lki_attached_to: None,
            lki_attached_to_player: None,
            lki_attachments: Vec::new(),
            lki_def: None,
            face_down: false,
            face_down_as: None,
            face_up: None,
            attacking: None,
            attacking_pw: None,
            protector: None,
            loyalty_used: 0,
            kicked: false,
            kicked_costs: Vec::new(),
            kicked_discard_mv: 0,
            jade_orb_hexproof: false,
            domri_riot: false,
            colorless_as_any_color: false,
            gandalf_suspend: false,
            mavinda_cast: false,
            goliath_dream: false,
            galea_attach: false,
            cast: false,
            cast_lki: false,
            suspected_lki: false,
            entered_from: None,
            toughness_lki: None,
            power_lki: None,
            p1p1_added: false,
            flashback_turn: None,
            flashback_free: false,
            harmonize_turn: None,
            solved: false,
            until_end_of_turn_def: None,
            lost_all: 0,
            lost_all_at: 0,
            becomes_base: None,
            licid_aura: None,
            becomes_auras: Vec::new(),
            becomes_over_eot: false,
            land_type_base: None,
            granted_attachments: Vec::new(),
            chosen_type: None,
            banded_cards: Vec::new(),
            chosen_player: None,
            secret_opponent: None,
            info: Vec::new(),
            chosen_name: None,
            chosen_color: None,
            prepared_copy: None,
            prepared_for: None,
            exiled_with: None,
            last_exiled_with: None,
            transformed_in_place: false,
            flipped: false,
            paired_with: None,
            ring_bearer: false,
            squad_count: 0,
            doors: [false; 2],
            room_cast: None,
            fused_cast: false,
            foretold_turn: None,
            plotted_turn: None,
            suspended: false,
            cast_from: None,
            uncounterable: false,
            printed_def: None,
            pre_guildpact: None,
            guildpact_order: Vec::new(),
            copied_def: None,
            eot_copy: None,
            cast_x: 0,
            countered_spell_lki: None,
            attached_to: None,
            attached_to_player: None,
            adventurer: None,
            front: None,
            flashback: false,
            escaped: false,
            ninjutsu_defender: None,
            ninjutsu_pw: None,
            sneak_defender: None,
            chosen: None,
            class_level: 1,
            lki_class_level: 1,
            exerted: false,
            powered_up: 0,
            marks: Vec::new(),
            tribute: None,
            creature_types: None,
            base_pt: None,
            base_pt_at: 0,
            entered_at: 0,
            regen_shields: 0,
            exile_instead_of_dying: false,
            unearthed: false,
            damaged_by: (0, 0),
            lost_abilities: None,
            may_play: None,
            may_play_end_step: false,
            may_play_while: None,
            may_play_if: None,
            any_mana: false,
            play_free: false,
            exiled_face_down: false,
            cast_only: false,
            play_tax: 0,
            play_cost: None,
            play_tapped: false,
            pay_tax: 0,
            warped: false,
            evoked: false,
            prowled: false,
            phyrexian_paid: 0,
            alternative_paid: false,
            impending: false,
            dashed: false,
            spent_colors: [0; 5],
            blitzed: false,
            offspring: false,
            gift_promised: false,
            warp_from: None,
            mana_spent: 0,
            treasure_spent: 0,
            desert_spent: 0,
            cave_spent: 0,
            artifact_spent: 0,
            creature_spent: 0,
            cast_greatest_power: 0,
            web_slung_mv: 0,
            enter_p1p1: 0,
            linked_player: None,
            jeweled_mana: None,
            noted_types: Vec::new(),
            extra_loyalty_turn: None,
            sacrificed_toughness: 0,
            snow_spent: 0,
            snow_spent_colors: [0; 5],
            entered_turn: 0,
            targeted: (0, 0, 0),
            on_adventure: false,
            attached_at: 0,
            attached_key: 0,
            blocking: Vec::new(),
            blocks: 0,
            blocked: false,
            blocked_by: Vec::new(),
            sick: false,
            token_image: None,
            deathtouched: false,
            token: false,
            card_emblem: false,
            mode_banner: false,
            trigger_order: id.0 as u64,
            trigger_order_recorded: false,
            class_gained: Vec::new(),
            phased_out: false,
            phased_indirect: false,
            melded: Vec::new(),
            merged: Vec::new(),
            merged_top: None,
            merge_base: None,
            delved_cards: Vec::new(),
            echo_paid: None,
            suspended_haste: false,
            is_commander: false,
            is_signature_spell: false,
            commander_zone_pending: None,
            embalmed_token: false,
            chosen_basic_land_pair: None,
            play_any_color: false,
            exile_on_resolve_to: None,
            serra_paragon_played: false,
            eighth_doctor_played: false,
            chiss_goria_affinity: None,
            prowl_exiled_by: None,
            jester_last_names: Vec::new(),
            ob_nixilis_starting_loyalty: None,
            celestial_reunion_type: None,
            apex_chosen_type: None,
            ice_cauldron_mana: None,
            ice_cauldron_castable: None,
            krovikan_owner: None,
            opp_agent_playable: None,
            shared_fate_for: None,
            uvilda_hone_owner: None,
            uvilda_cast_discount: false,
        }));
        id
    }

    /// Whether `id` passes `filter`, as seen from `source` (whose controller is "you"; for targets, the chooser is
    /// passed as `you`). Works for objects in any zone: a spell's or a card's characteristics are its card's.
    pub fn filter_matches(&self, filter: &Filter, you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
        filter.0.iter().all(|p| self.pred_holds(p, you, source, id))
    }

    fn pred_holds(&self, p: &Pred, you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
        let o = self.obj(id);
        match p {
            Pred::Type { t } => self.has_type(id, *t),
            Pred::Subtype { s } => self.has_subtype(id, s),
            Pred::Supertype { s } => self.has_supertype(id, s),
            Pred::Color { c } => self.colors(id).contains(c),
            // a spell is controlled by who cast it, not its card's owner (an opponent's card cast with Psychic
            // Intrusion)
            Pred::Controller { who } => {
                let c = match o.zone {
                    Zone::Stack => self
                        .stack
                        .iter()
                        .find(|i| i.card == id && i.ability.is_none())
                        .map_or(o.controller, |i| i.controller),
                    _ => o.controller,
                };
                if who == "enchanted" {
                    source.and_then(|s| self.attached_player(s)) == Some(c)
                } else if who == "active" {
                    self.active == Some(c)
                } else if who == "damaged_player" {
                    self.checking_item.as_ref().or(self.resolving_item.as_ref()).and_then(|i| i.damaged_player)
                        == Some(c)
                } else {
                    (c == you) == (who == "you")
                }
            }
            Pred::Owner { who } => {
                if who == "enchanted" {
                    source.and_then(|s| self.attached_player(s)) == Some(o.owner)
                } else if who == "damaged_player" {
                    self.checking_item.as_ref().or(self.resolving_item.as_ref()).and_then(|i| i.damaged_player)
                        == Some(o.owner)
                } else {
                    (o.owner == you) == (who == "you")
                }
            }
            Pred::Another => Some(id) != source,
            Pred::ControlledByFirstTarget => match self.chosen_before.first() {
                Some(Target::Player(p)) => o.controller == *p,
                Some(Target::Obj(x)) => o.controller == self.obj(*x).controller && id != *x,
                _ => true,
            },
            Pred::Multicolored => self.colors(id).len() > 1,
            Pred::Colorless => self.colors(id).is_empty(),
            Pred::NoManaSpent => self.obj(id).mana_spent == 0,
            Pred::KickedSpell => self.stack.iter().any(|i| i.card == id && i.ability.is_none() && i.kicked),
            Pred::Commander => self.obj(id).is_commander,
            Pred::ChosenCardType => source
                .and_then(|s| self.obj(s).chosen_type.as_deref())
                .is_some_and(|ct| o.def.types.iter().any(|t| format!("{t:?}").eq_ignore_ascii_case(ct))),
            Pred::Paired { v } => self.obj(id).paired_with.is_some() == *v,
            Pred::RingBearer => self.obj(id).ring_bearer,
            Pred::TargetsPermanent { filter } => self.stack.iter().any(|i| {
                i.card == id
                    && i.targets.iter().flatten().any(|t| match t {
                        // `getPermanentOrLKIBattlefield`: a target that left the battlefield since (Fugitive Droid
                        // sacrificed to counter the spell that targets it) as it was; the stack hasn't emptied since
                        // it was targeted, so Java still has its last known information
                        Target::Obj(x) => {
                            let o = self.obj(*x);
                            (o.zone == Zone::Battlefield
                                || self.watch.left_battlefield.iter().any(|l| l.id == *x && l.zcc + 1 == o.zcc))
                                && self.filter_matches(filter, you, source, *x)
                        }
                        _ => false,
                    })
            }),
            Pred::StackObject { .. } | Pred::NumberOfTargets { .. } => {
                self.stack.iter().rev().find(|i| i.card == id).is_some_and(|i| self.stack_pred_holds(p, you, source, i))
            }
            Pred::SingleTargetPermanent { filter } => self.stack.iter().any(|i| {
                let mut all = i.targets.iter().flatten();
                i.card == id
                    && i.ability.is_none()
                    && match all.next() {
                        Some(Target::Obj(x)) => {
                            all.all(|t| *t == Target::Obj(*x))
                                && self.obj(*x).zone == Zone::Battlefield
                                && self.filter_matches(filter, you, source, *x)
                        }
                        _ => false,
                    }
            }),
            Pred::ManaCostIn { costs } => costs.iter().any(|c| *c == o.def.cost.text),
            Pred::GreatestPowerControlled => {
                let controller = o.controller;
                let power = self.power_toughness(id).0;
                self.battlefield
                    .iter()
                    .filter(|p| self.obj(**p).controller == controller && self.has_type(**p, CardType::Creature))
                    .all(|p| self.power_toughness(*p).0 <= power)
            }
            Pred::ManaValueAtMostSourcePower => {
                source.is_some_and(|src| {
                    // a dies trigger's source (Gurgling Anointer): its power as it last was on the battlefield
                    let s = self.obj(src);
                    let power = match s.power_lki {
                        Some(p) if s.zone != Zone::Battlefield => p,
                        _ => self.power_toughness(src).0,
                    };
                    o.def.mana_value() as i32 <= power
                })
            }
            Pred::ManaValueEqualSourceCounters { counter, cmp } => source.is_some_and(|src| {
                let s = self.obj(src);
                let n = if s.zone == Zone::Battlefield {
                    s.counter(counter)
                } else {
                    s.lki_counters.iter().filter(|(k, _)| k == counter).map(|(_, n)| *n).sum()
                };
                cmp.unwrap_or(crate::card::Cmp::EqualTo).holds(o.def.mana_value() as i32, n)
            }),
            Pred::ConvokedSource => source.is_some_and(|src| self.obj(src).convoked.contains(&id)),
            Pred::TargetsPlayer => self
                .stack
                .iter()
                .find(|s| s.card == id && s.ability.is_none() && s.delayed.is_none())
                .is_some_and(|s| s.targets.iter().flatten().any(|t| matches!(t, Target::Player(_)))),
            Pred::TargetsOnlyOnePlayer => {
                self.stack.iter().find(|s| s.card == id && s.ability.is_none() && s.delayed.is_none()).is_some_and(
                    |s| {
                        let mut it = s.targets.iter().flatten();
                        matches!(it.next(), Some(Target::Player(_))) && it.next().is_none()
                    },
                )
            }
            Pred::AttackingYouOrPlaneswalker => {
                o.attacking == Some(you)
                    || o.attacking_pw.is_some_and(|(pw, z)| {
                        self.obj(pw).zone == Zone::Battlefield
                            && self.obj(pw).zcc == z
                            && self.obj(pw).controller == you
                    })
            }
            Pred::AttackingYou => o.attacking == Some(you),
            Pred::AuraAttached => self
                .battlefield
                .iter()
                .any(|a| Some(*a) != source && self.attached(*a) == Some(id) && self.has_subtype(*a, "Aura")),
            Pred::ChosenName => {
                source.and_then(|src| self.obj(src).chosen_name.as_ref()).is_some_and(|n| *n == self.obj(id).def.name)
            }
            Pred::Adventure => self.obj(id).def.adventure.is_some() || self.obj(id).adventurer.is_some(),
            Pred::DefendingPlayerControlsSourceAttacking => {
                source.is_some_and(|s| self.obj(s).attacking == Some(self.obj(id).controller))
            }
            Pred::Mv { cmp, n } => cmp.holds(o.def.mana_value() as i32, *n),
            Pred::MvAtMostDynamic { of } => o.def.mana_value() as i32 <= self.value(of, you, source.unwrap_or(id), 0),
            Pred::Suspended => o.zone == Zone::Exile && o.suspended,
            Pred::Power { cmp, n } => cmp.holds(self.power_toughness(id).0, *n),
            Pred::TotalPowerToughness { n } => {
                let (p, t) = self.power_toughness(id);
                p + t <= *n
            }
            Pred::Toughness { cmp, n } => cmp.holds(self.power_toughness(id).1, *n),
            Pred::Tapped { v } => o.tapped == *v,
            Pred::SharesColorWithSource => source.is_some_and(|s| {
                let sc = self.colors(s);
                let oc = self.colors(id);
                oc.iter().any(|c| sc.contains(c))
            }),
            // a target adjuster: not applied while checking what's playable (the spell not yet cast)
            Pred::ManaValueX { cmp, resolving: true, .. } => match &self.resolving_item {
                Some(i) => cmp.holds(o.def.mana_value() as i32, i.x),
                None => true,
            },
            Pred::ManaValueX { cmp, ability, .. } => {
                // the spell's X (or with `ability`, any of its abilities'); a permanent's activated ability's
                // (Sorin, Vengeful Bloodlord's -X) when no spell of it is on the stack
                let on_stack = |spell: bool| {
                    source
                        .and_then(|s| self.stack.iter().rev().find(|i| i.card == s && (!spell || i.ability.is_none())))
                };
                match on_stack(!*ability)
                    .or_else(|| source.filter(|s| self.obj(*s).zone == Zone::Battlefield).and_then(|_| on_stack(false)))
                {
                    Some(i) => cmp.holds(o.def.mana_value() as i32, i.x),
                    None => true,
                }
            }
            Pred::AnotherTarget => !self.chosen_before.contains(&Target::Obj(id)),
            Pred::ManaValueUnlikeChosen => {
                let mv = o.def.mana_value();
                !self.chosen_before.iter().any(|t| matches!(t, Target::Obj(c) if self.obj(*c).def.mana_value() == mv))
            }
            Pred::SameManaValueAsFirstTarget => match self.chosen_before.first() {
                Some(Target::Obj(c)) => self.obj(*c).def.mana_value() == o.def.mana_value(),
                _ => true,
            },
            Pred::BlockingOrBlockedBySource { blocking, blocked_by } => source.is_some_and(|src| {
                (*blocking && o.blocking.contains(&src)) || (*blocked_by && self.obj(src).blocking.contains(&id))
            }),
            // the same, with the X of the spell or ability whose target it is
            Pred::PowerX { cmp } | Pred::ToughnessX { cmp } => {
                match source
                    .filter(|_| !self.checking_activatable.get())
                    .and_then(|s| self.stack.iter().rev().find(|i| i.card == s))
                {
                    Some(i) => {
                        let (power, toughness) = self.power_toughness(id);
                        cmp.holds(if matches!(p, Pred::PowerX { .. }) { power } else { toughness }, i.x)
                    }
                    None => true,
                }
            }
            Pred::CastFrom { zone } => {
                let z = if o.zone == Zone::Stack { o.cast_from } else { Some(o.zone) };
                z == Some(match zone.as_str() {
                    "graveyard" => Zone::Graveyard,
                    "exile" => Zone::Exile,
                    _ => Zone::Hand,
                })
            }
            Pred::Attacking => o.attacking.is_some(),
            Pred::PowerLessThanSource => {
                source.is_some_and(|src| self.power_toughness(id).0 < self.power_toughness(src).0)
            }
            Pred::PowerAtMostSource => {
                source.is_some_and(|src| self.power_toughness(id).0 <= self.power_toughness(src).0)
            }
            Pred::ManaValueXPlusOne => {
                let x = self.checking_item.as_ref().or(self.resolving_item.as_ref()).map_or(0, |i| i.x);
                (o.def.mana_value() as i32) == x + 1
            }
            Pred::TargetsOnlySource => source.is_some_and(|src| {
                let sz = self.obj(src).zcc;
                self.stack.iter().rev().find(|st| st.card == id).is_some_and(|st| {
                    let all: Vec<Target> = st.targets.iter().flatten().copied().collect();
                    all.len() == 1 && all[0] == Target::Obj(src) && self.obj(src).zcc == sz
                })
            }),
            Pred::HasEmbalmOrEternalize => o.def.abilities.iter().any(|a| {
                a.activated()
                    .is_some_and(|(_, effs, _, _, _)| effs.iter().any(|e| matches!(e, EffectDef::EmbalmEffect { .. })))
            }),
            Pred::NonlandWithActivatedAbility => {
                !o.def.is(CardType::Land)
                    && o.def.abilities.iter().any(|a| a.activated().is_some() || a.mana().is_some())
            }
            Pred::NotAttachedPermanent => source.is_none_or(|src| self.attached(src) != Some(id)),
            Pred::PiratedCopyMatch => source.is_some_and(|src| {
                id == src || (self.has_type(id, CardType::Creature) && self.obj(id).name() == self.obj(src).name())
            }),
            Pred::RadiantPerformerStackObject => self.stack.iter().rev().find(|st| st.card == id).is_some_and(|st| {
                let mut distinct: Vec<Target> = Vec::new();
                for &t in st.targets.iter().flatten() {
                    if !distinct.contains(&t) {
                        distinct.push(t);
                    }
                }
                distinct.len() == 1
                    && match distinct[0] {
                        Target::Player(_) => true,
                        Target::Obj(o) => self.obj(o).zone == Zone::Battlefield,
                    }
            }),
            Pred::OwnerSeat { seat } => o.owner == *seat,
            Pred::ControllerSeat { seat } => o.controller == *seat,
            Pred::ZenosChosenCreature { v } => {
                let is_chosen = source.is_some_and(|src| self.obj(src).chosen == Some((id, o.zcc)));
                *v == is_chosen
            }
            Pred::HasForetell => o.def.abilities.iter().any(|a| matches!(a, AbilityDef::ForetellAbility { .. })),
            Pred::ManaValueLessThanSourceLoyalty => {
                source.is_some_and(|src| (o.def.mana_value() as i32) < self.obj(src).counter("loyalty"))
            }
            Pred::ActivatedAbility => {
                self.stack.iter().rev().find(|st| st.card == id).is_some_and(|st| st.ability.is_some())
            }
            Pred::InCombat => o.attacking.is_some() || !o.blocking.is_empty(),
            Pred::Token { v } => o.token == *v,
            Pred::FaceDown => o.face_down,
            Pred::Goaded => {
                self.goaded.iter().any(|(t, z, _)| *t == id && *z == o.zcc)
                    || self.goaded_forever.iter().any(|(t, z, _)| *t == id && *z == o.zcc)
                    || self.goaded_until_source_leaves.iter().any(|&(t, tz, src, sz, _)| {
                        t == id && tz == o.zcc && self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == sz
                    })
                    || self.any_static(|g, src, e| {
                        matches!(e, EffectDef::GoadAttachedEffect) && g.attached(src) == Some(id)
                    })
            }
            Pred::Unblocked => {
                o.attacking.is_some()
                    && !o.blocked
                    && matches!(
                        self.step,
                        Some(Step::DeclareBlockers | Step::FirstCombatDamage | Step::CombatDamage | Step::EndCombat)
                    )
            }
            Pred::BasePower { cmp, n } => cmp.holds(self.base_power_toughness(id).0, *n),
            Pred::BaseToughness { cmp, n } => cmp.holds(self.base_power_toughness(id).1, *n),
            Pred::ChosenSubtype { v } => {
                source.and_then(|s| self.obj(s).chosen_type.as_ref()).is_some_and(|t| self.has_subtype(id, t)) == *v
            }
            Pred::Counter { name, n } => o.counter(name) >= (*n).max(1) as i32,
            Pred::Ability { a } => self.has_ability(id, a),
            Pred::AbilityClass { class } => {
                let named = |a: &AbilityDef| {
                    format!("{a:?}").split([' ', '{', '(']).next() == Some(class.as_str())
                        || (class == "DoctorsCompanionAbility"
                            && matches!(a, AbilityDef::PartnerAbility { rule } if rule.starts_with("Doctor's companion")))
                        || (class == "ModularAbility"
                            && matches!(a, AbilityDef::TriggeredAbility { on: Trigger::ModularDies, .. }))
                };
                // (its own and those resolved effects gave it: a static's would loop back here, Slaughter Singer's
                // "creatures you control with toxic")
                let o = self.obj(id);
                o.def.abilities.iter().any(named)
                    || (o.zone == Zone::Battlefield
                        && self
                            .grants
                            .iter()
                            .chain(self.grants_eoc.iter())
                            .chain(self.grants_until_next_eot.iter().map(|(_, _, g)| g))
                            .any(|g| g.target == id && g.zcc == o.zcc && named(&g.ability)))
                    || (o.zone == Zone::Stack && self.spell_grants(id).iter().any(named))
            }
            Pred::Name { n } => self.name(id) == n.as_str(),
            Pred::PermanentCard => o.def.is_permanent_card(),
            Pred::Monocolored => self.colors(id).len() == 1,
            Pred::CounterAny => o.counters.iter().any(|(_, n)| *n > 0),
            Pred::EnteredThisTurn => o.zone == Zone::Battlefield && o.entered_turn == self.turn,
            // `CardUtil.haveSameNames`: a nameless card shares no name
            Pred::DifferentName => self.searching.as_ref().is_none_or(|(_, chosen)| {
                let name = self.name(id);
                name.is_empty() || chosen.iter().all(|c| *c == id || self.name(*c) != name)
            }),
            Pred::AndOr { a, b } => {
                let ma = self.pred_holds(a, you, source, id);
                let mb = self.pred_holds(b, you, source, id);
                if !ma && !mb {
                    return false;
                }
                match self.searching.as_ref().map(|(_, chosen)| chosen.as_slice()) {
                    None | Some([]) => true,
                    Some([prev]) if *prev == id => true,
                    Some([prev]) => {
                        let pa = self.pred_holds(a, you, source, *prev);
                        let pb = self.pred_holds(b, you, source, *prev);
                        if pa && !pb {
                            mb
                        } else if pb && !pa {
                            ma
                        } else {
                            true
                        }
                    }
                    Some(_) => false,
                }
            }
            Pred::PowerCompareAmount { cmp, amount } => {
                let threshold = source.map_or(0, |s| self.value(amount, you, s, 0));
                cmp.holds(self.power_toughness(id).0, threshold)
            }
            Pred::ManaValueCompareAmount { cmp, amount } => {
                let threshold = source.map_or(0, |s| self.value(amount, you, s, 0));
                cmp.holds(o.def.mana_value() as i32, threshold)
            }
            Pred::ToGraveyardThisTurn { battlefield } => {
                o.zone == Zone::Graveyard
                    && self
                        .watch
                        .to_graveyard
                        .iter()
                        .any(|(c, zcc, from)| *c == id && *zcc == o.zcc && (*from || !battlefield))
            }
            Pred::CrewedSourceThisTurn => source.is_some_and(|src| {
                // the source as it last was on the battlefield (`getSourcePermanentOrLKI`): a Vehicle exiled with its
                // attack trigger on the stack still knows who crewed it (Turtle Van)
                let s = self.obj(src);
                let vzcc = if s.zone == Zone::Battlefield {
                    s.zcc
                } else {
                    self.watch.left_battlefield.iter().rev().find(|l| l.id == src).map_or(s.zcc, |l| l.zcc)
                };
                self.watch.crewed.iter().any(|(v, vz, c, cz)| *v == src && *vz == vzcc && *c == id && *cz == o.zcc)
            }),
            Pred::AttachedTo { filter } => {
                self.attached(id).is_some_and(|to| self.filter_matches(filter, you, source, to))
            }
            Pred::Equipped => self.attachments(id).any(|a| self.has_subtype(a, "Equipment")),
            Pred::Enchanted => self.attachments(id).any(|a| self.has_subtype(a, "Aura")),
            Pred::Renowned => o.marks.iter().any(|m| m == "renowned"),
            Pred::Modified => {
                o.counters.iter().any(|(_, n)| *n > 0)
                    || self.attachments(id).any(|a| {
                        self.has_subtype(a, "Equipment")
                            || (self.has_subtype(a, "Aura") && self.obj(a).controller == o.controller)
                    })
            }
            Pred::DamagedThisTurn => o.damaged_by.0 == self.turn && o.damaged_by.1 != 0,
            Pred::DamagedPlayerThisTurn { who } => self.damaged_players.iter().any(|(s, z, p)| {
                *s == id
                    && *z == o.zcc
                    && match who.as_str() {
                        "you" => *p == you,
                        "opponent" => *p != you,
                        _ => true,
                    }
            }),
            Pred::CombatDamagedPlayerThisTurn { who } => {
                let ctrl = source.map_or(you, |src| self.obj(src).controller);
                self.combat_damaged_players.iter().any(|(s, p)| {
                    *s == id
                        && match who.as_str() {
                            "you" => *p == ctrl,
                            "opponent" => *p != ctrl,
                            _ => true,
                        }
                })
            }
            Pred::ManaValueParity { even } => o.def.mana_value().is_multiple_of(2) == *even,
            Pred::ControlledFromStartOfTurn => !o.sick,
            Pred::MilledThisTurn => self.milled_this_turn.contains(&(id, o.zcc)),
            Pred::DefendingPlayerControls => {
                matches!(
                    self.step,
                    Some(
                        Step::BeginCombat
                            | Step::DeclareAttackers
                            | Step::DeclareBlockers
                            | Step::FirstCombatDamage
                            | Step::CombatDamage
                            | Step::EndCombat
                    )
                ) && self.active.is_some_and(|a| o.controller != a)
            }
            Pred::Blocking => !o.blocking.is_empty(),
            Pred::Blocked => o.attacking.is_some() && o.blocked,
            Pred::ManaSpent { cmp, n } => cmp.holds(o.mana_spent as i32, *n),
            Pred::AttachedOrShareCreatureType => {
                // `AttachedOrShareCreatureTypePredicate`: uses LKI for sacrificed Auras (e.g. Crown of *).
                let Some(att) =
                    source.and_then(|s| self.attached(s).or_else(|| self.obj(s).lki_attached_to.map(|(a, _)| a)))
                else {
                    return false;
                };
                if id == att {
                    return true;
                }
                let att_obj = self.obj(att);
                let att_def = if att_obj.zone == Zone::Battlefield {
                    &att_obj.def
                } else {
                    att_obj.lki_def.as_ref().unwrap_or(&att_obj.def)
                };
                let att_all = att_def.all_creature_types;
                let id_obj = self.obj(id);
                if att_all {
                    return id_obj.def.all_creature_types
                        || id_obj.def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
                        || (id_obj.zone == Zone::Battlefield
                            && id_obj.creature_types.as_ref().is_some_and(|ts| !ts.is_empty()));
                }
                if id_obj.def.all_creature_types {
                    return att_def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
                        || (att_obj.zone == Zone::Battlefield
                            && att_obj.creature_types.as_ref().is_some_and(|ts| !ts.is_empty()));
                }
                if att_obj.zone == Zone::Battlefield {
                    if let Some(types) = att_obj.creature_types.as_ref() {
                        return types.iter().any(|s| {
                            !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && self.has_subtype(id, s)
                        });
                    }
                    if self
                        .added_subtypes(att)
                        .iter()
                        .any(|s| !crate::card::NON_CREATURE_TYPES.contains(s) && self.has_subtype(id, s))
                    {
                        return true;
                    }
                }
                att_def
                    .subtypes
                    .iter()
                    .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && self.has_subtype(id, s))
            }
            Pred::ExiledWithSource => source.is_some_and(|src| {
                let zcc = self.obj(src).zcc;
                self.exiled_for_source.iter().any(|&(s, z, c)| s == src && z == zcc && c == id)
                    || self.exiled_until_leaves.iter().any(|&(s, z, c)| s == src && z == zcc && c == id)
            }),
            Pred::SameManaValueAsEntering => {
                let entering = self
                    .checking_item
                    .as_ref()
                    .and_then(|t| t.entering)
                    .or_else(|| self.resolving_item.as_ref().and_then(|t| t.entering))
                    .or_else(|| self.stack.last().and_then(|t| t.entering))
                    .or(match self.trigger_cause {
                        Some(TriggerCause::Entered(e)) => Some(e),
                        _ => None,
                    });
                entering.is_some_and(|e| self.obj(e).def.mana_value() == o.def.mana_value())
            }
            Pred::TappedAsCast => {
                if self.resolving_item.is_some() || source.is_some_and(|s| self.obj(s).zone == Zone::Battlefield) {
                    true
                } else {
                    o.tapped
                }
            }
            Pred::SameNameAsSource => source.is_some_and(|s| {
                let sn = self.obj(s).name();
                !sn.is_empty() && sn == o.name()
            }),
            Pred::AttackedOrBlockedAlone => {
                (self.watch.attackers_combat.len() == 1 && self.watch.attackers_combat[0] == id)
                    || (self.watch.blockers_combat.len() == 1 && self.watch.blockers_combat[0] == id)
            }
            Pred::DifferentManaValue => !self
                .chosen_before
                .iter()
                .any(|t| matches!(t, Target::Obj(prev) if self.obj(*prev).def.mana_value() == o.def.mana_value())),
            Pred::TotalManaValueAtMostX => {
                let x = self
                    .checking_item
                    .as_ref()
                    .or(self.resolving_item.as_ref())
                    .map(|i| i.x)
                    .filter(|&v| v > 0)
                    .or_else(|| source.map(|s| self.obj(s).cast_x))
                    .unwrap_or(0);
                let used: i32 = self
                    .chosen_before
                    .iter()
                    .filter_map(|t| match t {
                        Target::Obj(prev) => Some(self.obj(*prev).def.mana_value() as i32),
                        Target::Player(_) => None,
                    })
                    .sum();
                used + o.def.mana_value() as i32 <= x
            }
            Pred::ToughnessLessThanDied => {
                let died = self.checking_item.as_ref().or(self.resolving_item.as_ref()).and_then(|i| i.died);
                died.is_some_and(|(d, _)| {
                    let died_t = self
                        .watch
                        .left_battlefield
                        .iter()
                        .rev()
                        .find(|l| l.id == d)
                        .map_or_else(|| self.power_toughness(d).1, |l| l.toughness);
                    self.power_toughness(id).1 < died_t
                })
            }
            Pred::NotDiedCreature => self
                .checking_item
                .as_ref()
                .or(self.resolving_item.as_ref())
                .and_then(|i| i.died)
                .is_none_or(|(d, _)| d != id),
            Pred::OtherSpellTypeThanCast => {
                let cast = self.checking_item.as_ref().or(self.resolving_item.as_ref()).and_then(|i| i.cast_spell);
                cast.is_some_and(|cs| {
                    if self.has_type(cs, CardType::Sorcery) {
                        self.has_type(id, CardType::Instant)
                    } else {
                        self.has_type(id, CardType::Sorcery)
                    }
                })
            }
            Pred::SameNameAsCastSpell => {
                let cast = self.checking_item.as_ref().or(self.resolving_item.as_ref()).and_then(|i| i.cast_spell);
                cast.is_some_and(|cs| {
                    let cn = self.obj(cs).name();
                    !cn.is_empty() && cn == o.name()
                })
            }
            Pred::SharesCardTypeWithEntering => {
                let ent = self.checking_item.as_ref().or(self.resolving_item.as_ref()).and_then(|i| i.entering);
                ent.is_some_and(|e| {
                    [
                        CardType::Artifact,
                        CardType::Battle,
                        CardType::Creature,
                        CardType::Enchantment,
                        CardType::Instant,
                        CardType::Kindred,
                        CardType::Land,
                        CardType::Planeswalker,
                        CardType::Sorcery,
                    ]
                    .iter()
                    .any(|&t| self.has_type(e, t) && self.has_type(id, t))
                })
            }
            Pred::Card { handler } => (handler.f())(self, you, source, id),
            Pred::Not { x } => !self.pred_holds(x, you, source, id),
            Pred::Or { xs } => xs.iter().any(|x| self.pred_holds(x, you, source, id)),
            Pred::And { xs } => xs.iter().all(|x| self.pred_holds(x, you, source, id)),
            Pred::ManaPaidLessThanMv => {
                let c = o.def.printed();
                let sx = self
                    .stack
                    .iter()
                    .rev()
                    .find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
                    .map_or(o.cast_x, |i| i.x);
                let mv = c.mana_value() as i32 + sx * c.x as i32;
                (o.mana_spent as i32) < mv
            }
            Pred::CastByYouThisTurn => {
                self.watch.spells.iter().any(|s| s.caster == you && s.card == id && s.card_zcc + 1 == o.zcc)
            }
            Pred::NotTriggerEntering => {
                self.checking_item.as_ref().or(self.resolving_item.as_ref()).and_then(|i| i.entering) != Some(id)
            }
            Pred::ArtifactManaPaid => o.zone == Zone::Stack && o.artifact_spent > 0,
            Pred::CreatureManaPaidAtLeast { n } => o.creature_spent >= *n,
            Pred::EverythingComesToDust => {
                if self.has_type(id, CardType::Artifact) || self.has_type(id, CardType::Enchantment) {
                    true
                } else if !self.has_type(id, CardType::Creature) {
                    false
                } else {
                    let convoked = source.map(|s| &self.obj(s).convoked[..]).unwrap_or(&[]);
                    !convoked.iter().any(|&c| {
                        let co = self.obj(c);
                        let p_all = o.def.all_creature_types;
                        let c_all = co.def.all_creature_types;
                        if p_all || c_all {
                            return self.has_type(c, CardType::Creature) || !co.def.subtypes.is_empty();
                        }
                        let c_types = co.creature_types.as_deref().unwrap_or(&co.def.subtypes);
                        c_types.iter().any(|st| {
                            !crate::card::NON_CREATURE_TYPES.contains(&st.as_str()) && self.has_subtype(id, st)
                        })
                    })
                }
            }
            Pred::DrawnThisTurn => self.watch.drawn_cards.contains(&id),
            Pred::AttackedYouThisTurn => {
                self.watch.attacked_player.iter().any(|&(a, az, def)| a == id && az == o.zcc && def == you)
            }
            Pred::FirstNonlegendaryCreatureSpellThisTurn => {
                self.has_type(id, CardType::Creature)
                    && !self.has_supertype(id, "LEGENDARY")
                    && !self.watch.nonlegendary_creatures_cast.contains(&you)
            }
            Pred::ToughnessGreaterThanPower => {
                let (p, t) = self.power_toughness(id);
                t > p
            }
            Pred::PutIntoGyFromLibraryThisTurn => {
                (self.has_type(id, CardType::Creature) || self.has_type(id, CardType::Artifact))
                    && self.watch.library_to_gy_cards.contains(&(id, o.zcc))
            }
            Pred::DiscardedOrMilledThisTurn => {
                self.watch.library_to_gy_cards.contains(&(id, o.zcc))
                    || self.watch.discarded_cards.contains(&(id, o.zcc))
            }
            Pred::FirstSpellCastThisTurn => {
                let caster = self
                    .stack
                    .iter()
                    .rev()
                    .find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
                    .map_or(o.controller, |i| i.controller);
                self.player(caster).spells_cast == 1
            }
            Pred::NotAttachedToSource => source.and_then(|s| self.attached(s)) != Some(id),
            Pred::MvLeSourceCastX => source.is_some_and(|s| o.def.mana_value() as i32 <= self.obj(s).cast_x),
            Pred::SourceCastXAtLeast { n } => source.is_some_and(|s| self.obj(s).cast_x >= *n),
        }
    }

    /// Whether a spell or an ability on the stack matches a `FilterStackObject`: a spell as its card does; an
    /// ability (a `StackAbility`) has no card types, supertypes or colors, and its controller is the ability's
    pub fn stack_item_matches(&self, filter: &Filter, you: Seat, source: Option<ObjId>, item: &StackItem) -> bool {
        filter.0.iter().all(|p| self.stack_pred_holds(p, you, source, item))
    }

    fn stack_pred_holds(&self, p: &Pred, you: Seat, source: Option<ObjId>, item: &StackItem) -> bool {
        let spell = item.ability.is_none() && item.delayed.is_none();
        match p {
            Pred::StackObject { kind } => match kind.as_str() {
                "spell" => spell,
                // `CreatureSourcePredicate`: an ability whose source object is a creature
                "creature_source" => !spell && self.has_type(item.card, CardType::Creature),
                // `EnchantmentSourcePredicate`: an ability whose source object is an enchantment
                "enchantment_source" => !spell && self.has_type(item.card, CardType::Enchantment),
                // `!Spell.wasCast()`: a copy of a spell (the engine puts no other spell on the stack uncast)
                "not_cast" => spell && self.obj(item.card).token,
                "triggered" => {
                    item.delayed.is_some()
                        || item.ability.is_some_and(|(k, _)| {
                            self.item_def(item).abilities.get(k).is_some_and(|a| a.triggered().is_some())
                        })
                }
                _ => {
                    item.delayed.is_none()
                        && item.ability.is_some_and(|(k, _)| {
                            self.item_def(item).abilities.get(k).is_none_or(|a| a.triggered().is_none())
                        })
                }
            },
            Pred::NumberOfTargets { n } => item.targets.iter().map(|t| t.len()).sum::<usize>() == *n,
            Pred::Not { x } => !self.stack_pred_holds(x, you, source, item),
            Pred::Or { xs } => xs.iter().any(|x| self.stack_pred_holds(x, you, source, item)),
            Pred::And { xs } => xs.iter().all(|x| self.stack_pred_holds(x, you, source, item)),
            _ if spell => self.pred_holds(p, you, source, item.card),
            Pred::Type { .. } | Pred::Subtype { .. } | Pred::Supertype { .. } | Pred::Color { .. } => false,
            Pred::Multicolored => false,
            Pred::Colorless => true,
            Pred::Controller { who } => {
                if who == "enchanted" {
                    source.and_then(|s| self.attached_player(s)) == Some(item.controller)
                } else {
                    (item.controller == you) == (who == "you")
                }
            }
            _ => self.pred_holds(p, you, source, item.card),
        }
    }

    /// Whether an object has a card type now.
    /// whether it has Etching of Kumano's replacement effect
    fn is_etching(&self, id: ObjId) -> bool {
        self.obj(id).def.abilities.iter().any(|a| match a {
            AbilityDef::SimpleStaticAbility { effects, .. } => {
                effects.iter().any(|e| matches!(e, EffectDef::EtchingOfKumanoReplacementEffect))
            }
            _ => false,
        })
    }

    pub fn has_type(&self, id: ObjId, t: CardType) -> bool {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield {
            if let Some(types) = crate::rules::cards::card_types(self, id) {
                return types.contains(&t);
            }
            if self.abilities_lost_at(id).is_none()
                && o.def.abilities.iter().any(|a| match a {
                    AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| match e {
                        EffectDef::AddCardTypeSourceEffect { types, duration: Duration::WhileOnBattlefield } => {
                            types.contains(&t)
                        }
                        EffectDef::ConditionalContinuousEffect { effect, condition } => matches!(
                            &**effect,
                            EffectDef::AddCardTypeSourceEffect { types, duration: Duration::WhileOnBattlefield }
                                if types.contains(&t) && self.condition_holds(Some(condition), o.controller, id)
                        ),
                        _ => false,
                    }),
                    _ => false,
                })
            {
                return true;
            }
        } else if crate::rules::cards::has_type_any_zone(self, id, t) {
            return true;
        }
        o.is(t)
    }

    /// Whether an object has a subtype now.
    /// The subtypes effects add to a permanent (`AddCardSubTypeSourceEffect`): its own static ones whose condition
    /// holds (Skyknight Squire's Knight while it has three counters), and those until end of turn.
    pub fn added_subtypes(&self, id: ObjId) -> Vec<&str> {
        let o = self.obj(id);
        let mut added: Vec<&str> = Vec::new();
        if o.zone != Zone::Battlefield {
            return added;
        }
        for a in &o.def.abilities {
            let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
            for e in effects {
                let (e, holds) = match e {
                    EffectDef::ConditionalContinuousEffect { effect, condition } => (&**effect, Some(condition)),
                    e => (e, None),
                };
                if let EffectDef::AddCardSubTypeSourceEffect { subtype } = e {
                    if !subtype.is_empty()
                        && !added.contains(&subtype.as_str())
                        && (holds.is_none() || self.condition_holds(holds, o.controller, id))
                    {
                        added.push(subtype);
                    }
                }
            }
        }
        for src in self.battlefield.iter() {
            if self.attached(*src) != Some(id) {
                continue;
            }
            for a in &self.obj(*src).def.abilities {
                let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                for e in effects {
                    if let EffectDef::AddCardSubtypeAttachedEffect { subtype } = e {
                        if !added.contains(&subtype.as_str()) {
                            added.push(subtype);
                        }
                    }
                }
            }
        }
        for (x, zcc, t) in self.subtypes_until_eot.iter().chain(&self.subtypes_while_there) {
            if *x == id && *zcc == o.zcc && !added.contains(&t.as_str()) {
                added.push(t);
            }
        }
        added
    }

    pub fn has_subtype(&self, id: ObjId, s: &str) -> bool {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield {
            if let Some(replaced) = crate::rules::cards::set_subtypes(self, id) {
                return replaced.iter().any(|x| x == s) || self.added_subtypes(id).contains(&s);
            }
            if self.added_subtypes(id).contains(&s) || crate::rules::cards::has_subtype(self, id, s) {
                return true;
            }
            if s == "Island" && o.counter("flood") > 0 && o.def.is(CardType::Land) {
                return true;
            }
            if s == "Swamp" && o.counter("mire") > 0 && o.def.is(CardType::Land) {
                return true;
            }
            if o.def.is(CardType::Land)
                && self.battlefield.iter().any(|&src| {
                    self.obj(src).controller == o.controller
                        && self.obj(src).def.abilities.iter().any(|a| match a {
                            AbilityDef::SimpleStaticAbility { effects, .. } => {
                                effects.iter().any(|e| matches!(e, EffectDef::CelestialDawnToPlainsEffect))
                            }
                            _ => false,
                        })
                })
            {
                if s == "Plains" {
                    return true;
                }
                if matches!(s, "Island" | "Swamp" | "Mountain" | "Forest") {
                    return false;
                }
            }
            let attached_set: Option<Vec<String>> = self
                .battlefield
                .iter()
                .filter(|src| self.attached(**src) == Some(id))
                .filter_map(|src| {
                    self.obj(*src).def.abilities.iter().find_map(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().find_map(|e| match e {
                            EffectDef::SetCardSubtypeAttachedEffect { subtypes } => Some(subtypes.clone()),
                            _ => None,
                        }),
                        _ => None,
                    })
                })
                .last();
            if let Some(subtypes) = attached_set {
                if !crate::card::NON_CREATURE_TYPES.contains(&s) {
                    return subtypes.iter().any(|x| x == s);
                }
            }
        } else if crate::rules::cards::has_subtype_any_zone(self, id, s) {
            return true;
        }
        let def = &o.def;
        if let Some(types) = o.creature_types.as_ref().filter(|_| o.zone == Zone::Battlefield) {
            return types.iter().any(|x| x == s)
                || (crate::card::NON_CREATURE_TYPES.contains(&s) && def.subtypes.iter().any(|x| x == s));
        }
        def.subtypes.iter().any(|x| x == s)
            || (def.all_creature_types && !crate::card::NON_CREATURE_TYPES.contains(&s))
            || (o.zone == Zone::Battlefield
                && self.any_static(|g, src, e| match e {
                    EffectDef::AddCardSubtypeAllEffect { filter, subtype } => {
                        subtype == s && g.filter_matches(filter, g.obj(src).controller, Some(src), id)
                    }
                    EffectDef::BecomesSubtypeAllEffect { subtypes, filter } => {
                        subtypes.iter().any(|x| x == s)
                            && g.filter_matches(filter, g.obj(src).controller, Some(src), id)
                    }
                    _ => false,
                }))
    }

    /// Whether a permanent has an ability: printed, given by a resolved effect, or given by a static ability.
    /// The ward abilities statics give `id` (Coppercoat Vanguard's "each other Human you control has ward {1}")
    pub fn granted_wards(&self, id: ObjId) -> Vec<AbilityDef> {
        let mut out = Vec::new();
        for src in self.battlefield.iter() {
            let s = self.obj(*src);
            for a in &s.def.abilities {
                let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                for e in effects {
                    // (or while a condition holds: Thorin Oakenshield's "as long as you have an enduring story")
                    let e = match e {
                        EffectDef::ConditionalContinuousEffect { effect, condition }
                            if matches!(
                                **effect,
                                EffectDef::GainAbilityControlledEffect { .. } | EffectDef::GainAbilityAllEffect { .. }
                            ) =>
                        {
                            if !self.condition_holds(Some(condition), s.controller, *src) {
                                continue;
                            }
                            &**effect
                        }
                        // its own while a condition holds (The Tarrasque's "ward {10} as long as it was cast",
                        // Iymrith's while untapped)
                        EffectDef::ConditionalContinuousEffect { effect, condition }
                            if *src == id
                                && matches!(&**effect, EffectDef::GainAbilitySourceEffect { ability, .. }
                                    if matches!(**ability, AbilityDef::WardAbility { .. })) =>
                        {
                            if self.condition_holds(Some(condition), s.controller, *src) {
                                if let EffectDef::GainAbilitySourceEffect { ability, .. } = &**effect {
                                    out.push((**ability).clone());
                                }
                            }
                            continue;
                        }
                        _ => e,
                    };
                    if let EffectDef::GainAbilityControlledEffect { ability, .. }
                    | EffectDef::GainAbilityAllEffect { ability, .. }
                    | EffectDef::GainAbilityAttachedEffect { ability, .. } = e
                    {
                        if matches!(**ability, AbilityDef::WardAbility { .. })
                            && self.static_gives(e, *src, s.controller, id, ability)
                        {
                            out.push((**ability).clone());
                        }
                    }
                }
            }
        }
        out
    }

    /// Protection from the ability object itself, as its targets are chosen: `TargetPermanent.canTarget` checks
    /// `game.getObject(source.getId())` as well as the source, and once the ability is on the stack that's its
    /// `StackAbility`, whose mana value is 0 (Lavabrink Venturer choosing even can't be equipped). Its colors are the
    /// source's, so only a filter on mana value reads `ability_object()`.
    pub fn protected_from_ability_object(&self, id: ObjId, source: ObjId) -> bool {
        ABILITY_OBJECT.with(|x| x.set(true));
        let out = self.protected_from(id, source);
        ABILITY_OBJECT.with(|x| x.set(false));
        out
    }

    /// Protection: `id` has protection from a color of `source`
    pub fn protected_from(&self, id: ObjId, source: ObjId) -> bool {
        let src_colors = self.colors(source);
        let self_aura = self.obj(id).zone == Zone::Battlefield && self.attached(source) == Some(id);
        let ignores_aura = |ab: &AbilityDef| {
            self_aura
                && self.obj(source).def.abilities.iter().any(|a| match a {
                    AbilityDef::SimpleStaticAbility { effects, graveyard: false, .. } => effects.iter().any(|e| {
                        matches!(e, EffectDef::GainAbilityAttachedEffect { ability, doesnt_remove_itself: true } if **ability == *ab)
                    }),
                    _ => false,
                })
        };
        let granted = self.granted_abilities(id);
        let has_prot = |ab: &AbilityDef| {
            if self.obj(id).def.abilities.contains(ab) {
                return true;
            }
            if !granted.contains(ab) {
                return false;
            }
            if !ignores_aura(ab) {
                return true;
            }
            // Slow path: `source` is an Aura with `doesnt_remove_itself: true` granting `ab`.
            // Check if any OTHER source (counters, resolved grants, other battlefield statics) grants `ab`.
            let o = self.obj(id);
            if self
                .grants
                .iter()
                .chain(self.grants_eoc.iter())
                .chain(self.grants_until_next_eot.iter().map(|(_, _, g)| g))
                .any(|g| g.target == id && g.zcc == o.zcc && g.ability == *ab)
            {
                return true;
            }
            self.battlefield.iter().any(|src| {
                *src != source
                    && self.obj(*src).def.abilities.iter().any(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, graveyard: false, .. } => {
                            effects.iter().any(|e| self.static_gives(e, *src, self.obj(*src).controller, id, ab))
                        }
                        _ => false,
                    })
            })
        };
        src_colors.iter().any(|c| {
            let ab = AbilityDef::ProtectionFromColorAbility { c: *c };
            has_prot(&ab) && self.has_ability(id, &ab)
        }) || self.obj(id).def.abilities.iter().chain(granted.iter()).any(|a| match a {
            AbilityDef::ProtectionAbility { filter, permanent_only } => {
                has_prot(a)
                    && (!*permanent_only || self.obj(source).zone == Zone::Battlefield)
                    && self.filter_matches(filter, self.obj(id).controller, Some(id), source)
            }
            AbilityDef::ProtectionKeepAurasAbility { filter, permanent_only } => {
                !(self_aura && self.has_subtype(source, "Aura"))
                    && has_prot(a)
                    && (!*permanent_only || self.obj(source).zone == Zone::Battlefield)
                    && self.filter_matches(filter, self.obj(id).controller, Some(id), source)
            }
            AbilityDef::ProtectionFromChosenPlayerAbility { .. } => {
                has_prot(a)
                    && self.obj(id).chosen_player.is_some_and(|chosen| {
                        let s = self.obj(source);
                        let who = match s.zone {
                            Zone::Battlefield => s.controller,
                            Zone::Stack => self
                                .stack
                                .iter()
                                .rev()
                                .find(|i| i.card == source && i.ability.is_none())
                                .map(|i| i.controller)
                                .or(self.resolving_controller.filter(|(c, _)| *c == source).map(|(_, seat)| seat))
                                .unwrap_or(s.controller),
                            _ => s.owner,
                        };
                        who == chosen
                    })
            }
            AbilityDef::ProtectionFromControlledColorsAbility { .. } => {
                has_prot(a) && {
                    let you = self.obj(id).controller;
                    let src_colors = self.colors(source);
                    !src_colors.is_empty()
                        && self.battlefield.iter().any(|&b| {
                            self.obj(b).controller == you && self.colors(b).iter().any(|c| src_colors.contains(c))
                        })
                }
            }
            _ => false,
        }) || (!src_colors.is_empty()
            && self.attachments(id).any(|aura| {
                let ao = self.obj(aura);
                let Some((_, text)) = ao.info.iter().find(|(k, _)| k == "chosen color") else {
                    return false;
                };
                let names = ["White", "Blue", "Black", "Red", "Green"];
                let Some(k) = names.iter().position(|n| text.contains(&format!("Chosen color: {n}"))) else {
                    return false;
                };
                let chosen = crate::card::Color::ALL[k];
                if !src_colors.contains(&chosen) {
                    return false;
                }
                ao.def.abilities.iter().any(|a| match a {
                    AbilityDef::SimpleStaticAbility { effects, graveyard: false, .. } => {
                        effects.iter().any(|e| match e {
                            EffectDef::ProtectionChosenColorAttachedEffect {
                                not_remove_itself,
                                not_remove_controlled,
                            } => {
                                !(*not_remove_itself && source == aura)
                                    && !(*not_remove_controlled
                                        && self.obj(source).controller == ao.controller
                                        && (self.has_subtype(source, "Aura") || self.has_subtype(source, "Equipment")))
                            }
                            _ => false,
                        })
                    }
                    _ => false,
                })
            }))
            || (self.obj(id).zone == Zone::Battlefield
                && self.has_type(id, CardType::Creature)
                && self.any_static(|g, src, e| {
                    matches!(e, EffectDef::ProtectionFromChosenCardTypeControllerAndCreaturesEffect)
                        && g.obj(src).controller == g.obj(id).controller
                        && g.abilities_lost_at(id).is_none_or(|t| t <= g.obj(src).entered_at)
                        && g.obj(src).chosen_type.as_deref().is_some_and(|ct| match ct {
                            "Artifact" => g.has_type(source, CardType::Artifact),
                            "Battle" => g.has_type(source, CardType::Battle),
                            "Creature" => g.has_type(source, CardType::Creature),
                            "Enchantment" => g.has_type(source, CardType::Enchantment),
                            "Instant" => g.has_type(source, CardType::Instant),
                            "Kindred" => g.has_type(source, CardType::Kindred),
                            "Land" => g.has_type(source, CardType::Land),
                            "Planeswalker" => g.has_type(source, CardType::Planeswalker),
                            "Sorcery" => g.has_type(source, CardType::Sorcery),
                            _ => false,
                        })
                }))
    }

    /// The abilities a permanent has that it doesn't print, in the order they apply: its counters' keywords, resolved
    /// effects' (as they resolved), then static abilities' (by source), each once
    pub fn granted_abilities(&self, id: ObjId) -> Vec<AbilityDef> {
        self.granted(id, true)
    }

    /// `granted_abilities` with each grant as many times as it's given, the ones it prints too (two Auras' "toxic 2"
    /// are two abilities in Java, each adding its poison: Necrogen Communion)
    pub fn granted_instances(&self, id: ObjId) -> Vec<AbilityDef> {
        self.granted(id, false)
    }

    fn granted(&self, id: ObjId, once: bool) -> Vec<AbilityDef> {
        let o = self.obj(id);
        let mut out: Vec<AbilityDef> = Vec::new();
        let add = |a: &AbilityDef, out: &mut Vec<AbilityDef>| {
            if !once || !o.has(a) && !out.contains(a) {
                out.push(a.clone());
            }
        };
        for (counter, a) in [
            ("flying", AbilityDef::FlyingAbility),
            ("deathtouch", AbilityDef::DeathtouchAbility),
            ("indestructible", AbilityDef::IndestructibleAbility),
        ] {
            if o.counter(counter) > 0 && !(o.lost_all != 0 && o.zone == Zone::Battlefield) {
                add(&a, &mut out);
            }
        }
        if o.zone != Zone::Battlefield {
            return out;
        }
        for g in self
            .grants
            .iter()
            .chain(self.grants_eoc.iter())
            .chain(self.grants_until_next_eot.iter().map(|(_, _, g)| g))
            .filter(|g| g.target == id && g.zcc == o.zcc)
        {
            add(&g.ability, &mut out);
        }
        for (src, src_zcc, tgt, tgt_zcc, ab) in &self.while_tapped_grants {
            if *tgt == id
                && *tgt_zcc == o.zcc
                && self.obj(*src).zone == Zone::Battlefield
                && self.obj(*src).zcc == *src_zcc
                && self.obj(*src).tapped
            {
                add(ab, &mut out);
            }
        }
        let lost_at = self.abilities_lost_at(id);
        let mut static_sources: Vec<ObjId> =
            self.battlefield.iter().chain(self.command.iter()).chain(self.graveyard_statics.iter()).copied().collect();
        static_sources.sort_by_key(|src| (self.obj(*src).zone != Zone::Battlefield, self.static_at(*src), src.0));
        for src in &static_sources {
            let s = self.obj(*src);
            let in_gy = s.zone == Zone::Graveyard;
            let ctrl = if in_gy { s.owner } else { s.controller };
            if lost_at.is_some_and(|at| !in_gy && self.static_at(*src) < at) {
                continue;
            }
            for a in &s.def.abilities {
                let AbilityDef::SimpleStaticAbility { effects, graveyard, .. } = a else { continue };
                if *graveyard != in_gy {
                    continue;
                }
                if s.zone == Zone::Command && s.is_commander && !a.static_works_in_command_zone() {
                    continue;
                }
                for e in effects {
                    if matches!(e, EffectDef::HankyuGrantAbilitiesEffect) && self.attached(*src) == Some(id) {
                        if let Ok(a1) = serde_json::from_str::<AbilityDef>(
                            r#"{"class":"SimpleActivatedAbility","cost":[{"class":"TapSourceCost"}],"effects":[{"class":"HankyuAddAimCounterEffect"}],"rule":"{T}: Put an aim counter on Hankyu."}"#,
                        ) {
                            add(&a1, &mut out);
                        }
                        if let Ok(a2) = serde_json::from_str::<AbilityDef>(
                            r#"{"class":"SimpleActivatedAbility","cost":[{"class":"TapSourceCost"}],"targets":[{"class":"TargetAnyTarget"}],"effects":[{"class":"HankyuShootAimCountersEffect"}],"rule":"{T}, Remove all aim counters from Hankyu: This creature deals damage to any target equal to the number of aim counters removed this way."}"#,
                        ) {
                            add(&a2, &mut out);
                        }
                    }
                    if matches!(e, EffectDef::FishingPoleGrantEffect) && self.attached(*src) == Some(id) {
                        if let Ok(af) = serde_json::from_str::<AbilityDef>(
                            r#"{"class":"SimpleActivatedAbility","cost":[{"class":"ManaCost","cost":"{1}"},{"class":"TapSourceCost"},{"class":"TapFishingPoleAttachmentCost"}],"effects":[{"class":"FishingPoleAddBaitEffect"}],"rule":"{1}, {T}, Tap Fishing Pole: Put a bait counter on Fishing Pole."}"#,
                        ) {
                            add(&af, &mut out);
                        }
                    }
                    if matches!(e, EffectDef::CelestialDawnToPlainsEffect)
                        && ctrl == o.controller
                        && o.def.is(CardType::Land)
                    {
                        add(&AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() }, &mut out);
                    }
                    if let Some(given) = given_ability(e) {
                        if self.static_gives(e, *src, ctrl, id, given) {
                            add(given, &mut out);
                        }
                    }
                }
            }
        }
        for given in crate::rules::cards::abilities(self, id, lost_at) {
            add(&given, &mut out);
        }
        if o.zone == Zone::Battlefield && !self.grell_grants_eot.is_empty() && self.has_subtype(id, "Horror") {
            for &(seat, art, az) in &self.grell_grants_eot {
                if seat == o.controller && self.obj(art).zone == Zone::Battlefield && self.obj(art).zcc == az {
                    for ab in &self.obj(art).def.abilities {
                        if ab.activated().is_some() || ab.mana().is_some() {
                            add(ab, &mut out);
                        }
                    }
                }
            }
        }
        if o.zone == Zone::Battlefield && !self.quicksilver_grants_eot.is_empty() {
            for &(qe, qz, tgt, tz) in &self.quicksilver_grants_eot {
                if qe == id && qz == o.zcc && self.obj(tgt).zone == Zone::Battlefield && self.obj(tgt).zcc == tz {
                    for ab in &self.obj(tgt).def.abilities {
                        if ab.activated().is_some() || ab.mana().is_some() {
                            add(ab, &mut out);
                        }
                    }
                }
            }
        }
        if o.zone == Zone::Battlefield
            && o.def.abilities.iter().any(|a| match a {
                AbilityDef::SimpleStaticAbility { effects, .. } => {
                    effects.iter().any(|e| matches!(e, EffectDef::SkillBorrowerEffect))
                }
                _ => false,
            })
        {
            if let Some(&top) = self.player(o.controller).library.first() {
                let td = &self.obj(top).def;
                if td.is(CardType::Artifact) || td.is(CardType::Creature) {
                    for ab in &td.abilities {
                        if ab.activated().is_some() || ab.mana().is_some() {
                            add(ab, &mut out);
                        }
                    }
                }
            }
        }
        if o.zone == Zone::Battlefield
            && o.def.abilities.iter().any(|a| match a {
                AbilityDef::SimpleStaticAbility { effects, .. } => {
                    effects.iter().any(|e| matches!(e, EffectDef::LocusOfEnlightenmentEffect))
                }
                _ => false,
            })
        {
            for &c in self.exile.iter() {
                if self.obj(c).exiled_with == Some((id, o.zcc)) {
                    for ab in &self.obj(c).def.abilities {
                        if ab.activated().is_some() || ab.mana().is_some() {
                            add(ab, &mut out);
                        }
                    }
                }
            }
        }
        out
    }

    /// The abilities statics give a card outside the battlefield and a spell (`GainAbilityControlledSpellsEffect`, as
    /// `GameState.addOtherAbility`: after its own, by source; `WhileOnStack` self-grants on the stack too)
    pub fn spell_grants(&self, id: ObjId) -> Vec<AbilityDef> {
        let o = self.obj(id);
        let mut out: Vec<AbilityDef> = Vec::new();
        // (a filter's `AbilityPredicate` reads the card's own abilities: no grants while a grant's filter is checked)
        if o.zone == Zone::Battlefield || o.zone == Zone::Command || SPELL_GRANTS_BUSY.with(|b| b.get()) {
            return out;
        }
        SPELL_GRANTS_BUSY.with(|b| b.set(true));
        let push_grant = |ability: &AbilityDef, out: &mut Vec<AbilityDef>| {
            // MTG 702.84c / 702.60a / 702.40a: each instance of cascade, ripple, or storm triggers separately.
            let stacks = matches!(ability, AbilityDef::CascadeAbility { .. } | AbilityDef::RippleAbility { .. })
                || matches!(
                    ability,
                    AbilityDef::TriggeredAbility {
                        on: Trigger::CastThis { .. },
                        ..
                    } if matches!(ability, AbilityDef::TriggeredAbility { rule, .. } if rule.to_lowercase().contains("storm"))
                );
            if stacks || (!o.has(ability) && !out.contains(ability)) {
                out.push(ability.clone());
            }
        };
        if o.zone == Zone::Stack {
            for a in &o.def.abilities {
                let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                for e in effects {
                    let e = match e {
                        EffectDef::ConditionalContinuousEffect { effect, condition } => {
                            if !self.condition_holds(Some(condition), o.controller, id) {
                                continue;
                            }
                            &**effect
                        }
                        _ => e,
                    };
                    if let EffectDef::GainAbilitySourceEffect { ability, duration: Duration::WhileOnStack } = e {
                        push_grant(ability, &mut out);
                    }
                }
            }
        }
        for src in self.battlefield.iter().chain(self.command.iter()) {
            let s = self.obj(*src);
            let seat = s.controller;
            let theirs = match o.zone {
                Zone::Exile => true,
                Zone::Stack => o.controller == seat,
                _ => o.owner == seat,
            };
            if !theirs {
                continue;
            }
            for a in &s.def.abilities {
                let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                if s.zone == Zone::Command && s.is_commander && !a.static_works_in_command_zone() {
                    continue;
                }
                for e in effects {
                    let e = match e {
                        EffectDef::ConditionalContinuousEffect { effect, condition }
                            if matches!(**effect, EffectDef::GainAbilityControlledSpellsEffect { .. }) =>
                        {
                            if !self.condition_holds(Some(condition), seat, *src) {
                                continue;
                            }
                            &**effect
                        }
                        _ => e,
                    };
                    if let EffectDef::GainAbilityControlledSpellsEffect { ability, filter } = e {
                        if self.filter_matches(filter, seat, Some(*src), id) {
                            push_grant(ability, &mut out);
                        }
                    }
                    if let EffectDef::AnheloGrantCasualtyEffect = e {
                        if !self.watch.instant_or_sorcery_cast_by.contains(&seat)
                            && (o.def.is(CardType::Instant) || o.def.is(CardType::Sorcery))
                        {
                            push_grant(&AbilityDef::CasualtyAbility { n: 2, rule: "Casualty 2".into() }, &mut out);
                        }
                    }
                    if let EffectDef::GainAbilityFirstSpellEffect { ability, from_exile } = e {
                        let first = if *from_exile {
                            self.player(seat).first_spell_from_exile
                        } else {
                            self.player(seat).first_spell_cast
                        };
                        if o.zone == Zone::Stack && o.controller == seat && first == Some((id, o.zcc)) {
                            push_grant(ability, &mut out);
                        }
                    }
                }
            }
        }
        for (seat, src, ability, filter) in &self.next_spell_grants {
            let theirs = match o.zone {
                Zone::Exile => true,
                Zone::Stack => o.controller == *seat,
                _ => o.owner == *seat,
            };
            if theirs && self.filter_matches(filter, *seat, Some(*src), id) {
                push_grant(ability, &mut out);
            }
        }
        for (seat, src, ability, filter) in &self.turn_spell_grants {
            if o.zone == Zone::Stack && o.controller == *seat && self.filter_matches(filter, *seat, Some(*src), id) {
                push_grant(ability, &mut out);
            }
        }
        SPELL_GRANTS_BUSY.with(|b| b.set(false));
        out
    }

    /// True while a static on the battlefield causes cards in graveyards to lose all abilities (`Yixlid Jailer`)
    pub fn graveyard_loses_abilities(&self) -> bool {
        self.battlefield.iter().any(|src| {
            self.obj(*src).def.abilities.iter().any(|a| {
                matches!(
                    a,
                    AbilityDef::SimpleStaticAbility { effects, .. }
                        if effects.iter().any(|e| matches!(e, EffectDef::GraveyardCardsLoseAllAbilitiesEffect))
                )
            })
        })
    }

    /// Off-battlefield activated abilities granted to a card in hand or graveyard by battlefield statics
    /// (unearth from `Dregscape Sliver`/`Mishra`/`Sedris`/`Solemn Doomguide`, cycling/typecycling from
    /// `Tectonic Reformation`/`Homing Sliver`/`Jo Grant`/`Rhet-Tomb Mystic`).
    pub fn zone_granted_abilities(&self, id: ObjId) -> Vec<AbilityDef> {
        let o = self.obj(id);
        let mut out = Vec::new();
        match o.zone {
            Zone::Graveyard => {
                if self.graveyard_loses_abilities() {
                    return out;
                }
                for (gid, gzcc, cost) in &self.granted_unearth_eot {
                    if *gid == id && *gzcc == o.zcc {
                        out.push(AbilityDef::GraveyardActivatedAbility {
                            effects: vec![EffectDef::UnearthEffect],
                            cost: vec![crate::card::CostDef::ManaCost { cost: cost.clone() }],
                            targets: Vec::new(),
                            rule: format!(
                                "Unearth {cost} <i>({cost}: Return this card from your graveyard to the \
                                 battlefield. It gains haste. Exile it at the beginning of the next end \
                                 step or if it would leave the battlefield. Unearth only as a sorcery.)</i>"
                            ),
                            sorcery: true,
                            condition: None,
                            zones: Vec::new(),
                        });
                    }
                }
                if self.granted_embalm_eot.contains(&(id, o.zcc)) && !o.def.cost.unpayable {
                    let cost_str = crate::rules::unpaid_text(&o.def.cost);
                    let subtypes: String = o.def.subtypes.iter().map(|s| format!("{s} ")).collect();
                    out.push(AbilityDef::GraveyardActivatedAbility {
                        effects: vec![EffectDef::EmbalmEffect { eternalize: false }],
                        cost: vec![
                            crate::card::CostDef::ManaCost { cost: cost_str.clone() },
                            crate::card::CostDef::ExileSourceFromGraveCost,
                        ],
                        targets: Vec::new(),
                        rule: format!(
                            "Embalm {cost_str} <i>({cost_str}, Exile this card from your graveyard: Create a token \
                             that's a copy of it, except it's a white Zombie {subtypes}with no mana cost. Embalm only \
                             as a sorcery.)</i>"
                        ),
                        sorcery: true,
                        condition: None,
                        zones: Vec::new(),
                    });
                }
                if o.def.is(CardType::Creature)
                    && !o.def.cost.unpayable
                    && self.araumi_encore_eot.contains(&(id, o.zcc))
                {
                    let cost_str = crate::rules::unpaid_text(&o.def.cost);
                    out.push(AbilityDef::GraveyardActivatedAbility {
                        effects: vec![EffectDef::EncoreEffect],
                        cost: vec![
                            crate::card::CostDef::ManaCost { cost: cost_str.clone() },
                            crate::card::CostDef::ExileSourceFromGraveCost,
                        ],
                        targets: Vec::new(),
                        rule: format!(
                            "Encore {cost_str} <i>({cost_str}, Exile this card from your graveyard: For each opponent, \
                             create a token copy that attacks that opponent this turn if able. They gain haste. \
                             Sacrifice them at the beginning of the next end step. Activate only as a sorcery)</i>"
                        ),
                        sorcery: true,
                        condition: None,
                        zones: Vec::new(),
                    });
                }
                for src in self.battlefield.iter() {
                    let s = self.obj(*src);
                    if s.controller != o.owner {
                        continue;
                    }
                    for a in &s.def.abilities {
                        let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                        for e in effects {
                            if let EffectDef::GrantEncoreInGraveyardEffect { filter, generic_mv } = e {
                                if self.filter_matches(filter, s.controller, Some(*src), id)
                                    && (*generic_mv || !o.def.cost.unpayable)
                                {
                                    let cost_str = if *generic_mv {
                                        format!("{{{}}}", o.def.mana_value())
                                    } else {
                                        crate::rules::unpaid_text(&o.def.cost)
                                    };
                                    out.push(AbilityDef::GraveyardActivatedAbility {
                                        effects: vec![EffectDef::EncoreEffect],
                                        cost: vec![
                                            crate::card::CostDef::ManaCost { cost: cost_str.clone() },
                                            crate::card::CostDef::ExileSourceFromGraveCost,
                                        ],
                                        targets: Vec::new(),
                                        rule: format!(
                            "Encore {cost_str} <i>({cost_str}, Exile this card from your graveyard: For each opponent, \
                             create a token copy that attacks that opponent this turn if able. They gain haste. \
                             Sacrifice them at the beginning of the next end step. Activate only as a sorcery)</i>"
                        ),
                                        sorcery: true,
                                        condition: None,
                                        zones: Vec::new(),
                                    });
                                }
                            }
                            if let EffectDef::GrantUnearthInGraveyardEffect { filter, cost } = e {
                                if self.filter_matches(filter, s.controller, Some(*src), id) {
                                    out.push(AbilityDef::GraveyardActivatedAbility {
                                        effects: vec![EffectDef::UnearthEffect],
                                        cost: vec![crate::card::CostDef::ManaCost { cost: cost.clone() }],
                                        targets: Vec::new(),
                                        rule: format!(
                                            "Unearth {cost} <i>({cost}: Return this card from your graveyard to the \
                                             battlefield. It gains haste. Exile it at the beginning of the next end \
                                             step or if it would leave the battlefield. Unearth only as a sorcery.)</i>"
                                        ),
                                        sorcery: true,
                                        condition: None,
                                        zones: Vec::new(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
            Zone::Hand => {
                for src in self.battlefield.iter() {
                    let s = self.obj(*src);
                    for a in &s.def.abilities {
                        let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                        for e in effects {
                            if let EffectDef::GrantNinjutsuHandEffect { cost } = e {
                                if s.controller == o.owner && o.def.is(CardType::Creature) {
                                    out.push(AbilityDef::NinjutsuAbility {
                                        effects: vec![EffectDef::NinjutsuEffect],
                                        cost: vec![
                                            crate::card::CostDef::ManaCost { cost: cost.clone() },
                                            crate::card::CostDef::ReturnAttackerToHandTargetCost,
                                        ],
                                        rule: format!(
                                            "Ninjutsu {cost} <i>({cost} Return an unblocked attacker you control to hand: Put this card onto the battlefield from your hand tapped and attacking.)</i>"
                                        ),
                                    });
                                }
                            }
                            if let EffectDef::GrantCyclingInHandEffect {
                                filter,
                                cost,
                                search_filter,
                                all_players,
                                label,
                            } = e
                            {
                                if (*all_players || s.controller == o.owner)
                                    && self.filter_matches(filter, o.owner, Some(*src), id)
                                {
                                    let eff = match search_filter {
                                        Some(sf) => EffectDef::SearchLibraryEffect {
                                            filter: sf.clone(),
                                            min: 1,
                                            max: 1,
                                            to: crate::card::PutCards::Hand,
                                            optional: false,
                                            target_controller: false,
                                        },
                                        None => EffectDef::DrawCardSourceControllerEffect {
                                            amount: crate::card::Amount::Fixed(1),
                                        },
                                    };
                                    let kind = if label.is_empty() { "Cycling" } else { label.as_str() };
                                    let rule = if search_filter.is_some() {
                                        let kind_noun = kind.strip_suffix("cycling").unwrap_or("card");
                                        format!(
                                            "{kind} {cost} <i>({cost}, Discard this card: Search your library for a \
                                             {kind_noun} card, reveal it, put it into your hand, then shuffle.)</i>"
                                        )
                                    } else {
                                        format!("{kind} {cost} <i>({cost}, Discard this card: Draw a card.)</i>")
                                    };
                                    out.push(AbilityDef::CyclingAbility {
                                        effects: vec![eff],
                                        cost: vec![
                                            crate::card::CostDef::ManaCost { cost: cost.clone() },
                                            crate::card::CostDef::DiscardSourceCost,
                                        ],
                                        targets: Vec::new(),
                                        rule,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            Zone::Battlefield if self.has_type(id, CardType::Creature) => {
                let lost_at = self.abilities_lost_at(id);
                for item in self.stack.iter() {
                    if item.ability.is_some() || item.delayed.is_some() {
                        continue;
                    }
                    let s = self.obj(item.card);
                    let has_torrent = s.def.abilities.iter().any(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, .. } => {
                            effects.iter().any(|e| matches!(e, EffectDef::TorrentOfLavaStaticEffect))
                        }
                        _ => false,
                    });
                    if !has_torrent || lost_at.is_some_and(|at| self.static_at(item.card) < at) {
                        continue;
                    }
                    out.push(AbilityDef::SimpleActivatedAbility {
                        effects: vec![EffectDef::PreventNextDamageFromSourceToSourceEffect {
                            from_id: item.card.0,
                            from_zcc: s.zcc,
                            amount: 1,
                        }],
                        cost: vec![crate::card::CostDef::TapSourceCost],
                        targets: Vec::new(),
                        rule: format!(
                            "{{T}}: Prevent the next 1 damage that would be dealt to {{this}} by {} this turn.",
                            s.def.name
                        ),
                        min_x: 0,
                        cant_be_copied: false,
                        modes: Vec::new(),
                        mode_count: None,
                        may_activate: None,
                    });
                }
            }
            _ => {}
        }
        out
    }

    /// Look up an ability of `id` by index, including any off-battlefield `zone_granted_abilities`
    pub fn ability_at(&self, id: ObjId, index: usize) -> Option<AbilityDef> {
        let o = self.obj(id);
        if let Some(a) = o.def.abilities.get(index) {
            return Some(a.clone());
        }
        let extra = self.zone_granted_abilities(id);
        extra.get(index.saturating_sub(o.def.abilities.len())).cloned()
    }

    /// A card's own abilities and what `spell_grants` gives it (`Card.getAbilities(game)`)
    pub fn card_has(&self, id: ObjId, ability: &AbilityDef) -> bool {
        self.obj(id).has(ability) || self.spell_grants(id).contains(ability)
    }

    /// `BloodSunEffect`: all lands lose all abilities except mana abilities
    pub fn land_loses_non_mana_abilities(&self, id: ObjId) -> bool {
        // (the rare effect first: this is asked for every ability of every permanent, and `has_type` and
        // `abilities_lost_at` each look through the whole battlefield)
        self.obj(id).zone == Zone::Battlefield
            && self.battlefield.iter().any(|&src| {
                let s = self.obj(src);
                !s.phased_out
                    && s.def.abilities.iter().any(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, graveyard: false, .. } => {
                            effects.iter().any(|e| matches!(e, EffectDef::LandsLoseNonManaAbilitiesEffect))
                        }
                        _ => false,
                    })
                    && self.abilities_lost_at(src).is_none()
            })
            && self.has_type(id, CardType::Land)
    }

    pub fn has_ability(&self, id: ObjId, ability: &AbilityDef) -> bool {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield && ability.mana().is_none() && self.land_loses_non_mana_abilities(id) {
            return false;
        }
        if !self.lost_until_eot.is_empty()
            && self.lost_until_eot.iter().any(|(x, z, a, t)| *x == id && *z == o.zcc && a == ability && *t == self.turn)
        {
            return false;
        }
        if !self.lost_until_turn_of.is_empty()
            && self.lost_until_turn_of.iter().any(|(x, z, a, _)| *x == id && *z == o.zcc && a == ability)
        {
            return false;
        }
        if !self.lost_while_on_bf.is_empty()
            && self.lost_while_on_bf.iter().any(|(x, z, a)| *x == id && *z == o.zcc && a == ability)
        {
            return false;
        }
        // an Aura's "enchanted creature loses all abilities" (`LoseAllAbilitiesAttachedEffect`): to Java whatever
        // other statics give it too (Fresh Start on a creature with Cathar's Shield)
        if o.zone == Zone::Battlefield
            && o.lost_abilities.as_ref().is_some_and(|(s, z, _)| {
                let a = self.obj(*s);
                a.zcc == *z
                    && a.zone == Zone::Battlefield
                    && self.attached(*s) == Some(id)
                    && a.def.abilities.iter().any(|b| {
                        match b {
                    // (not what the same static gives it after: Stasis Field's "has defender, and loses all
                    // other abilities", `removeAllAbilities` then `addAbility`)
                    AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| match e {
                        EffectDef::LoseAllAbilitiesAttachedEffect => true,
                        EffectDef::ConditionalContinuousEffect { effect, condition } => {
                            matches!(**effect, EffectDef::LoseAllAbilitiesAttachedEffect)
                                && self.condition_holds(Some(condition), a.controller, *s)
                        }
                        _ => false,
                    }) && !effects.iter().any(
                        |e| matches!(e, EffectDef::GainAbilityAttachedEffect { ability: g, .. } if **g == *ability),
                    ),
                    _ => false,
                }
                    })
            })
        {
            return false;
        }
        // an Aura or Equipment's "enchanted creature loses …", Archetype of Imagination's opponents' creatures
        if o.zone == Zone::Battlefield
            && self.any_static(|g, src, e| match e {
                EffectDef::LoseAbilityAttachedEffect { ability: lost } => {
                    **lost == *ability && g.attached(src) == Some(id)
                }
                // "can't have or gain": after whatever grants it
                EffectDef::CreaturesCantGetOrHaveAbilityEffect { ability: lost, filter } => {
                    **lost == *ability
                        && g.has_type(id, CardType::Creature)
                        && g.filter_matches(filter, g.obj(src).controller, Some(src), id)
                }
                EffectDef::LoseAbilityAllStaticEffect { ability: lost, filter } => {
                    **lost == *ability && g.filter_matches(filter, g.obj(src).controller, Some(src), id)
                }
                _ => false,
            })
            || self.eot_effects.iter().any(|(e, you, src)| match e {
                EffectDef::CreaturesCantGetOrHaveAbilityThisTurnEffect { ability: lost, filter } => {
                    **lost == *ability
                        && self.has_type(id, CardType::Creature)
                        && self.filter_matches(filter, *you, Some(*src), id)
                }
                _ => false,
            })
        {
            return false;
        }
        if o.has(ability) {
            return true;
        }
        // (keyword counters' abilities, unless it lost all abilities)
        if !(o.lost_all != 0 && o.zone == Zone::Battlefield) {
            // an indestructible counter
            if *ability == AbilityDef::IndestructibleAbility && o.counter("indestructible") > 0 {
                return true;
            }
            if *ability == AbilityDef::DeathtouchAbility && o.counter("deathtouch") > 0 {
                return true;
            }
            if *ability == AbilityDef::FlyingAbility && o.counter("flying") > 0 {
                return true;
            }
            // the other keyword counters (122.1b)
            let keyword = match ability {
                AbilityDef::LifelinkAbility => "lifelink",
                AbilityDef::TrampleAbility => "trample",
                AbilityDef::FirstStrikeAbility => "first strike",
                AbilityDef::DoubleStrikeAbility => "double strike",
                AbilityDef::MenaceAbility => "menace",
                AbilityDef::VigilanceAbility => "vigilance",
                AbilityDef::ReachAbility => "reach",
                AbilityDef::HexproofAbility => "hexproof",
                AbilityDef::HasteAbility => "haste",
                AbilityDef::ShadowAbility => "shadow",
                AbilityDef::DecayedAbility => "decayed",
                _ => "",
            };
            if !keyword.is_empty() && o.counter(keyword) > 0 {
                return true;
            }
            // suspected: it has menace (`ApplyStatusEffect`, layer 6 beside the keyword counters)
            if *ability == AbilityDef::MenaceAbility && o.zone == Zone::Battlefield && o.suspected() {
                return true;
            }
        }
        if o.zone != Zone::Battlefield {
            return self.spell_grants(id).contains(ability);
        }
        if self
            .grants
            .iter()
            .chain(self.grants_eoc.iter())
            .chain(self.grants_until_next_eot.iter().map(|(_, _, g)| g))
            .any(|g| g.target == id && g.zcc == o.zcc && g.ability == *ability)
        {
            return true;
        }
        if self.while_tapped_grants.iter().any(|(src, src_zcc, tgt, tgt_zcc, ab)| {
            *tgt == id
                && *tgt_zcc == o.zcc
                && ab == ability
                && self.obj(*src).zone == Zone::Battlefield
                && self.obj(*src).zcc == *src_zcc
                && self.obj(*src).tapped
        }) {
            return true;
        }
        let lost_at = self.abilities_lost_at(id);
        thread_local! {
            static CHECKING_STATIC_SRC: std::cell::RefCell<Vec<ObjId>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let from_static =
            self.battlefield.iter().chain(self.command.iter()).chain(self.graveyard_statics.iter()).any(|src| {
                let s = self.obj(*src);
                let in_gy = s.zone == Zone::Graveyard;
                let ctrl = if in_gy { s.owner } else { s.controller };
                if lost_at.is_some_and(|at| !in_gy && self.static_at(*src) < at) {
                    return false;
                }
                // Guard against self-referential ability-granting statics (e.g., Cavalry Master:
                // "Other creatures you control with flanking have flanking").
                let already = CHECKING_STATIC_SRC.with(|v| v.borrow().contains(src));
                if already {
                    return false;
                }
                CHECKING_STATIC_SRC.with(|v| v.borrow_mut().push(*src));
                let matched = s.def.abilities.iter().any(|a| match a {
                    AbilityDef::SimpleStaticAbility { effects, graveyard, .. } if *graveyard == in_gy => {
                        if s.zone == Zone::Command && s.is_commander && !a.static_works_in_command_zone() {
                            return false;
                        }
                        effects.iter().any(|e| self.static_gives(e, *src, ctrl, id, ability))
                    }
                    _ => false,
                });
                CHECKING_STATIC_SRC.with(|v| {
                    v.borrow_mut().pop();
                });
                matched
            });
        from_static || crate::rules::cards::abilities(self, id, lost_at).contains(ability)
    }

    /// The timestamp of the newest attached Aura's "enchanted creature loses all abilities and is a …"
    /// (`BecomesCreatureAttachedEffect`): layer 6 abilities older static abilities give it are lost with the rest
    pub fn abilities_lost_at(&self, id: ObjId) -> Option<u64> {
        let o = self.obj(id);
        let own = (o.lost_all_at > 0 && o.zone == Zone::Battlefield).then_some(o.lost_all_at);
        let static_lost =
            (o.zone == Zone::Battlefield).then(|| crate::rules::cards::abilities_lost_at(self, id)).flatten();
        let all_lost = if o.zone == Zone::Battlefield {
            thread_local!(static IN_ALL_LOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
            if IN_ALL_LOST.with(|x| x.replace(true)) {
                None
            } else {
                let mut ts: Option<u64> = None;
                for src in self.battlefield.iter() {
                    let s = self.obj(*src);
                    let applies = s.def.abilities.iter().any(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| match e {
                            EffectDef::LoseAllAbilitiesAllStaticEffect { filter } => {
                                self.filter_matches(filter, s.controller, Some(*src), id)
                            }
                            EffectDef::ConditionalContinuousEffect { effect, condition } => matches!(
                                &**effect,
                                EffectDef::LoseAllAbilitiesAllStaticEffect { filter }
                                    if self.condition_holds(Some(condition), s.controller, *src)
                                        && self.filter_matches(filter, s.controller, Some(*src), id)
                            ),
                            _ => false,
                        }),
                        _ => false,
                    });
                    if applies {
                        let at = self.static_at(*src);
                        ts = Some(ts.map_or(at, |t| t.max(at)));
                    }
                }
                IN_ALL_LOST.with(|x| x.set(false));
                ts
            }
        } else {
            None
        };
        let own = own.max(static_lost).max(all_lost);
        if o.becomes_auras.is_empty() {
            return own;
        }
        let auras = o
            .becomes_auras
            .iter()
            .filter(|a| self.attached(**a) == Some(id))
            .filter(|a| {
                self.obj(**a).def.abilities.iter().any(|b| match b {
                    AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| {
                        matches!(e, EffectDef::BecomesCreatureAttachedEffect { lose: Some(l), .. }
                            if matches!(l.as_str(), "ALL" | "ALL_BUT_COLOR" | "ABILITIES" | "ABILITIES_SUBTYPE"))
                    }),
                    _ => false,
                })
            })
            .map(|a| self.obj(*a).attached_at)
            .max();
        auras.max(own)
    }

    /// A permanent's static abilities' timestamp: when it was attached, for an attachment, else when it entered
    pub fn static_at(&self, src: ObjId) -> u64 {
        let s = self.obj(src);
        if self.attached(src).is_some() {
            s.attached_at
        } else {
            s.entered_at
        }
    }

    /// Whether a condition holds for `you`, the controller of `source`. `Kicked` holds only where the kicked spell is
    /// known (`rules::condition_with_kicker`).
    /// The triggered abilities of `sources` that trigger on an event (`fires`: for a source, its controller and its
    /// trigger) and whose intervening "if" holds, in Java's registration order.
    pub fn triggers(
        &self,
        sources: impl IntoIterator<Item = ObjId>,
        mut fires: impl FnMut(&Game, ObjId, Seat, &Trigger) -> bool,
    ) -> Vec<StackItem> {
        let mut fired = Vec::new();
        for src in sources {
            let o = self.obj(src);
            if o.zone == Zone::Graveyard && self.graveyard_loses_abilities() {
                continue;
            }
            // one that left in the same action: the abilities and controller it had
            let in_lookback = o.zone != Zone::Battlefield && self.lookback.contains(&src);
            let lki = o.lki_def.as_ref().filter(|_| in_lookback);
            let ctrl = if in_lookback { o.lki_controller.unwrap_or(o.controller) } else { o.controller };
            // if a battlefield permanent lost all abilities (e.g. Humility), skip its base/printed abilities while
            // keeping any granted abilities added by `refresh_becomes` with a newer timestamp
            let lost_base = if o.zone == Zone::Battlefield && self.abilities_lost_at(src).is_some() {
                Some(o.land_type_base.as_ref().map_or(o.def.abilities.len(), |(b, _, _)| b.abilities.len()))
            } else {
                None
            };
            let land_lost_non_mana = o.zone == Zone::Battlefield && self.land_loses_non_mana_abilities(src);
            for (i, a) in lki.unwrap_or(&o.def).abilities.iter().enumerate() {
                if lost_base.is_some_and(|n| i < n)
                    || (land_lost_non_mana && a.mana().is_none())
                    || (o.zone == Zone::Command && o.is_commander && !a.trigger_works_in_command_zone())
                {
                    continue;
                }
                if let Some(t) = a.trigger() {
                    let hit = match t {
                        Trigger::Or { ts } => ts.iter().any(|x| fires(self, src, ctrl, x)),
                        _ => fires(self, src, ctrl, t),
                    };
                    if hit
                        && self.condition_holds(a.intervening_if(), ctrl, src)
                        && self.condition_holds(a.trigger_condition(), ctrl, src)
                    {
                        // snapshot the source's face so later copy/transform effects on the source do not alter or
                        // blank an already-triggered ability on the stack (CR 113.7a, Volrath, Wayward Disciple)
                        let def = Some(Arc::clone(lki.unwrap_or(&o.def)));
                        // a card's delayed trigger: its source's, pointing where the ability that made it did
                        if let Some(dt) = self.delayed_triggers.iter().find(|t| t.holder == src) {
                            fired.push(StackItem {
                                ability: Some((i, dt.source.1)),
                                def: Some(o.def.clone()),
                                from_delayed: Some(src),
                                targets: dt.targets.clone(),
                                target_zcc: dt.target_zcc.clone(),
                                ..StackItem::spell(dt.source.0, o.controller)
                            });
                            continue;
                        }
                        let attached_source =
                            o.granted_attachments.iter().find(|(k, _, _)| *k == i).map(|&(_, s, z)| (s, z));
                        fired.push(StackItem {
                            ability: Some((i, o.zcc)),
                            def,
                            attached_source,
                            source_transform_count: (o.zone == Zone::Battlefield).then_some(o.transform_count),
                            kicked: o.kicked,
                            kicked_costs: o.kicked_costs.clone(),
                            ..StackItem::spell(src, ctrl)
                        });
                    }
                }
            }
            // triggered abilities granted by Layer 6 static handlers (`Dire Flail // Dire Blunderbuss`, etc.)
            if o.zone == Zone::Battlefield {
                let extra = crate::rules::cards::abilities(self, src, self.abilities_lost_at(src));
                for a in extra {
                    if let Some(t) = a.trigger() {
                        let hit = match t {
                            Trigger::Or { ts } => ts.iter().any(|x| fires(self, src, o.controller, x)),
                            _ => fires(self, src, o.controller, t),
                        };
                        if hit
                            && self.condition_holds(a.intervening_if(), o.controller, src)
                            && self.condition_holds(a.trigger_condition(), o.controller, src)
                        {
                            let mut d = (**lki.unwrap_or(&o.def)).clone();
                            let idx = d.abilities.len();
                            d.abilities.push(a);
                            fired.push(StackItem {
                                ability: Some((idx, o.zcc)),
                                def: Some(Arc::new(d)),
                                ..StackItem::spell(src, o.controller)
                            });
                        }
                    }
                }
                let exalted = o.counter("exalted");
                if exalted > 0 && o.lost_all == 0 {
                    let trigger = Trigger::AttacksAloneAll {
                        filter: Filter(vec![
                            Pred::Type { t: CardType::Creature },
                            Pred::Controller { who: "you".to_string() },
                        ]),
                        player: false,
                    };
                    if fires(self, src, o.controller, &trigger) {
                        let a = AbilityDef::TriggeredAbility {
                            on: trigger,
                            effects: vec![EffectDef::BoostTargetEffect {
                                power: Amount::Fixed(1),
                                toughness: Amount::Fixed(1),
                                duration: Duration::EndOfTurn,
                            }],
                            targets: Vec::new(),
                            optional: false,
                            condition: None,
                            trigger_condition: None,
                            set_target_pointer: true,
                            set_target_pointer_player: false,
                            limit_per_turn: None,
                            once_each_turn: false,
                            modes: Vec::new(),
                            mode_count: None,
                            that_player_controls: false,
                            that_player_name: None,
                            that_player_owned: false,
                            check: None,
                            rule: "exalted <i>(Whenever a creature you control attacks alone, that creature gets +1/+1 until end of turn.)</i>".to_string(),
                        };
                        let mut d = (**lki.unwrap_or(&o.def)).clone();
                        let idx = d.abilities.len();
                        d.abilities.push(a);
                        let d = Arc::new(d);
                        for _ in 0..exalted {
                            fired.push(StackItem {
                                ability: Some((idx, o.zcc)),
                                def: Some(Arc::clone(&d)),
                                ..StackItem::spell(src, o.controller)
                            });
                        }
                    }
                }
            }
        }
        let mut fired = self.additional_triggers(fired);
        fired.sort_by_key(|t| self.trigger_key(t));
        fired
    }

    /// `NumberOfTriggersEvent`: each trigger once more for each `AdditionalTriggersEffect` that applies to it, the
    /// copies next to it; with two or more applying, its controller is asked their order (the answers change nothing)
    fn additional_triggers(&self, fired: Vec<StackItem>) -> Vec<StackItem> {
        if fired.is_empty()
            || !(self.any_static(|_, _, e| matches!(e, EffectDef::AdditionalTriggersEffect { .. }))
                || crate::rules::cards::any_replacement(self, crate::rules::cards::EventType::NumberOfTriggers))
        {
            return fired;
        }
        let mut out = Vec::with_capacity(fired.len());
        for t in fired {
            let mut n = 0;
            self.any_static(|g, src, e| {
                if let EffectDef::AdditionalTriggersEffect { source, entered, died, condition, on_battlefield } = e {
                    let you = g.obj(src).controller;
                    let caused = |f: &Option<Filter>, dying: bool| match f {
                        None => true,
                        Some(f) => match g.trigger_cause {
                            Some(TriggerCause::Entered(id)) if !dying => g.filter_matches(f, you, Some(src), id),
                            Some(TriggerCause::Died(id)) if dying => g.filter_matches(f, you, Some(src), id),
                            _ => false,
                        },
                    };
                    if t.controller == you
                        && (!*on_battlefield || g.obj(t.card).zone == Zone::Battlefield)
                        && source.as_ref().is_none_or(|f| g.filter_matches(f, you, Some(src), t.card))
                        && caused(entered, false)
                        && caused(died, true)
                        && g.condition_holds(condition.as_ref(), you, src)
                    {
                        n += 1;
                    }
                }
                false
            });
            // static handlers' (`card_statics.rs`): each adds one
            n += crate::rules::cards::extra_triggers(self, &t);
            for _ in 1..n {
                self.owed_replacement_choices.borrow_mut().push(t.controller);
            }
            for _ in 0..n {
                out.push(t.clone());
            }
            out.push(t);
        }
        out
    }

    /// Pelt Collector's triggers on `id` entering or dying: each remembers `id`'s power, and fires only if it's
    /// greater than its source's
    pub fn pelt_collector(&self, mut fired: Vec<StackItem>, id: ObjId) -> Vec<StackItem> {
        let power = self.power_toughness(id).0;
        for t in fired.iter_mut() {
            if self.trigger_of(t) == Some(&Trigger::PeltCollector) {
                t.lki_power = Some(power);
            }
        }
        fired.retain(|t| self.pelt_holds(t));
        fired
    }

    pub fn trigger_of<'a>(&'a self, t: &'a StackItem) -> Option<&'a Trigger> {
        t.ability.and_then(|(i, _)| self.item_def(t).abilities.get(i)).and_then(|a| a.trigger())
    }

    /// `DISCARDED_CARDS`, once for the cards each player discarded together: "whenever you discard one or more
    /// cards", X the number of them of the filter
    pub fn discarded_cards(&mut self) {
        let batch = std::mem::take(&mut self.discarded);
        for (_, c) in &batch {
            let at = (*c, self.obj(*c).zcc);
            if !self.discarded_this_turn.contains(&at) {
                self.discarded_this_turn.push(at);
            }
        }
        let mut seats: Vec<Seat> = Vec::new();
        for (s, _) in &batch {
            if !seats.contains(s) {
                seats.push(*s);
            }
        }
        for seat in seats {
            self.watch.discard_batches.push(seat);
            let cards: Vec<ObjId> = batch.iter().filter(|(s, _)| *s == seat).map(|(_, c)| *c).collect();
            let sources = self.trigger_sources();
            let fired = self.triggers(sources, |g, src, you, t| match t {
                Trigger::DiscardsOneOrMore { filter, any_player } => {
                    (you == seat || *any_player) && cards.iter().any(|c| g.filter_matches(filter, you, Some(src), *c))
                }
                _ => false,
            });
            for mut t in fired {
                if let Some(Trigger::DiscardsOneOrMore { filter, .. }) = self.trigger_of(&t) {
                    let you = t.controller;
                    t.x = cards.iter().filter(|c| self.filter_matches(filter, you, Some(t.card), **c)).count() as i32;
                    // the cards discarded that are in the graveyard, as they are there (`DiscardedCardsEvent`,
                    // `retainZone(Zone.GRAVEYARD)`: Toluz's "exile them"), for a handler to read
                    t.batch = cards
                        .iter()
                        .filter(|c| self.obj(**c).zone == Zone::Graveyard)
                        .map(|c| (*c, self.obj(*c).zcc, Zone::Hand))
                        .collect();
                }
                self.pending.push(t);
            }
        }
    }

    /// The card face a spell or ability comes from (an ability keeps the face it came from)
    pub fn item_def<'a>(&'a self, t: &'a StackItem) -> &'a Arc<CardDef> {
        if let Some(d) = &t.def {
            return d;
        }
        let o = self.obj(t.card);
        if let Some((i, zcc)) = t.ability {
            if o.face_down && (o.zcc != zcc || i >= o.def.abilities.len()) {
                if let Some(up) = &o.face_up {
                    return up;
                }
            }
        }
        &o.def
    }

    /// Pelt Collector's intervening "if": the creature's power is greater than its source's (still on the
    /// battlefield)
    /// A card's own trigger class's check (`src/cards/`, `Handler::trigger`), on a waiting or resolving trigger
    /// whose event details (`entering`, its target pointer) are set
    pub fn trigger_check_holds(&self, t: &StackItem) -> bool {
        match t.ability.and_then(|(i, _)| self.item_def(t).abilities.get(i)) {
            Some(AbilityDef::TriggeredAbility { check: Some(h), .. }) => h.f()(self, t),
            _ => true,
        }
    }

    pub fn pelt_holds(&self, t: &StackItem) -> bool {
        if self.trigger_of(t) != Some(&Trigger::PeltCollector) {
            return true;
        }
        let o = self.obj(t.card);
        let here = o.zone == Zone::Battlefield && t.ability.is_some_and(|(_, zcc)| zcc == o.zcc);
        here && t.lki_power.unwrap_or(0) > self.power_toughness(t.card).0
    }

    /// `who` ("you", "opponent", "any") of a trigger, for its controller `you` and the player `seat` it's about.
    /// The permanent an Aura is attached to, while it's still that object on the battlefield.
    /// `Permanent.addAttachment`: attached, after what's attached already
    /// The next timestamp (Java's `ContinuousEffects.setOrder`)
    pub fn timestamp(&mut self) -> u64 {
        self.attach_clock += 1;
        self.attach_clock
    }

    pub fn unattach(&mut self, id: ObjId) {
        let Some((to, zcc)) = self.obj_mut(id).attached_to.take() else {
            return;
        };
        if self.obj(id).zone == Zone::Battlefield {
            let fired = self.triggers([id], |_, _, _, t| matches!(t, Trigger::Unattached));
            for mut t in fired {
                t.targets = vec![vec![Target::Obj(to)]];
                t.target_zcc = vec![vec![zcc]];
                self.pending.push(t);
            }
        }
    }

    pub fn attach_to(&mut self, id: ObjId, to: ObjId, zcc: u32) {
        // CardImpl.addAttachment: re-attaching to the same permanent is a no-op (keeps `attached_at`).
        if self.obj(id).attached_to == Some((to, zcc)) || id == to {
            return;
        }
        if self.obj(id).attached_to.is_some() {
            self.unattach(id);
        }
        let at = self.timestamp();
        let key = (1 << 40) + self.objs.len() as u64;
        let o = self.obj_mut(id);
        o.attached_to = Some((to, zcc));
        o.attached_to_player = None;
        o.attached_at = at;
        o.attached_key = key;
        if self.events.is_some() {
            let player = Some(self.obj(id).controller);
            self.record(GameEvent {
                source: Some(id),
                target: Some(Target::Obj(to)),
                player,
                ..GameEvent::new(EventKind::Attached)
            });
        }
        let att_controller = self.obj(id).controller;
        let sources = self.trigger_sources();
        let fired = self.triggers(sources, |g, src, you, t| match t {
            Trigger::Attached { who, source_only } => {
                if *source_only {
                    src == id && g.has_type(to, CardType::Creature)
                } else {
                    who.is_empty() || Game::whose(who, you, att_controller)
                }
            }
            Trigger::AuraAttached => src == to && g.has_subtype(id, "Aura"),
            _ => false,
        });
        for mut t in fired {
            t.entering = Some(id);
            t.targets = vec![vec![Target::Obj(to)]];
            t.target_zcc = vec![vec![zcc]];
            self.pending.push(t);
        }
    }

    /// The player this Aura is attached to while it's on the battlefield.
    pub fn attached_player(&self, id: ObjId) -> Option<Seat> {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield {
            o.attached_to_player
        } else {
            None
        }
    }

    /// Attach an Aura (e.g. a Curse) to a player.
    pub fn attach_to_player(&mut self, id: ObjId, seat: Seat) {
        // PlayerImpl.addAttachment: re-attaching to the same player is a no-op (keeps `attached_at`).
        if self.obj(id).attached_to_player == Some(seat) {
            return;
        }
        let at = self.timestamp();
        let key = (1 << 40) + self.objs.len() as u64;
        let o = self.obj_mut(id);
        o.attached_to = None;
        o.attached_to_player = Some(seat);
        o.attached_at = at;
        o.attached_key = key;
        if self.events.is_some() {
            let player = Some(self.obj(id).controller);
            self.record(GameEvent {
                source: Some(id),
                target: Some(Target::Player(seat)),
                player,
                ..GameEvent::new(EventKind::Attached)
            });
        }
    }

    /// the permanents attached to `id`
    pub fn attachments(&self, id: ObjId) -> impl Iterator<Item = ObjId> + '_ {
        self.battlefield.iter().copied().filter(move |a| self.attached(*a) == Some(id))
    }

    pub fn attached(&self, aura: ObjId) -> Option<ObjId> {
        let (to, zcc) = self.obj(aura).attached_to?;
        let o = self.obj(to);
        (o.zone == Zone::Battlefield && o.zcc == zcc).then_some(to)
    }

    /// Where a waiting trigger is in Java's trigger order: `GameState.handleEvent` checks delayed triggers first, in
    /// the order they were created, then every object's own (or for an ability a Class level added, after every
    /// object's own, in the order the levels were gained)
    pub fn trigger_key(&self, t: &StackItem) -> (u8, u64) {
        // a card's delayed trigger: `GameState.handleEvent` checks `delayed.checkTriggers` before
        // `triggers.checkTriggers`, in the order they were created
        if let Some(h) = t.from_delayed {
            let k = self.delayed_triggers.iter().position(|d| d.holder == h).unwrap_or(0);
            return (0, k as u64);
        }
        (1, self.trigger_key_object(t))
    }

    fn trigger_key_object(&self, t: &StackItem) -> u64 {
        let o = self.obj(t.card);
        if let Some((i, _)) = t.ability {
            if let Some(crate::card::Condition::ClassLevel { n }) =
                o.def.abilities.get(i).and_then(|a| a.trigger_condition())
            {
                if let Some((_, k)) = o.class_gained.iter().find(|(l, _)| l == n) {
                    return *k;
                }
            }
            // max speed's triggered ability: `MaxSpeedAbilityEffect` adds it to the permanent as the continuous
            // effects apply, so it waits after every object's own (Zahur's dies trigger after Nesting Bot's)
            if let Some(crate::card::Condition::MaxSpeed) = o.def.abilities.get(i).and_then(|a| a.trigger_condition()) {
                return (1 << 39) + o.trigger_order.min(1 << 38);
            }
            // a triggered ability an Aura or Equipment gives it (`GainAbilityAttachedEffect`): registered as the effect
            // applies, after the objects there were as it was attached (Hunter's Axe's "whenever this creature
            // attacks" after Hunter's Talent's level 2 "whenever you attack" from before)
            if let Some(a) = o.def.abilities.get(i) {
                let given = self
                    .attachments(t.card)
                    .filter(|s| {
                        self.obj(*s).def.abilities.iter().any(|x| {
                            matches!(x, crate::card::AbilityDef::SimpleStaticAbility { effects, .. }
                                if effects.iter().any(|e| matches!(e, crate::card::EffectDef::GainAbilityAttachedEffect { ability, .. } if **ability == *a)))
                        })
                    })
                    .map(|s| self.obj(s).attached_key)
                    .min();
                if let Some(k) =
                    given.filter(|_| o.land_type_base.as_ref().is_some_and(|(b, _, _)| !b.abilities.contains(a)))
                {
                    return k;
                }
            }
            // a triggered ability an effect gave it (`GainAbilityTargetEffect`): Java registers it as the effect
            // applies, after every object's own (Fake Your Own Death's dies trigger after Vat of Rebirth's)
            if let (Some((base, _, gave)), Some(a)) = (&o.land_type_base, o.def.abilities.get(i)) {
                if gave.contains(a) && !base.abilities.contains(a) {
                    if let Some(k) = self.grants.iter().position(|g| g.target == t.card && g.ability == *a) {
                        return (1 << 40) + k as u64;
                    }
                }
            }
        }
        // a mutated permanent's abilities from its merged cards: added again under new ids each time the game resets
        // its permanents (`PermanentImpl.applyMutate`), after every other card's, in battlefield order; its own
        // card's keep their place
        if let (Some(base), Some((i, _))) = (&o.merge_base, t.ability) {
            if i >= base.abilities.len() {
                if let Some(k) = self.battlefield.iter().position(|b| *b == t.card) {
                    return (3 << 32) + k as u64;
                }
            }
        }
        // a transformed permanent's abilities are its back face's, added again under new ids each time the game
        // resets its permanents, so they wait after every other card's, in battlefield order (`PermanentCard.reset`)
        // (a modal double-faced card cast as its nonland back keeps that half's registration, from when the cards
        // loaded: Sword of the Realms' trigger waits before a later token's)
        let cast_back =
            o.front.as_ref().and_then(|f| f.back.as_ref()).is_some_and(|b| !b.is(crate::card::CardType::Land))
                && !o.transformed_in_place;
        if o.front.is_some() && !o.token && !cast_back {
            if let Some(i) = self.battlefield.iter().position(|b| *b == t.card) {
                return (3 << 32) + i as u64;
            }
        }
        o.trigger_order
    }

    /// Whether a static ability's effect on the battlefield matches (for effects that apply to the whole game).
    /// Keeps a game event, while they're kept
    /// `seat`'s pool payment: (manual, unrestricted); see `pool_modes`
    pub fn pool_mode(&self, seat: Seat) -> (bool, bool) {
        let bits = self.pool_modes.load(std::sync::atomic::Ordering::Relaxed) >> (2 * seat);
        (bits & 1 != 0, bits & 2 != 0)
    }

    pub fn set_pool_mode(&self, seat: Seat, manual: bool, unrestricted: bool) {
        use std::sync::atomic::Ordering;
        let mask = 3u32 << (2 * seat);
        let bits = (u32::from(manual) | (u32::from(unrestricted) << 1)) << (2 * seat);
        // the seat's two bits: cleared, then set (only the host's thread writes them)
        self.pool_modes.fetch_and(!mask, Ordering::Relaxed);
        self.pool_modes.fetch_or(bits, Ordering::Relaxed);
    }

    pub fn record(&mut self, mut event: GameEvent) {
        event.turn = self.turn;
        if let Some(events) = self.events.as_mut() {
            events.push(event);
        }
    }

    /// The printing a card was put in its deck as (`SET:number`, optionally `:imageNumber`): its views show it
    pub fn set_printing(&mut self, id: ObjId, printing: &str) {
        let all = Arc::make_mut(&mut self.printings);
        if all.len() <= id.0 as usize {
            all.resize(id.0 as usize + 1, String::new());
        }
        all[id.0 as usize] = printing.to_string();
    }

    /// The printing set with `set_printing`: its set code, collector number and image number, if any
    pub fn printing(&self, id: ObjId) -> Option<(&str, &str, Option<u32>)> {
        let p = self.printings.get(id.0 as usize).filter(|p| !p.is_empty())?;
        let mut parts = p.splitn(3, ':');
        let set = parts.next()?;
        let number = parts.next()?;
        Some((set, number, parts.next().and_then(|n| n.parse().ok())))
    }

    /// Whether `seat` may play `id` now by an effect that made it playable (`may_play`, with its end)
    pub fn may_play_now(&self, id: ObjId, seat: Seat) -> bool {
        let o = self.obj(id);
        // a prepared copy: its permanent's controller casts it (`PrepareCastFromExileEffect`), whoever made it
        let caster = |p: Seat| match o.prepared_for {
            Some((perm, zcc)) if self.obj(perm).zone == Zone::Battlefield && self.obj(perm).zcc == zcc => {
                self.obj(perm).controller
            }
            _ => p,
        };
        o.may_play.is_some_and(|(p, t)| {
            caster(p) == seat
                && (self.turn < t
                    || (self.turn == t
                        && !(o.may_play_end_step && matches!(self.step, Some(Step::EndTurn | Step::Cleanup)))))
        }) && o.may_play_while.is_none_or(|(src, zcc)| {
            let s = self.obj(src);
            s.zone == Zone::Battlefield && s.zcc == zcc && s.controller == seat
        }) && o.chiss_goria_affinity.is_none_or(|(cg_src, _, cg_turn)| {
            cg_turn != self.turn
                || (!self.chiss_goria_cast_used.contains(&(cg_src, cg_turn)) && o.def.is(CardType::Artifact))
        }) && o.may_play_if.is_none_or(|f| f(self, seat))
            || (o.zone == Zone::Exile && o.ice_cauldron_castable == Some(seat))
            || (o.zone == Zone::Exile && o.opp_agent_playable == Some(seat))
            || (o.zone == Zone::Exile && o.shared_fate_for == Some(seat))
            || (o.zone == Zone::Hand && self.sen_triplets_eot.contains(&(seat, o.owner)))
            || (o.zone == Zone::Library
                && self.xanathar_eot.contains(&(seat, o.owner))
                && self.player(o.owner).library.first() == Some(&id))
            || (o.zone == Zone::Exile
                && self.active == Some(seat)
                && o.exiled_with.is_some_and(|(src, sz)| {
                    self.obj(src).zone == Zone::Battlefield
                        && self.obj(src).zcc == sz
                        && !self.share_spoils_used.contains(&(src, sz, seat))
                        && self.obj(src).def.abilities.iter().any(|a| match a {
                            AbilityDef::SimpleStaticAbility { effects, .. } => {
                                effects.iter().any(|e| matches!(e, EffectDef::ShareTheSpoilsPlayEffect))
                            }
                            _ => false,
                        })
                }))
            || (o.zone == Zone::Exile
                && self.active == Some(seat)
                && o.exiled_with.is_some_and(|(src, sz)| {
                    self.obj(src).zone == Zone::Battlefield
                        && self.obj(src).zcc == sz
                        && self.obj(src).controller == seat
                        && self.obj(src).def.abilities.iter().any(|a| match a {
                            AbilityDef::SimpleStaticAbility { effects, .. } => {
                                effects.iter().any(|e| matches!(e, EffectDef::TemporalAnchorPlayExiledEffect))
                            }
                            _ => false,
                        })
                }))
            || (o.zone == Zone::Exile
                && o.exiled_with.is_some_and(|(src, sz)| {
                    self.obj(src).zone == Zone::Battlefield
                        && self.obj(src).zcc == sz
                        && self.obj(src).controller == seat
                        && self.obj(src).def.abilities.iter().any(|a| match a {
                            AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| {
                                matches!(
                                    e,
                                    EffectDef::KheruPlayExiledEffect | EffectDef::ColfenorsPlansPlayExiledEffect
                                )
                            }),
                            _ => false,
                        })
                }))
            || (o.zone == Zone::Exile
                && !o.def.is(CardType::Creature)
                && o.counter("fetch") > 0
                && self.any_static(|g, src, e| {
                    matches!(e, EffectDef::HaldanCastFromExileEffect) && g.obj(src).controller == seat
                }))
    }

    pub fn any_static(&self, mut f: impl FnMut(&Game, ObjId, &EffectDef) -> bool) -> bool {
        self.battlefield.iter().any(|src| {
            self.obj(*src).def.abilities.iter().any(|a| match a {
                AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| f(self, *src, e)),
                _ => false,
            })
        }) || self
            .grants
            .iter()
            .chain(self.grants_eoc.iter())
            .chain(self.grants_until_next_eot.iter().map(|(_, _, g)| g))
            .any(|g| match &g.ability {
                // a static ability a resolved effect gave a permanent (backup's)
                AbilityDef::SimpleStaticAbility { effects, .. } => {
                    let o = self.obj(g.target);
                    o.zone == Zone::Battlefield && o.zcc == g.zcc && effects.iter().any(|e| f(self, g.target, e))
                }
                _ => false,
            })
    }

    /// `any_static` for the command zone: the static abilities of emblems (and Eminence commanders)
    pub fn command_static(&self, mut f: impl FnMut(&Game, ObjId, &EffectDef) -> bool) -> bool {
        self.command.iter().any(|src| {
            let s = self.obj(*src);
            s.def.abilities.iter().any(|a| match a {
                AbilityDef::SimpleStaticAbility { effects, .. } => {
                    if s.is_commander && !a.static_works_in_command_zone() {
                        return false;
                    }
                    effects.iter().any(|e| f(self, *src, e))
                }
                _ => false,
            })
        })
    }

    /// Whether a static ability of an attached Aura says `id` can't attack or block.
    /// Lovestruck Beast's restriction: it can't attack while its controller has no 1/1 creature
    pub fn cant_attack_alone(&self, id: ObjId) -> bool {
        let you = self.obj(id).controller;
        self.any_static(|g, src, e| {
            src == id
                && matches!(e, EffectDef::LovestruckBeastEffect)
                && !g.battlefield.iter().any(|c| {
                    let o = g.obj(*c);
                    o.controller == you && g.has_type(*c, CardType::Creature) && g.power_toughness(*c) == (1, 1)
                })
        })
    }

    /// `checkAttackRequirements`: it attacks each combat if able
    /// Get a turn-scoped per-card watcher value (defaults to 0).
    #[allow(dead_code)]
    pub fn get_turn_watch(&self, key: &str, obj: ObjId) -> i32 {
        self.watch.card_watch.iter().find(|(k, o, _)| k == key && *o == obj).map_or(0, |(_, _, v)| *v)
    }

    /// Increment a turn-scoped per-card watcher value by `delta`.
    #[allow(dead_code)]
    pub fn inc_turn_watch(&mut self, key: &str, obj: ObjId, delta: i32) {
        if let Some(e) = self.watch.card_watch.iter_mut().find(|(k, o, _)| k == key && *o == obj) {
            e.2 += delta;
        } else {
            self.watch.card_watch.push((key.to_string(), obj, delta));
        }
    }

    /// Set a turn-scoped per-card watcher value.
    #[allow(dead_code)]
    pub fn set_turn_watch(&mut self, key: &str, obj: ObjId, val: i32) {
        if let Some(e) = self.watch.card_watch.iter_mut().find(|(k, o, _)| k == key && *o == obj) {
            e.2 = val;
        } else {
            self.watch.card_watch.push((key.to_string(), obj, val));
        }
    }

    /// Get a game-scoped per-card watcher value (defaults to 0).
    #[allow(dead_code)]
    pub fn get_game_watch(&self, key: &str, obj: ObjId) -> i32 {
        self.game_watch.iter().find(|(k, o, _)| k == key && *o == obj).map_or(0, |(_, _, v)| *v)
    }

    /// Increment a game-scoped per-card watcher value by `delta`.
    #[allow(dead_code)]
    pub fn inc_game_watch(&mut self, key: &str, obj: ObjId, delta: i32) {
        if let Some(e) = self.game_watch.iter_mut().find(|(k, o, _)| k == key && *o == obj) {
            e.2 += delta;
        } else {
            self.game_watch.push((key.to_string(), obj, delta));
        }
    }

    /// Set a game-scoped per-card watcher value.
    #[allow(dead_code)]
    pub fn set_game_watch(&mut self, key: &str, obj: ObjId, val: i32) {
        if let Some(e) = self.game_watch.iter_mut().find(|(k, o, _)| k == key && *o == obj) {
            e.2 = val;
        } else {
            self.game_watch.push((key.to_string(), obj, val));
        }
    }

    /// Every player currently goading `id` (from temporary goad, until-source-leaves, or permanent goad).
    pub fn goaders_of(&self, id: ObjId) -> Vec<Seat> {
        let zcc = self.obj(id).zcc;
        let mut out: Vec<Seat> = Vec::new();
        let mut push_unique = |s: Seat| {
            if !out.contains(&s) {
                out.push(s);
            }
        };
        for &(t, z, goader) in &self.goaded {
            if t == id && z == zcc {
                push_unique(goader);
            }
        }
        for &(t, z, goader) in &self.goaded_forever {
            if t == id && z == zcc {
                push_unique(goader);
            }
        }
        for &(t, tz, src, sz, goader) in &self.goaded_until_source_leaves {
            if t == id && tz == zcc && self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == sz {
                push_unique(goader);
            }
        }
        out
    }

    pub fn must_attack(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.def.abilities.iter().any(|a| match a {
            AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| match e {
                EffectDef::AttacksIfAbleSourceEffect { condition } => {
                    self.condition_holds(condition.as_ref(), o.controller, id)
                }
                _ => false,
            }),
            _ => false,
        }) || self.any_static(|g, src, e| match e {
            EffectDef::AttacksIfAbleAllEffect { filter, this_turn: false } => {
                g.filter_matches(filter, g.obj(src).controller, Some(src), id)
            }
            // one a resolved effect gave it (Legion Warboss's token)
            EffectDef::AttacksIfAbleSourceEffect { condition } => {
                src == id && g.condition_holds(condition.as_ref(), g.obj(src).controller, src)
            }
            EffectDef::AttacksIfAbleAttachedEffect | EffectDef::GoadAttachedEffect => g.attached(src) == Some(id),
            EffectDef::GoadAllEffect { filter } => g.filter_matches(filter, g.obj(src).controller, Some(src), id),
            _ => false,
        }) || crate::rules::cards::must_attack(self, id)
            || self.goaded.iter().any(|(t, z, _)| *t == id && *z == o.zcc)
            || self.goaded_forever.iter().any(|(t, z, _)| *t == id && *z == o.zcc)
            || self.goaded_until_source_leaves.iter().any(|&(t, tz, src, sz, _)| {
                t == id && tz == o.zcc && self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == sz
            })
            || self.eot_effects.iter().any(|(e, you, src)| match e {
                // "attack this turn if able" (Bident of Thassa): `AttackedThisTurnWatcher`'s creatures are done
                EffectDef::AttacksIfAbleAllEffect { filter, this_turn: true } => {
                    self.filter_matches(filter, *you, Some(*src), id) && !self.attacked_this_turn.contains(&(id, o.zcc))
                }
                _ => false,
            })
            || self.requirements.iter().any(|r| r.kind == RequirementKind::Attacks && r.obj == (id, self.obj(id).zcc))
            || self
                .attacks_if_able_next
                .iter()
                .any(|(you, filter, src)| self.filter_matches(filter, *you, Some(*src), id))
            || (self.active_must_attack_eot && self.active == Some(o.controller))
            || self.gideon_must_attack.iter().any(|&(opp, gid, gz, created)| {
                opp == o.controller
                    && self.active == Some(opp)
                    && self.turn > created
                    && self.obj(gid).zone == Zone::Battlefield
                    && self.obj(gid).zcc == gz
            })
    }

    pub fn cant_attack_or_block(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if self.eot_effects.iter().any(|(e, you, src)| match e {
            EffectDef::CantAttackBlockAllEffect { filter, .. } => self.filter_matches(filter, *you, Some(*src), id),
            _ => false,
        }) || self.any_static(|g, src, e| match e {
            EffectDef::CantAttackBlockAllEffect { filter, duration: Duration::WhileOnBattlefield } => {
                g.filter_matches(filter, g.obj(src).controller, Some(src), id)
            }
            _ => false,
        }) {
            return true;
        }
        if self.cant_attack_block_while_controlled.iter().any(|(t, tz, src, sz, ctrl)| {
            *t == id
                && *tz == o.zcc
                && self.obj(*src).zone == Zone::Battlefield
                && self.obj(*src).zcc == *sz
                && self.obj(*src).controller == *ctrl
        }) {
            return true;
        }
        if self.any_static(|g, src, e| {
            matches!(e, EffectDef::IgnoreableAuraRestrictionEffect)
                && g.attached(src) == Some(id)
                && !g.ignored_sources_eot.contains(&(src, g.obj(src).zcc, o.controller))
        }) {
            return true;
        }
        if o.def.abilities.iter().any(|a| match a {
            AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| match e {
                EffectDef::CantAttackBlockUnlessConditionSourceEffect { condition } => {
                    !self.condition_holds(Some(condition), o.controller, id)
                }
                _ => false,
            }),
            _ => false,
        }) {
            return true;
        }
        self.battlefield.iter().any(|src| {
            self.attached(*src) == Some(id)
                && self.obj(*src).def.abilities.iter().any(|a| match a {
                    AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| match e {
                        EffectDef::CantAttackBlockAttachedEffect | EffectDef::CantBlockAttackActivateAttachedEffect => {
                            true
                        }
                        EffectDef::ConditionalContinuousEffect { effect, condition } => {
                            matches!(
                                &**effect,
                                EffectDef::CantAttackBlockAttachedEffect
                                    | EffectDef::CantBlockAttackActivateAttachedEffect
                            ) && self.condition_holds(Some(condition), self.obj(*src).controller, *src)
                        }
                        _ => false,
                    }),
                    _ => false,
                })
        })
    }

    /// What triggered abilities can come from: permanents, then emblems.
    /// the card cast with flashback: its own, or the one it gained this turn for its mana cost
    pub fn flashback_def(&self, id: ObjId) -> Option<CardDef> {
        self.flashbacks(id).into_iter().next().map(|(_, f)| f)
    }

    /// Every flashback the card has, with Java's ability index, and the card as cast with it: its own
    /// `FlashbackAbility`, then the one it gained this turn for its mana cost (`GainFlashbackTargetEffect`: an ability
    /// of the card's state, after its own, so Java offers both — Stingcaster Mage on Duel Tactics)
    pub fn flashbacks(&self, id: ObjId) -> Vec<(usize, CardDef)> {
        let o = self.obj(id);
        let mut out = Vec::new();
        if o.zone == Zone::Graveyard && self.graveyard_loses_abilities() {
            return out;
        }
        if let Some(mut f) = o.def.flashback() {
            let k = o.def.abilities.iter().position(|a| matches!(a, AbilityDef::FlashbackAbility { .. }));
            if k.is_some_and(|idx| {
                matches!(
                    o.def.abilities.get(idx),
                    Some(AbilityDef::FlashbackAbility { commander_mv_discount: true, .. })
                )
            }) {
                let owner = o.owner;
                let max_mv = self
                    .battlefield
                    .iter()
                    .chain(self.command.iter())
                    .filter(|c| {
                        let co = self.obj(**c);
                        co.is_commander && co.owner == owner
                    })
                    .map(|c| self.obj(*c).def.mana_value())
                    .max()
                    .unwrap_or(0);
                f.cost.generic = f.cost.generic.saturating_sub(max_mv);
            }
            out.push((k.unwrap_or(1), f));
        }
        if o.flashback_turn == Some(self.turn) {
            let cost = if o.flashback_free {
                crate::card::ManaCost::parse("{0}").unwrap_or_default()
            } else {
                o.def.cost.clone()
            };
            out.push((
                o.def.abilities.len(),
                CardDef { cost, printed_cost: Some(o.def.printed().clone()), ..(*o.def).clone() },
            ));
        }
        if o.harmonize_turn == Some(self.turn) {
            let mut spell = o.def.spell.clone();
            spell.costs.push(crate::card::CostDef::HarmonizeCost);
            out.push((
                o.def.abilities.len() + usize::from(o.flashback_turn == Some(self.turn)),
                CardDef {
                    cost: o.def.cost.clone(),
                    printed_cost: Some(o.def.printed().clone()),
                    spell,
                    ..(*o.def).clone()
                },
            ));
        }
        // a static that gives the cards of its filter in its controller's graveyard flashback (Lier's, Iroh's own
        // layer 6 effects: `addOtherAbility` of a `FlashbackAbility`, for the card's mana cost or `cost`), after
        // what it gained this turn
        if o.zone == Zone::Graveyard {
            let owner = o.owner;
            let mut granted: Vec<Option<String>> = Vec::new();
            for a in &o.def.abilities {
                let AbilityDef::SimpleStaticAbility { effects, graveyard: true, .. } = a else { continue };
                for e in effects {
                    let e = match e {
                        EffectDef::ConditionalContinuousEffect { effect, condition } => {
                            if !self.condition_holds(Some(condition), owner, id) {
                                continue;
                            }
                            &**effect
                        }
                        _ => e,
                    };
                    if let EffectDef::GraveyardGainFlashbackSourceEffect { cost } = e {
                        granted.push(Some(cost.clone()));
                    }
                }
            }
            self.any_static(|g, src, e| {
                if let EffectDef::GraveyardFlashbackEffect { filter, cost, your_turn } = e {
                    if g.obj(src).controller == owner
                        && (!*your_turn || g.active == Some(owner))
                        && g.filter_matches(filter, owner, Some(src), id)
                    {
                        granted.push(cost.clone());
                    }
                }
                false
            });
            let first = o.def.abilities.len()
                + usize::from(o.flashback_turn == Some(self.turn))
                + usize::from(o.harmonize_turn == Some(self.turn));
            for (k, c) in granted.into_iter().enumerate() {
                let cost = match c {
                    Some(c) => crate::card::ManaCost::parse(&c).unwrap_or_default(),
                    None => o.def.cost.clone(),
                };
                out.push((
                    first + k,
                    CardDef { cost, printed_cost: Some(o.def.printed().clone()), ..(*o.def).clone() },
                ));
            }
        }
        out
    }

    /// The stack's and the waiting triggers' abilities of `id` moved to their new index in its list (`map[old]`); one
    /// that's gone keeps its index
    fn remap_abilities(&mut self, id: ObjId, map: &[Option<usize>]) {
        let moved = |i: usize| map.get(i).copied().flatten().unwrap_or(i);
        let on_stack = self.stack.iter().any(|t| t.card == id && t.ability.is_some() && t.def.is_none());
        if on_stack {
            for t in Arc::make_mut(&mut self.stack).iter_mut() {
                if let (true, Some((i, z)), true) = (t.card == id, t.ability, t.def.is_none()) {
                    t.ability = Some((moved(i), z));
                }
            }
        }
        for t in self.pending.iter_mut() {
            if let (true, Some((i, z)), true) = (t.card == id, t.ability, t.def.is_none()) {
                t.ability = Some((moved(i), z));
            }
        }
        for (o, _, i) in self.triggered_this_turn.iter_mut().chain(self.triggered_this_game.iter_mut()) {
            if *o == id {
                *i = moved(*i);
            }
        }
        for (o, i) in self.activated_this_turn.iter_mut() {
            if *o == id {
                *i = moved(*i);
            }
        }
        for (i, _, _) in self.obj_mut(id).granted_attachments.iter_mut() {
            *i = moved(*i);
        }
    }

    /// whether a Leyline of the Guildpact (or the like) is on the battlefield under `seat`'s control, with this effect
    pub fn guildpact(&self, seat: Seat, land_part: bool) -> bool {
        if land_part && self.all_basics_until_eot.contains(&seat) {
            return true;
        }
        self.battlefield.iter().any(|src| {
            let s = self.obj(*src);
            s.controller == seat
                && s.def.abilities.iter().any(|a| match a {
                    AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| {
                        if land_part {
                            matches!(e, EffectDef::BecomesAllBasicsControlledEffect)
                        } else {
                            matches!(e, EffectDef::LeylineOfTheGuildpactEffect)
                        }
                    }),
                    _ => false,
                })
        })
    }

    /// An object's colors: all five for a nonland permanent under Leyline of the Guildpact, plus Layer 5 overrides
    pub fn colors(&self, id: ObjId) -> Vec<crate::card::Color> {
        let o = self.obj(id);
        let mut out =
            if o.zone == Zone::Battlefield && !self.has_type(id, CardType::Land) && self.guildpact(o.controller, false)
            {
                crate::card::Color::ALL.to_vec()
            } else {
                o.def.colors.clone()
            };
        let celestial_seat = if o.zone == Zone::Battlefield || o.zone == Zone::Stack { o.controller } else { o.owner };
        if !o.def.is(CardType::Land)
            && self.battlefield.iter().any(|&src| {
                self.obj(src).controller == celestial_seat
                    && self.obj(src).def.abilities.iter().any(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, .. } => {
                            effects.iter().any(|e| matches!(e, EffectDef::CelestialDawnToWhiteEffect))
                        }
                        _ => false,
                    })
            })
        {
            return vec![crate::card::Color::W];
        }
        for (target, zcc, cols, retain, _) in &self.color_overrides {
            if *target == id && *zcc == o.zcc {
                if *retain {
                    for c in cols {
                        if !out.contains(c) {
                            out.push(*c);
                        }
                    }
                } else {
                    out = cols.clone();
                }
            }
        }
        if o.zone == Zone::Battlefield {
            for src in self.battlefield.iter() {
                if self.attached(*src) == Some(id) {
                    for a in &self.obj(*src).def.abilities {
                        let AbilityDef::SimpleStaticAbility { effects, .. } = a else { continue };
                        for e in effects {
                            if let EffectDef::SetCardColorAttachedEffect { colors } = e {
                                out = colors.clone();
                            } else if matches!(e, EffectDef::SetChosenColorAttachedEffect) {
                                if let Some(c) = self.obj(*src).chosen_color {
                                    out = vec![c];
                                }
                            }
                        }
                    }
                }
            }
            out = crate::rules::cards::apply_colors(self, id, out);
        }
        out
    }

    /// `BecomesAllBasicsControlledEffect`: the lands of a player with it are every basic land type, their basic mana
    /// abilities replaced by one of any color; undone when it's gone. The any-color one comes after the land's own
    /// abilities and before what layer 6 gave it (an Aura's granted ones, refresh_land_types); basic land types
    /// another static gave (Urborg) keep their mana ability, after the any-color one, when that static came later than
    /// the Leyline (Java applies layer 4 by timestamp: the Leyline's removal ran before Urborg added its ability)
    pub fn update_guildpact(&mut self) {
        let lands: Vec<ObjId> =
            self.battlefield.iter().copied().filter(|l| self.has_type(*l, CardType::Land)).collect();
        for l in lands {
            let on = self.guildpact(self.obj(l).controller, true);
            match (on, self.obj(l).pre_guildpact.is_some()) {
                (true, false) => self.apply_guildpact(l),
                (false, true) => self.unapply_guildpact(l),
                _ => {}
            }
        }
    }

    /// Storied's test: `seat` controls a permanent with storied (as printed: what other statics give isn't read, so
    /// conditions on the enduring story don't recurse) and three or more artifacts, legendaries and/or Sagas
    pub fn storied_now(&self, seat: Seat) -> bool {
        let mine = || self.battlefield.iter().copied().filter(|o| self.obj(*o).controller == seat);
        if !mine().any(|o| self.obj(o).def.has(&AbilityDef::StoriedAbility)) {
            return false;
        }
        let filter = crate::rules::storied_filter();
        mine().filter(|o| self.filter_matches(&filter, seat, None, *o)).count() >= 3
    }

    /// `AscendContinuousEffect` (layer PlayerEffects): the controller of a permanent with ascend who controls ten or
    /// more permanents gets the city's blessing
    pub fn update_ascend(&mut self) {
        for s in 0..self.seats() {
            if self.player(s).citys_blessing {
                continue;
            }
            let mine: Vec<ObjId> = self.battlefield.iter().copied().filter(|o| self.obj(*o).controller == s).collect();
            if mine.len() > 9 && mine.iter().any(|o| self.has_ability(*o, &AbilityDef::AscendAbility)) {
                self.player_mut(s).citys_blessing = true;
            }
        }
    }

    /// The Leyline whose land part applies to `seat`'s lands, by its place on the battlefield (its timestamp)
    fn guildpact_at(&self, seat: Seat) -> Option<usize> {
        self.battlefield.iter().position(|src| {
            let s = self.obj(*src);
            s.controller == seat
                && s.def.abilities.iter().any(|a| {
                    matches!(a, AbilityDef::SimpleStaticAbility { effects, .. }
                        if effects.contains(&EffectDef::BecomesAllBasicsControlledEffect))
                })
        })
    }

    fn apply_guildpact(&mut self, l: ObjId) {
        let o = self.obj(l);
        let own = o.def.clone();
        let len = own.abilities.len();
        // what refresh_land_types added at the end: the given types' mana abilities, then layer 6's
        let (given_n, gained_n) = match &o.land_type_base {
            Some((base, _, gained)) => {
                let gained_n = gained.len().min(len);
                (len.saturating_sub(gained_n).saturating_sub(base.abilities.len()), gained_n)
            }
            None => (0, 0),
        };
        let leyline = self.guildpact_at(o.controller).unwrap_or(0);
        let later_types = self.battlefield.iter().position(|src| {
            self.obj(*src).def.abilities.iter().any(|a| {
                matches!(a, AbilityDef::SimpleStaticAbility { effects, .. }
                    if effects.iter().any(|e| matches!(e, EffectDef::AddBasicLandTypeAllLandsEffect { .. })))
            })
        });
        let keep_given = later_types.is_some_and(|t| t > leyline);
        let head_end = len - gained_n - given_n;
        let any = AbilityDef::AnyColorManaAbility {
            amount: 1,
            effects: Vec::new(),
            cost: Vec::new(),
            no_tap: false,
            rule: "{T}: Add one mana of any color.".into(),
        };
        let has_any = own.abilities.iter().any(|a| {
            matches!(a, AbilityDef::AnyColorManaAbility { amount: 1, effects, cost, .. }
                if effects.is_empty() && cost.is_empty())
        });
        // the new list, each by its old index (None: the any-color one)
        let mut order: Vec<Option<usize>> =
            (0..head_end).filter(|i| !guildpact_basic(&own.abilities[*i])).map(Some).collect();
        if !has_any {
            order.push(None);
        }
        order.extend(
            (head_end..head_end + given_n).filter(|i| keep_given || !guildpact_basic(&own.abilities[*i])).map(Some),
        );
        order.extend((head_end + given_n..len).map(Some));
        let map: Vec<Option<usize>> = (0..len).map(|i| order.iter().position(|k| *k == Some(i))).collect();
        self.remap_abilities(l, &map);
        let mut def = (*own).clone();
        for t in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            if !def.subtypes.iter().any(|s| s == t) {
                def.subtypes.push(t.to_string());
            }
        }
        def.abilities =
            order.iter().map(|k| k.map(|i| own.abilities[i].clone()).unwrap_or_else(|| any.clone())).collect();
        let o = self.obj_mut(l);
        o.guildpact_order = order;
        o.pre_guildpact = Some(std::mem::replace(&mut o.def, Arc::new(def)));
    }

    /// Takes Leyline of the Guildpact's types and mana ability off a land, back to what it was without them.
    pub fn unapply_guildpact(&mut self, l: ObjId) {
        let Some(own) = self.obj_mut(l).pre_guildpact.take() else { return };
        let order = std::mem::take(&mut self.obj_mut(l).guildpact_order);
        self.obj_mut(l).def = own;
        self.remap_abilities(l, &order);
    }

    /// every object whose `p1p1_added` is set
    pub fn objs_with_p1p1_added(&self) -> Vec<ObjId> {
        (0..self.objs.len()).map(|i| ObjId(i as u32)).filter(|o| self.obj(*o).p1p1_added).collect()
    }

    /// `ZONE_CHANGE_BATCH`'s card triggers (`Trigger::ZoneBatch`) for `id` moving from `from` to `to`: `Left`, a
    /// permanent still on the battlefield, for the triggers that read the permanent; `Moved`, after the move, for
    /// the triggers that read the card, or a move that isn't from the battlefield; `Entered`, a permanent that has
    /// just entered. Each trigger waits once for the batch (`batch_pending`), with every object that moved.
    pub fn zone_batch(&mut self, id: ObjId, from: Zone, to: Zone, at: ZoneBatchAt) {
        let name = |z: Zone| match z {
            Zone::Library => "library",
            Zone::Hand => "hand",
            Zone::Battlefield => "battlefield",
            Zone::Graveyard => "graveyard",
            Zone::Stack => "stack",
            Zone::Exile => "exile",
            Zone::Command => "command",
            Zone::Outside => "outside",
        };
        let (fz, tz) = (name(from), name(to));
        let token = self.obj(id).token;
        let seat = match at {
            ZoneBatchAt::Moved => self.obj(id).owner,
            _ => self.obj(id).controller,
        };
        let mut sources: Vec<ObjId> = Vec::new();
        if at == ZoneBatchAt::Left {
            sources.extend(self.lookback.iter().copied().filter(|o| !self.battlefield.contains(o)));
        }
        sources.extend(self.battlefield.iter().copied());
        let fired = self.triggers(sources, |g, src, you, t| match t {
            Trigger::ZoneBatch { from: f, to: tt, filter, who, cards, not_dying, not_played_land } => {
                let when = match at {
                    ZoneBatchAt::Left => !*cards,
                    ZoneBatchAt::Moved => *cards || from != Zone::Battlefield,
                    ZoneBatchAt::Entered => true,
                };
                when && (f.is_empty() || f == fz)
                    && (tt.is_empty() || tt == tz)
                    && !(tt == "library" && from == Zone::Library)
                    && !(*cards && token)
                    && !(*not_dying && to == Zone::Graveyard)
                    && !(*not_played_land && g.obj(id).played_as_land)
                    && Game::whose(who, you, seat)
                    && g.filter_matches(filter, you, Some(src), id)
            }
            _ => false,
        });
        // the object it is (or becomes) in its new zone
        let zcc = self.obj(id).zcc + u32::from(at == ZoneBatchAt::Left);
        for mut t in fired {
            let pointer = !matches!(
                t.ability.and_then(|(i, _)| self.item_def(&t).abilities.get(i)),
                Some(AbilityDef::TriggeredAbility { targets, .. }) if !targets.is_empty()
            );
            match self
                .batch_pending
                .iter_mut()
                .find(|b| b.card == t.card && b.ability == t.ability && b.from_delayed == t.from_delayed)
            {
                Some(b) => {
                    b.x += 1;
                    b.batch.push((id, zcc, from));
                    if pointer {
                        if let (Some(ts), Some(zs)) = (b.targets.first_mut(), b.target_zcc.first_mut()) {
                            ts.push(Target::Obj(id));
                            zs.push(zcc);
                        }
                    }
                }
                None => {
                    t.x = 1;
                    t.batch = vec![(id, zcc, from)];
                    if pointer {
                        t.targets = vec![vec![Target::Obj(id)]];
                        t.target_zcc = vec![vec![zcc]];
                    }
                    self.batch_pending.push(t);
                }
            }
        }
    }

    pub fn trigger_sources(&self) -> Vec<ObjId> {
        self.battlefield.iter().chain(self.command.iter()).copied().chain(self.delayed_holders()).collect()
    }

    /// the objects holding the cards' delayed triggers waiting for their events (`Game::delayed_triggers`)
    pub fn delayed_holders(&self) -> impl Iterator<Item = ObjId> + '_ {
        self.delayed_triggers.iter().map(|t| t.holder)
    }

    pub fn whose(who: &str, you: Seat, seat: Seat) -> bool {
        match who {
            "you" => you == seat,
            "opponent" | "not_you" => you != seat,
            _ => true,
        }
    }

    /// An effect's number for `you`, the controller of `source`, with `x` announced.
    pub fn value(&self, a: &Amount, you: Seat, source: ObjId, x: i32) -> i32 {
        match a {
            Amount::Fixed(n) => *n,
            Amount::Of(v) => match v {
                Value::Card { handler } => handler.f()(self, you, source, x),
                Value::X => x,
                Value::DevouredCreatures { factor } => self.obj(source).devoured * *factor,
                Value::ConvokedCount => self.obj(source).convoked.len() as i32,
                Value::Parley => self
                    .players
                    .iter()
                    .filter(|p| !p.lost)
                    .filter_map(|p| p.library.first())
                    .filter(|c| !self.obj(**c).is(CardType::Land))
                    .count() as i32,
                Value::AttackersCount => {
                    self.battlefield.iter().filter(|id| self.obj(**id).attacking.is_some()).count() as i32
                }
                Value::Permanents { filter } => {
                    self.battlefield.iter().filter(|id| self.filter_matches(filter, you, Some(source), **id)).count()
                        as i32
                }
                Value::EnergySpentOrLostThisTurn => self.player(you).energy_spent_this_turn,
                Value::FacedDilemma => self.watch.faced_dilemma.iter().filter(|&&s| s == you).count() as i32,
                Value::TargetToughnessMinusOne => {
                    match self.resolving_item.as_ref().and_then(|i| i.targets.first()?.first().copied()) {
                        Some(Target::Obj(o)) => self.power_toughness(o).1 - 1,
                        _ => 0,
                    }
                }
                Value::TargetToughness => {
                    match self.resolving_item.as_ref().and_then(|i| i.targets.first()?.first().copied()) {
                        Some(Target::Obj(o)) => self.power_toughness(o).1,
                        _ => 0,
                    }
                }
                Value::CardsInHand => self.player(you).hand.len() as i32,
                Value::ActivePlayerCardsInHand => self.active.map_or(0, |a| self.player(a).hand.len() as i32),
                Value::CardsInAllHands => self.players.iter().map(|p| p.hand.len() as i32).sum(),
                Value::TargetPlayerCardsInHand => {
                    match self.resolving_item.as_ref().and_then(|i| i.targets.first()?.first().copied()) {
                        Some(Target::Player(p)) => self.player(p).hand.len() as i32,
                        _ => 0,
                    }
                }
                Value::Speed => self.player(you).speed as i32,
                Value::AttackedThisTurnOpponentsCount => {
                    let mut seen = Vec::new();
                    for (att, zcc, def_seat) in &self.watch.attacked_players {
                        if *def_seat != you
                            && !seen.contains(def_seat)
                            && self.obj(*att).zcc == *zcc
                            && self.obj(*att).controller == you
                        {
                            seen.push(*def_seat);
                        }
                    }
                    seen.len() as i32
                }
                Value::AttackedThisCombatOpponentsCount => {
                    let mut seen = Vec::new();
                    for (ctrl, def_seat) in &self.watch.attacked_players_combat {
                        if *ctrl == you && *def_seat != you && !seen.contains(def_seat) {
                            seen.push(*def_seat);
                        }
                    }
                    seen.len() as i32
                }
                Value::BlockingCreaturesBeyondFirst { factor } => {
                    let n =
                        self.obj(source).blocked_by.iter().filter(|b| self.obj(**b).zone == Zone::Battlefield).count();
                    n.saturating_sub(1) as i32 * factor
                }
                Value::CardsDrawn => self.player(you).drawn as i32,
                Value::LifeGained => self.player(you).life_gained,
                Value::ManaExpended => self.player(you).expended as i32,
                Value::SacrificedThisTurn => self.player(you).sacrificed as i32,
                Value::SacrificedPower => self.resolving_item.as_ref().map_or(0, |i| i.sacrificed_stats[0]),
                Value::SacrificedToughness => self.resolving_item.as_ref().map_or(0, |i| i.sacrificed_stats[1]),
                Value::SacrificedManaValue => self.resolving_item.as_ref().map_or(0, |i| i.sacrificed_stats[2]),
                Value::TargetPlayerPermanents { filter } => {
                    match self.resolving_item.as_ref().and_then(|i| i.targets.first()?.first().copied()) {
                        Some(Target::Player(p)) => self
                            .battlefield
                            .iter()
                            .filter(|id| {
                                self.obj(**id).controller == p && self.filter_matches(filter, you, Some(source), **id)
                            })
                            .count() as i32,
                        _ => 0,
                    }
                }
                Value::TargetedPlayersCreatureCount => {
                    self.resolving_item.as_ref().and_then(|i| i.targets.first()).map_or(0, |group| {
                        group
                            .iter()
                            .filter_map(|t| match t {
                                Target::Player(p) => Some(*p),
                                _ => None,
                            })
                            .map(|p| {
                                self.battlefield
                                    .iter()
                                    .filter(|id| {
                                        self.obj(**id).controller == p && self.has_type(**id, CardType::Creature)
                                    })
                                    .count() as i32
                            })
                            .sum()
                    })
                }
                Value::CursesOnActivePlayer => self.active.map_or(0, |active| {
                    self.battlefield
                        .iter()
                        .filter(|id| self.has_subtype(**id, "Curse") && self.attached_player(**id) == Some(active))
                        .count() as i32
                }),
                Value::OpponentsCorrupted => (0..self.seats())
                    .filter(|p| {
                        *p != you
                            && self
                                .player(*p)
                                .counters
                                .iter()
                                .filter(|(k, _)| k == "poison")
                                .map(|(_, c)| *c)
                                .sum::<i32>()
                                >= 3
                    })
                    .count() as i32,
                Value::TargetManaValue => self
                    .resolving_item
                    .as_ref()
                    .and_then(|i| i.targets.first()?.first().copied())
                    .map_or(0, |t| match t {
                        Target::Obj(c) => self.obj(c).def.mana_value() as i32,
                        _ => 0,
                    }),
                Value::OpponentsLostLife => {
                    (0..self.seats()).filter(|p| *p != you && self.player(*p).life_lost > 0).count() as i32
                }
                Value::OpponentLifeLost => {
                    (0..self.seats()).filter(|p| *p != you).map(|p| self.player(p).life_lost).max().unwrap_or(0)
                }
                Value::CountersOnPermanents { counter, filter } => self
                    .battlefield
                    .iter()
                    .filter(|id| self.filter_matches(filter, you, Some(source), **id))
                    .map(|id| {
                        if counter.is_empty() {
                            self.obj(*id).counters.iter().map(|(_, n)| (*n).max(0)).sum::<i32>()
                        } else {
                            self.obj(*id).counter(counter).max(0)
                        }
                    })
                    .sum(),
                Value::TargetPlayerGraveyardCards { filter } => {
                    match self.resolving_item.as_ref().and_then(|i| i.targets.first()?.first().copied()) {
                        Some(Target::Player(p)) => self
                            .player(p)
                            .graveyard
                            .iter()
                            .filter(|id| self.filter_matches(filter, you, Some(source), **id))
                            .count() as i32,
                        _ => 0,
                    }
                }
                Value::Max { a, b } => self.value(a, you, source, x).max(self.value(b, you, source, x)),
                Value::ManaInPool { color } => {
                    let pool = &self.player(you).mana_pool;
                    match color {
                        Some(crate::card::Color::W) => pool.colored[0] as i32,
                        Some(crate::card::Color::U) => pool.colored[1] as i32,
                        Some(crate::card::Color::B) => pool.colored[2] as i32,
                        Some(crate::card::Color::R) => pool.colored[3] as i32,
                        Some(crate::card::Color::G) => pool.colored[4] as i32,
                        None => pool.colorless as i32,
                    }
                }
                Value::CostRevealedManaValue => self
                    .resolving_item
                    .as_ref()
                    .map_or(0, |i| i.cost_revealed.iter().map(|c| self.obj(*c).def.mana_value() as i32).sum()),
                Value::CardsInGraveyard { filter, all } => (0..self.seats())
                    .filter(|s| *all || *s == you)
                    .flat_map(|s| self.player(s).graveyard.iter())
                    .filter(|id| self.filter_matches(filter, you, Some(source), **id))
                    .count() as i32,
                // a source gone from the battlefield: its power/toughness as it last was there
                Value::SourcePower => match self.obj(source).power_lki {
                    Some(p) if self.obj(source).zone != Zone::Battlefield => p,
                    _ => self.power_toughness(source).0,
                },
                Value::BlockingCreatureCount { target, beyond_first } => {
                    let attacker = if *target {
                        self.resolving_item
                            .as_ref()
                            .and_then(|i| i.targets.first().and_then(|ts| ts.first()))
                            .and_then(|t| match t {
                                Target::Obj(o) => Some(*o),
                                Target::Player(_) => None,
                            })
                            .unwrap_or(source)
                    } else {
                        source
                    };
                    let n =
                        self.battlefield.iter().filter(|b| self.obj(**b).blocking.contains(&attacker)).count() as i32;
                    if *beyond_first {
                        (n - 1).max(0)
                    } else {
                        n
                    }
                }
                Value::SourceToughness => match self.obj(source).toughness_lki {
                    Some(t) if self.obj(source).zone != Zone::Battlefield => t,
                    _ => self.power_toughness(source).1,
                },
                // (`getSourcePermanentOrLKI`: as it last was on the battlefield, once it's gone)
                Value::SourceMutatedCount => self.obj(source).merged.len() as i32,
                Value::ControllerLife => self.player(you).life,
                Value::ControllerLifeDivided { divisor } => {
                    if *divisor > 0 {
                        self.player(you).life / divisor
                    } else {
                        0
                    }
                }
                Value::TotalPower { filter } => self
                    .battlefield
                    .iter()
                    .filter(|id| self.filter_matches(filter, you, Some(source), **id))
                    .map(|id| self.power_toughness(*id).0)
                    .sum(),
                Value::TotalToughness { filter } => self
                    .battlefield
                    .iter()
                    .filter(|id| self.filter_matches(filter, you, Some(source), **id))
                    .map(|id| self.power_toughness(*id).1)
                    .sum(),
                Value::Negative { of } => -self.value(of, you, source, x),
                Value::Times { of, n } => self.value(of, you, source, x) * n,
                Value::Half { of, up } => (self.value(of, you, source, x) + i32::from(*up)) / 2,
                Value::Plus { of, n } => self.value(of, you, source, x) + n,
                // the cards in its exile zone (`UnlicensedHearseValue`): one that left exile is out of it
                Value::ExiledWithSource => self.exiled_with_source_count(source),
                Value::CardTypesInYourGraveyard => {
                    let mut types: Vec<CardType> = Vec::new();
                    for c in self.player(you).graveyard.iter() {
                        for t in &self.obj(*c).def.types {
                            if !types.contains(t) {
                                types.push(*t);
                            }
                        }
                    }
                    types.len() as i32
                }
                Value::CardTypesInGraveyards => {
                    let mut types: Vec<CardType> = Vec::new();
                    for p in self.players.iter() {
                        for c in p.graveyard.iter() {
                            for t in &self.obj(*c).def.types {
                                if !types.contains(t) {
                                    types.push(*t);
                                }
                            }
                        }
                    }
                    types.len() as i32
                }
                Value::CardTypesInOpponentsGraveyards => {
                    let mut types: Vec<CardType> = Vec::new();
                    for (seat, p) in self.players.iter().enumerate() {
                        if seat == you {
                            continue;
                        }
                        for c in p.graveyard.iter() {
                            for t in &self.obj(*c).def.types {
                                if !types.contains(t) {
                                    types.push(*t);
                                }
                            }
                        }
                    }
                    types.len() as i32
                }
                Value::GreatestManaValue { filter } => self
                    .battlefield
                    .iter()
                    .filter(|b| self.filter_matches(filter, you, Some(source), **b))
                    .map(|b| self.obj(*b).def.mana_value() as i32)
                    .max()
                    .unwrap_or(0),
                Value::GreatestPower { filter } => self
                    .battlefield
                    .iter()
                    .filter(|b| self.filter_matches(filter, you, Some(source), **b))
                    .map(|b| self.power_toughness(*b).0)
                    .max()
                    .unwrap_or(0),
                Value::GreatestToughness { filter } => self
                    .battlefield
                    .iter()
                    .filter(|b| self.filter_matches(filter, you, Some(source), **b))
                    .map(|b| self.power_toughness(*b).1)
                    .max()
                    .unwrap_or(0),
                Value::SourceCounters { counter } => {
                    let o = self.obj(source);
                    if o.zone == Zone::Battlefield {
                        o.counter(counter)
                    } else {
                        // `CountersSourceCount` looks back at it (Dragonspark Reactor sacrificed for its damage)
                        o.lki_counters.iter().filter(|(c, _)| c == counter).map(|c| c.1).sum()
                    }
                }
                Value::PlayerCounters { counter } => {
                    self.player(you).counters.iter().filter(|(c, _)| c == counter).map(|(_, n)| *n).sum()
                }
                Value::AurasAttached => self
                    .battlefield
                    .iter()
                    .filter(|a| self.attached(**a) == Some(source) && self.has_subtype(**a, "Aura"))
                    .count() as i32,
                Value::Domain => ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                    .iter()
                    .filter(|t| {
                        self.battlefield.iter().any(|b| {
                            let o = self.obj(*b);
                            o.controller == you && self.has_type(*b, CardType::Land) && self.has_subtype(*b, t)
                        })
                    })
                    .count() as i32,
                Value::CreaturesDied => self.creatures_died as i32,
                Value::ZuberasDied => self.watch.zuberas_died,
                Value::SweepNumber => self.watch.sweep_count,
                Value::EquipmentAttached => {
                    self.attachments(source).filter(|a| self.has_subtype(*a, "Equipment")).count() as i32
                }
                Value::NonlandsEntered => self.player(you).nonlands_entered as i32,
                Value::Descended => self.player(you).descended as i32,
                Value::HalfHighestOpponentLife => {
                    let max = (0..self.seats())
                        .filter(|&p| p != you && !self.player(p).lost)
                        .map(|p| self.player(p).life)
                        .max()
                        .unwrap_or(0);
                    if max > 0 {
                        (max + 1) / 2
                    } else {
                        0
                    }
                }
                Value::DifferentNames { filter } => {
                    let mut names: Vec<String> = Vec::new();
                    for b in self.battlefield.iter() {
                        if !self.obj(*b).face_down
                            && self.filter_matches(filter, you, Some(source), *b)
                            && !names.contains(&self.name(*b))
                        {
                            names.push(self.name(*b));
                        }
                    }
                    names.len() as i32
                }
                Value::InstantSorceryExileGraveyard => {
                    let spell = |id: &ObjId| {
                        let o = self.obj(*id);
                        o.is(CardType::Instant) || o.is(CardType::Sorcery)
                    };
                    (self.exile.iter().filter(|e| self.obj(**e).owner == you && spell(e)).count()
                        + self.player(you).graveyard.iter().filter(|g| spell(g)).count()) as i32
                }
                Value::DifferentManaValuesInGraveyard => {
                    let mut mvs: Vec<u32> = Vec::new();
                    for c in self.player(you).graveyard.iter() {
                        let mv = self.obj(*c).def.mana_value();
                        if !mvs.contains(&mv) {
                            mvs.push(mv);
                        }
                    }
                    mvs.len() as i32
                }
                Value::DifferentPowers { filter } => {
                    let mut powers: Vec<i32> = Vec::new();
                    for b in self.battlefield.iter() {
                        if self.filter_matches(filter, you, Some(source), *b) {
                            let p = self.power_toughness(*b).0;
                            if !powers.contains(&p) {
                                powers.push(p);
                            }
                        }
                    }
                    powers.len() as i32
                }
                Value::Party => {
                    let mine: Vec<ObjId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|b| self.obj(*b).controller == you && self.has_type(*b, CardType::Creature))
                        .collect();
                    self.party_size(&mine)
                }
                Value::ColorsAmong { filter } => {
                    let mut colors: Vec<crate::card::Color> = Vec::new();
                    for b in self.battlefield.iter() {
                        if self.filter_matches(filter, you, Some(source), *b) {
                            for c in self.colors(*b) {
                                if !colors.contains(&c) {
                                    colors.push(c);
                                }
                            }
                        }
                    }
                    colors.len() as i32
                }
                Value::ColorsSpent => self.obj(source).spent_colors.iter().filter(|n| **n > 0).count() as i32,
                Value::ManaSpent => self.obj(source).mana_spent as i32,
                Value::KickedCount => self.kicked_count_of(source) as i32,
                Value::OtherSpellsCastThisTurn => {
                    let n: i32 = self.players.iter().map(|p| p.spells_cast as i32).sum();
                    if self.obj(source).zone == Zone::Stack {
                        (n - 1).max(0)
                    } else {
                        n
                    }
                }
                Value::EachTwoSpent { color } => self.obj(source).spent_colors[color.index()] as i32 / 2,
                Value::SourceCountersAny => {
                    let o = self.obj(source);
                    if o.zone == Zone::Battlefield {
                        o.counters.iter().map(|(_, n)| *n).sum()
                    } else {
                        o.lki_counters.iter().map(|(_, n)| *n).sum()
                    }
                }
                Value::Sum { xs } => xs.iter().map(|a| self.value(a, you, source, x)).sum(),
                Value::ControllerLifeDiv { d } => (self.player(you).life / (*d).max(1)).max(0),
                Value::ExiledCostManaValue => self
                    .resolving_item
                    .as_ref()
                    .map_or(0, |it| it.cost_exiled.iter().map(|&c| self.obj(c).def.mana_value() as i32).sum()),
                Value::SacrificedAllCount { mult } => self
                    .sacrificed_by_source
                    .iter()
                    .rev()
                    .find(|(s, _)| *s == source)
                    .map_or(0, |(_, n)| (*n) * (*mult)),
                Value::ControllerSpellsCastThisTurn => self.player(you).spells_cast as i32,
                Value::CastSpellMvMinusManaPaid => self
                    .resolving_item
                    .as_ref()
                    .and_then(|i| i.cast_spell)
                    .map_or(0, |sp| (x - self.obj(sp).mana_spent as i32).abs()),
                Value::EmergeSacrificedToughness => self.obj(source).emerged_toughness.unwrap_or(1),
                Value::DiedCountersTotal => self.resolving_item.as_ref().map_or(0, |i| i.died_counters),
                Value::DevouredSubtypeCount { subtype, factor } => {
                    self.obj(source).devoured_subtypes.iter().filter(|s| s.eq_ignore_ascii_case(subtype)).count() as i32
                        * *factor
                }
                Value::TurnsBegun => self.player(you).turns_begun,
                Value::SourceRegeneratedCount => {
                    let zcc = self.obj(source).zcc;
                    self.watch.regenerated.iter().filter(|&&(o, z)| o == source && z == zcc).count() as i32
                }
                Value::CastGreatestPower { mult, require_exile } => {
                    let o = self.obj(source);
                    if *require_exile && o.cast_from != Some(Zone::Exile) {
                        0
                    } else {
                        o.cast_greatest_power * *mult
                    }
                }
                Value::DesertManaSpent => self.obj(source).desert_spent as i32,
                Value::ForetoldInExileTimesTwo => {
                    let n = self
                        .exile
                        .iter()
                        .filter(|&&c| self.obj(c).owner == you && self.obj(c).foretold_turn.is_some())
                        .count() as i32;
                    n * 2
                }
                Value::ChargeCountersPlusThree => self.obj(source).counter("charge") + 3,
                Value::ActivePlayerUntappedLands => {
                    let act = self.active.unwrap_or(you);
                    self.battlefield
                        .iter()
                        .filter(|&&p| {
                            self.obj(p).controller == act && self.has_type(p, CardType::Land) && !self.obj(p).tapped
                        })
                        .count() as i32
                }
                Value::BellBorcaMaxExiledMv => self.watch.max_exiled_mv_this_turn,
                Value::CaveManaSpent => self.obj(source).cave_spent as i32,
                Value::Snowblind { is_y } => {
                    let Some(c) = self.attached(source) else { return 0 };
                    let count_for = if let Some(def) = self.obj(c).attacking { def } else { self.obj(c).controller };
                    let x_val = self
                        .battlefield
                        .iter()
                        .filter(|b| {
                            self.obj(**b).controller == count_for
                                && self.has_type(**b, CardType::Land)
                                && self.has_supertype(**b, "SNOW")
                        })
                        .count() as i32;
                    if *is_y {
                        if self.snowblind_guard.get() {
                            return 0;
                        }
                        self.snowblind_guard.set(true);
                        let t = self.power_toughness(c).1;
                        self.snowblind_guard.set(false);
                        -(x_val.min(t - 1))
                    } else {
                        -x_val
                    }
                }
                Value::WebSlungMv => self.obj(source).web_slung_mv,
                Value::TokensCreatedSubtypeThisTurn { subtype } => self
                    .watch
                    .tokens_created_subtypes
                    .iter()
                    .filter(|(s, st)| *s == you && st.eq_ignore_ascii_case(subtype))
                    .count() as i32,
                Value::PlayersDealtCombatDamageThisTurn => {
                    let mut players: Vec<Seat> = Vec::new();
                    for d in &self.watch.damage {
                        if d.combat && d.amount > 0 {
                            if let Target::Player(p) = d.to {
                                if !players.contains(&p) {
                                    players.push(p);
                                }
                            }
                        }
                    }
                    players.len() as i32
                }
                Value::SeizeTheStorm => {
                    let gy = self
                        .player(you)
                        .graveyard
                        .iter()
                        .filter(|&&c| self.has_type(c, CardType::Instant) || self.has_type(c, CardType::Sorcery))
                        .count() as i32;
                    let ex = self
                        .exile
                        .iter()
                        .filter(|&&c| {
                            self.obj(c).owner == you
                                && self
                                    .obj(c)
                                    .def
                                    .abilities
                                    .iter()
                                    .any(|a| matches!(a, AbilityDef::FlashbackAbility { .. }))
                        })
                        .count() as i32;
                    gy + ex
                }
                Value::DiscardedCostManaValue => self.resolving_item.as_ref().map_or(0, |i| i.discarded_cost_mv),
                Value::Devotion { c, c2 } => {
                    let base: i32 = self
                        .battlefield
                        .iter()
                        // a transformed permanent's back face has no mana symbols (its mana value is still its front's)
                        .filter(|b| {
                            let o = self.obj(**b);
                            o.controller == you && o.front.as_ref().is_none_or(|f| f.transform_back.is_none())
                        })
                        .map(|b| {
                            let cost = &self.obj(*b).def.cost;
                            (match c2 {
                                Some(c2) => cost.symbols_of_either(*c, *c2),
                                None => cost.symbols_of(*c),
                            }) as i32
                        })
                        .sum();
                    let extra = self
                        .battlefield
                        .iter()
                        .filter(|b| {
                            let o = self.obj(**b);
                            o.controller == you
                                && self.abilities_lost_at(**b).is_none()
                                && o.def.abilities.iter().any(|a| {
                                    matches!(a, AbilityDef::SimpleStaticAbility { effects, .. }
                                        if effects.iter().any(|e| matches!(e, EffectDef::IncreaseDevotionEffect)))
                                })
                        })
                        .count() as i32;
                    base + extra
                }
                Value::TotalPermanentsManaValue { filter } => self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|o| self.filter_matches(filter, you, Some(source), *o))
                    .map(|o| self.obj(o).def.mana_value() as i32)
                    .sum(),
                Value::Chroma { c } => self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|o| self.obj(*o).controller == you)
                    .map(|o| self.obj(o).def.cost.colored[c.index()] as i32)
                    .sum(),
                Value::MaxCreaturePowerAllGraveyards => self
                    .players
                    .iter()
                    .flat_map(|p| p.graveyard.iter().copied())
                    .filter(|&c| self.obj(c).def.is(CardType::Creature))
                    .map(|c| self.obj(c).def.power)
                    .max()
                    .unwrap_or(0),
            },
        }
    }

    /// The most of Cleric, Rogue, Warrior and Wizard these creatures can fill, each creature filling one
    /// (`PartyCount`'s `RoleAssignment`)
    pub fn party_size(&self, creatures: &[ObjId]) -> i32 {
        const ROLES: [&str; 4] = ["Cleric", "Rogue", "Warrior", "Wizard"];
        let fits: Vec<Vec<usize>> = creatures
            .iter()
            .map(|c| (0..ROLES.len()).filter(|r| self.has_subtype(*c, ROLES[*r])).collect())
            .filter(|r: &Vec<usize>| !r.is_empty())
            .collect();
        // the largest set of roles some creatures can fill one each: try every subset of roles, biggest first
        fn fill(fits: &[Vec<usize>], roles: &[usize], used: &mut Vec<bool>) -> bool {
            let Some((&r, rest)) = roles.split_first() else { return true };
            for (i, f) in fits.iter().enumerate() {
                if !used[i] && f.contains(&r) {
                    used[i] = true;
                    if fill(fits, rest, used) {
                        return true;
                    }
                    used[i] = false;
                }
            }
            false
        }
        let mut best = 0;
        for mask in 0u32..16 {
            let roles: Vec<usize> = (0..4).filter(|r| mask & (1 << r) != 0).collect();
            if roles.len() as i32 > best && fill(&fits, &roles, &mut vec![false; fits.len()]) {
                best = roles.len() as i32;
            }
        }
        best
    }

    /// Specific kicker mana cost strings paid for `source` (on the battlefield or on the stack).
    pub fn kicked_costs_of(&self, source: ObjId) -> &[String] {
        let o = self.obj(source);
        if !o.kicked_costs.is_empty() {
            return &o.kicked_costs;
        }
        if let Some(item) =
            self.stack.iter().rev().find(|i| i.card == source && i.ability.is_none() && !i.kicked_costs.is_empty())
        {
            return &item.kicked_costs;
        }
        &[]
    }

    /// Total number of times `source` was kicked (from its paid kicker cost list or boolean kicked flag).
    pub fn kicked_count_of(&self, source: ObjId) -> usize {
        let o = self.obj(source);
        let obj_count = o.kicked_costs.len().max(usize::from(o.kicked));
        if obj_count > 0 {
            return obj_count;
        }
        self.stack
            .iter()
            .rev()
            .find(|i| i.card == source && i.ability.is_none())
            .map_or(0, |i| i.kicked_costs.len().max(usize::from(i.kicked)))
    }

    pub fn condition_holds(&self, condition: Option<&Condition>, you: Seat, source: ObjId) -> bool {
        let Some(c) = condition else { return true };
        match c {
            Condition::Card { handler } => handler.f()(self, you, source),
            Condition::ControlledCreatureFoughtThisTurn => self.battlefield.iter().any(|&id| {
                self.obj(id).controller == you
                    && self.has_type(id, CardType::Creature)
                    && self.watch.fought_this_turn.contains(&id)
            }),
            Condition::AttackerEnlistedThisCombat => {
                let attacker = self
                    .resolving_item
                    .as_ref()
                    .or(self.checking_item.as_ref())
                    .and_then(|t| t.targets.first()?.first())
                    .and_then(|t| match t {
                        Target::Obj(id) => Some(*id),
                        _ => None,
                    })
                    .or(self.current_attacker);
                attacker.is_some_and(|a| {
                    let zcc = self.obj(a).zcc;
                    self.watch.enlisted_this_combat.contains(&(a, zcc))
                })
            }
            Condition::TargetWasAttacking => {
                let target_obj = self
                    .resolving_item
                    .as_ref()
                    .or(self.checking_item.as_ref())
                    .and_then(|t| t.targets.first()?.first())
                    .and_then(|t| match t {
                        Target::Obj(id) => Some(*id),
                        _ => None,
                    });
                target_obj.is_some_and(|id| {
                    if self.obj(id).zone == Zone::Battlefield {
                        self.obj(id).attacking.is_some()
                    } else {
                        self.watch.left_battlefield.iter().rev().find(|l| l.id == id).is_some_and(|l| l.attacking)
                    }
                })
            }
            Condition::FirstSpellCastGame => self.player(you).cast_this_game.is_empty(),
            Condition::FacedDilemma => self.watch.faced_dilemma.contains(&you),
            Condition::OpponentSearchedLibraryThisTurn => self.watch.searched_own_library.iter().any(|&s| s != you),
            Condition::NoncreatureDestroyedByOpponentThisTurn => {
                self.watch.noncreature_destroyed_by_opponent.contains(&you)
            }
            Condition::CreatureSpellCounteredByOpponentThisTurn => {
                self.watch.creature_spell_countered_by_opponent.contains(&you)
            }
            Condition::SourcePowerParity { odd } => {
                let p = if self.obj(source).zone == Zone::Battlefield { self.power_toughness(source).0 } else { 0 };
                if *odd {
                    p.rem_euclid(2) == 1
                } else {
                    p.rem_euclid(2) == 0
                }
            }
            Condition::UsedGraveyardThisTurn => self.watch.used_graveyard.contains(&you),
            Condition::TopLibraryCardHasColor { color } => {
                self.player(you).library.first().is_some_and(|c| self.colors(*c).contains(color))
            }
            Condition::EnergySpentOrLostThisTurnAtLeast { n } => self.player(you).energy_spent_this_turn >= *n,
            Condition::AttachedGreatestPower => {
                self.attached(source).filter(|c| self.obj(*c).zone == Zone::Battlefield).is_some_and(|c| {
                    let p = self.power_toughness(c).0;
                    !self
                        .battlefield
                        .iter()
                        .any(|b| self.has_type(*b, CardType::Creature) && self.power_toughness(*b).0 > p)
                })
            }
            Condition::AttachedDealtCombatDamageToCreatureThisTurn => {
                self.attached(source).or_else(|| self.obj(source).lki_attached_to.map(|(a, _)| a)).is_some_and(|c| {
                    let cz = self.obj(c).zcc;
                    self.watch.damage.iter().any(|d| d.combat && d.to_creature && d.source == c && d.source_zcc == cz)
                })
            }
            Condition::PlayersInGameAtLeast { n } => self.players.iter().filter(|p| !p.lost).count() >= *n,
            Condition::SourceStartedTurnUntapped => self.watch.started_untapped.contains(&source),
            Condition::OilRemovedOrDiedThisTurn => self.watch.oil_removed || self.watch.oil_died.contains(&you),
            Condition::CreatureCardLeftYourGyThisTurn => self.watch.creature_left_gy.contains(&you),
            Condition::PlayerAttackedYouLastTurn => {
                self.players.iter().any(|p| !p.lost && p.attacked_players_last_turn.contains(&you))
            }
            Condition::DamagedPlayerAttackedYouLastTurn => {
                let opp = self.opponent(you);
                self.player(opp).attacked_players_last_turn.contains(&you)
            }
            Condition::NotCombatDamagedSinceLastTurn => !self.player(you).combat_damaged_since_last_turn,
            Condition::DiceRolledThisTurnAtLeast { n } => {
                self.watch.dice_rolled.iter().filter(|&&s| s == you).count() >= *n
            }
            Condition::CastSpellPaidByTreasure => self
                .checking_item
                .as_ref()
                .or(self.resolving_item.as_ref())
                .and_then(|i| i.cast_spell)
                .is_some_and(|sp| self.obj(sp).treasure_spent > 0),
            Condition::SourceRegeneratedThisTurn => {
                let zcc = self.obj(source).zcc;
                self.watch.regenerated.iter().any(|&(o, z)| o == source && z == zcc)
            }
            Condition::OpponentHasMoreCardsInHand { diff } => {
                let my_hand = self.player(you).hand.len();
                (0..self.seats())
                    .any(|s| s != you && !self.player(s).lost && self.player(s).hand.len() >= my_hand + *diff)
            }
            Condition::SourceBlockedOrBeenBlockedSinceLastUpkeep => {
                let zcc = self.obj(source).zcc;
                self.player(you).blocked_or_been_blocked_since_upkeep.contains(&(source, zcc))
            }
            Condition::AttachedAttackedOrBlockedSinceLastUpkeep => self.attached(source).is_some_and(|att| {
                let zcc = self.obj(att).zcc;
                self.player(you).attacked_or_blocked_since_upkeep.contains(&(att, zcc))
            }),
            Condition::PlayedOrCastFromNonHandThisTurn => self.watch.played_from_non_hand.contains(&you),
            // a permanent that was cast kicked ("when this enters, if it was kicked")
            Condition::Kicked => {
                self.obj(source).kicked
                    || self.stack.iter().any(|i| i.card == source && i.ability.is_none() && i.kicked)
            }
            Condition::KickedTwice => self.kicked_count_of(source) >= 2,
            Condition::KickedCost { cost } => self.kicked_costs_of(source).iter().any(|c| c == cost),
            // only known on a cast trigger (`condition_with_kicker`)
            Condition::Opus => false,
            Condition::TreasureSpent => self.obj(source).treasure_spent > 0,
            Condition::Offspring => self.obj(source).offspring,
            Condition::Evoked => self.obj(source).evoked,
            Condition::ProwlCostWasPaid => self.obj(source).prowled,
            Condition::SourceOnBattlefield => self.obj(source).zone == Zone::Battlefield,
            Condition::SourceInZones { zones } => {
                let z = self.obj(source).zone;
                zones.iter().any(|name| {
                    matches!(
                        (name.as_str(), z),
                        ("BATTLEFIELD", Zone::Battlefield)
                            | ("GRAVEYARD", Zone::Graveyard)
                            | ("EXILED", Zone::Exile)
                            | ("HAND", Zone::Hand)
                            | ("COMMAND", Zone::Command)
                    )
                })
            }
            Condition::SourceOnBattlefieldOrCommandZone => {
                matches!(self.obj(source).zone, Zone::Battlefield | Zone::Command)
            }
            Condition::DevouredCreatures { cmp, n } => cmp.holds(self.obj(source).devoured, *n),
            Condition::Madness => {
                let o = self.obj(source);
                (o.cast || o.zone == Zone::Stack) && o.cast_from == Some(Zone::Exile)
            }
            Condition::Impending => self.obj(source).impending,
            Condition::ManaColorSpent { color, n } => {
                let o = self.obj(source);
                // (a spell resolving: what was spent to cast it, Unexplained Vision's adamant)
                (o.zone == Zone::Stack || o.cast || (o.zone != Zone::Battlefield && o.cast_lki))
                    && o.spent_colors[color.index()] >= *n
            }
            // `CastFromEverywhereSourceCondition`: the permanent, or as it last was on the battlefield
            Condition::CastFromEverywhere => {
                let o = self.obj(source);
                o.cast || (o.zone != Zone::Battlefield && o.cast_lki)
            }
            Condition::CastFromHand => {
                let o = self.obj(source);
                o.cast_from == Some(Zone::Hand)
                    && (o.zone == Zone::Stack || o.cast || (o.zone != Zone::Battlefield && o.cast_lki))
            }
            Condition::Raid => self.player(you).attacked,
            Condition::AvatarAangAllFourBends => {
                self.bending_this_turn.iter().any(|&(s, mask)| s == you && mask == 0b1111)
            }
            Condition::WeatheredSentinelsCanAttackSomeone => (0..self.seats())
                .any(|s| s != you && !self.player(s).lost && self.player(s).attacked_players_last_turn.contains(&you)),
            Condition::KrovikanVampireDealtDamageDied => {
                let zcc = self.obj(source).zcc;
                self.krovikan_died.iter().any(|&(v, vz, _, _)| v == source && vz == zcc)
            }
            Condition::DemonOfFatesDesignUnused => {
                let zcc = self.obj(source).zcc;
                !self.watch.used_alt_cost_sources.contains(&(source, zcc))
            }
            Condition::SourceHasOtherActivatedAbility => self.obj(source).def.abilities.iter().any(|a| {
                a.activated().is_some()
                    || (a.mana().is_some()
                        && !matches!(
                            a,
                            AbilityDef::ManaAbility { make: crate::card::ManaMake::TazriCreatureColors, .. }
                        ))
            }),
            Condition::CitysBlessing => self.player(you).citys_blessing,
            Condition::MaxSpeed => self.player(you).speed >= 4,
            // (Java's `StoriedContinuousEffect` gives it as effects apply, before the engine's next state check)
            Condition::EnduringStory => self.player(you).enduring_story || self.storied_now(you),
            // a permanent cast with its gift promised ("when this enters, if the gift was promised"); otherwise
            // only a resolving spell's conditional effect knows (`ConditionalOneShotEffect`)
            Condition::GiftPromised => self.obj(source).gift_promised,
            // the werewolves' "if no spells were cast last turn" (not on the first turn) and "if a player cast two
            // or more spells last turn"
            Condition::NoSpellsLastTurn => self.turn >= 2 && self.players.iter().all(|p| p.spells_cast_last_turn == 0),
            Condition::TwoSpellsLastTurn => self.players.iter().any(|p| p.spells_cast_last_turn >= 2),
            Condition::TargetPlayerLifeAtMost { n } => self
                .resolving_item
                .as_ref()
                .and_then(|it| it.targets.first().and_then(|ts| ts.first()))
                .and_then(|t| if let Target::Player(p) = t { Some(*p) } else { None })
                .is_some_and(|p| self.player(p).life <= *n),
            Condition::TriggersLimitEachGame { .. } => true,
            Condition::CreaturesDiedThisTurnAtLeast { n } => self.creatures_died >= *n,
            Condition::PlayersLostGameAtLeast { n } => self.players.iter().filter(|p| p.lost).count() as u32 >= *n,
            Condition::SacrificedSubtypeThisTurnAtLeast { subtype, n } => {
                self.watch
                    .sacrificed_subtypes
                    .iter()
                    .filter(|(s, subs)| *s == you && subs.iter().any(|x| x.eq_ignore_ascii_case(subtype)))
                    .count() as u32
                    >= *n
            }
            Condition::Revolt => self.player(you).permanent_left,
            Condition::MyTurnBeforeAttackersDeclared => {
                self.active == Some(you)
                    && matches!(
                        self.step,
                        Some(Step::Untap | Step::Upkeep | Step::Draw | Step::PrecombatMain | Step::BeginCombat)
                    )
            }
            Condition::BeforeAttackersDeclared => {
                matches!(
                    self.step,
                    Some(Step::Untap | Step::Upkeep | Step::Draw | Step::PrecombatMain | Step::BeginCombat)
                )
            }
            Condition::EqualPermanentsAsOpponent => {
                let mine = self.battlefield.iter().filter(|&&o| self.obj(o).controller == you).count();
                (0..self.seats())
                    .filter(|&s| s != you && !self.player(s).lost)
                    .any(|s| self.battlefield.iter().filter(|&&o| self.obj(o).controller == s).count() == mine)
            }
            Condition::NotActivatedExhaustThisTurn => !self.watch.exhaust_activated.contains(&you),
            Condition::TargetCreaturePowerAtLeast { n } => {
                self.resolving_item.as_ref().and_then(|i| i.targets.first()?.first().copied()).is_some_and(
                    |t| match t {
                        Target::Obj(o) => self.obj(o).zone == Zone::Battlefield && self.power_toughness(o).0 >= *n,
                        Target::Player(_) => false,
                    },
                )
            }
            Condition::SourceAndTwoOtherAttackedThisCombat => {
                self.combat_groups.iter().any(|g| g.attacker == source)
                    && self.combat_groups.iter().filter(|g| g.attacker != source).count() >= 2
            }
            Condition::AllLandsAreSubtype { subtype } => {
                let mut any = false;
                let mut all = true;
                for &o in self.battlefield.iter() {
                    if self.has_type(o, CardType::Land) {
                        any = true;
                        if !self.has_subtype(o, subtype) {
                            all = false;
                            break;
                        }
                    }
                }
                any && all
            }
            Condition::IsStep { step, only_yours } => {
                self.step.is_some_and(|st| st.name() == step.as_str()) && (!*only_yours || self.active == Some(you))
            }
            Condition::IsPhase { phase, only_yours } => {
                self.step.is_some_and(|st| {
                    let cur = match st {
                        Step::Untap | Step::Upkeep | Step::Draw => "BEGINNING",
                        Step::PrecombatMain => "PRECOMBAT_MAIN",
                        Step::BeginCombat
                        | Step::DeclareAttackers
                        | Step::DeclareBlockers
                        | Step::FirstCombatDamage
                        | Step::CombatDamage
                        | Step::EndCombat => "COMBAT",
                        Step::PostcombatMain => "POSTCOMBAT_MAIN",
                        Step::EndTurn | Step::Cleanup => "END",
                    };
                    cur == phase.as_str()
                }) && (!*only_yours || self.active == Some(you))
            }
            Condition::InstantsSorceriesCast { n } => self.player(you).instants_sorceries_cast >= *n,
            // `getStackObject`: the spell is still on the stack as it resolves, and its targets are as they last were
            // the resolving spell or ability's targets (Little Bear's trigger), else its spell's on the stack
            Condition::SourceTargets { filter, first } => {
                let resolving = self.resolving_item.as_ref().filter(|i| i.card == source);
                let mut items: Box<dyn Iterator<Item = &StackItem>> = match resolving {
                    Some(i) => Box::new(std::iter::once(i)),
                    None => Box::new(self.stack.iter().filter(|i| i.card == source && i.ability.is_none())),
                };
                items.any(|i| {
                    let n = if *first { 1 } else { usize::MAX };
                    i.targets.iter().flatten().take(n).any(|t| match t {
                        Target::Obj(o) => self.filter_matches(filter, you, Some(source), *o),
                        _ => false,
                    })
                })
            }
            Condition::SourceAttacking => self.obj(source).attacking.is_some(),
            Condition::SourceInGraveyard => self.obj(source).zone == Zone::Graveyard,
            Condition::SourceSaddled => {
                let turn = format!("saddled{}", self.turn);
                self.obj(source).marks.contains(&turn)
            }
            // `PackTacticsAbility.checkTrigger`: the attackers' power, as they are now
            Condition::AttackingPower { n } => {
                self.battlefield
                    .iter()
                    .filter(|b| self.obj(**b).attacking.is_some())
                    .map(|b| self.power_toughness(*b).0)
                    .sum::<i32>()
                    >= *n
            }
            Condition::SourcePrepared { prepared } => {
                self.obj(source).zone == Zone::Battlefield && self.obj(source).prepared_copy.is_some() == *prepared
            }
            Condition::SourceRenowned => self.obj(source).marks.iter().any(|m| m == "renowned"),
            Condition::Monstrous => self.obj(source).marks.iter().any(|m| m == "monstrous"),
            Condition::TributeNotPaid => self.obj(source).tribute == Some(false),
            Condition::ModeChosen { mode } => {
                self.obj(source).marks.iter().any(|m| m.strip_prefix("mode:") == Some(mode))
            }
            Condition::SourceTapped => self.obj(source).tapped,
            Condition::SourceAttackedThisTurn => {
                let turn = format!("attacked{}", self.turn);
                self.obj(source).marks.contains(&turn)
            }
            Condition::SourceHasCounters => {
                let o = self.obj(source);
                let cs = if o.zone == Zone::Battlefield { &o.counters } else { &o.lki_counters };
                cs.iter().any(|(_, n)| *n > 0)
            }
            Condition::Meld { with, card_type, attacking } => {
                let s = self.obj(source);
                s.zone == Zone::Battlefield
                    && !s.phased_out
                    && s.controller == you
                    && s.owner == you
                    && (!*attacking || s.attacking.is_some())
                    && self.battlefield.iter().any(|b| {
                        let o = self.obj(*b);
                        o.controller == you
                            && o.owner == you
                            && self.has_type(*b, *card_type)
                            && self.name(*b) == *with
                            && (!*attacking || o.attacking.is_some())
                    })
            }
            Condition::SourceAttached { equipment } => self.battlefield.iter().any(|b| {
                self.attached(*b) == Some(source)
                    && (self.has_type(*b, CardType::Enchantment) || *equipment && self.has_subtype(*b, "Equipment"))
            }),
            Condition::SourceAttackingAlone => {
                self.obj(source).attacking.is_some()
                    && self.battlefield.iter().filter(|b| self.obj(**b).attacking.is_some()).count() == 1
            }
            Condition::AttackedOrBlockedThisCombat => {
                let o = self.obj(source);
                o.attacking.is_some() || !o.blocking.is_empty() || o.blocks > 0
            }
            Condition::SacrificedThisTurn { n } => self.player(you).sacrificed as i32 >= *n,
            Condition::ClassLevel { n } => {
                let o = self.obj(source);
                (if o.zone == Zone::Battlefield { o.class_level } else { o.lki_class_level }) >= *n
            }
            Condition::CardsInGraveyard { filter, n } => {
                let g = &self.player(you).graveyard;
                g.iter().filter(|c| self.filter_matches(filter, you, Some(source), **c)).count() as i32 >= *n
            }
            Condition::OpponentControlsMore { filter } => {
                let count = |p: Seat| {
                    self.battlefield
                        .iter()
                        .filter(|b| {
                            self.obj(**b).controller == p && self.filter_matches(filter, you, Some(source), **b)
                        })
                        .count()
                };
                (0..self.seats()).any(|p| p != you && count(p) > count(you))
            }
            Condition::OpponentMoreLife => {
                (0..self.seats()).any(|p| p != you && self.player(p).life > self.player(you).life)
            }
            Condition::CardsInHandAtMost { n } => self.player(you).hand.len() <= *n,
            Condition::OpponentMoreCards => {
                (0..self.seats()).any(|p| p != you && self.player(p).hand.len() > self.player(you).hand.len())
            }
            Condition::OpponentsLostLife => (0..self.seats()).any(|p| p != you && self.player(p).life_lost > 0),
            Condition::Hate => {
                (0..self.seats()).any(|p| p != you && self.player(p).life_lost > self.player(p).life_lost_combat)
            }
            Condition::SourceIsEnchantment => self.has_type(source, CardType::Enchantment),
            Condition::AttackedThisStep => self.battlefield.iter().any(|o| self.obj(*o).attacking == Some(you)),
            Condition::OpponentDealtNoncombatDamageLastTurn => {
                self.players.iter().enumerate().any(|(i, p)| i != you && p.noncombat_damaged_last_turn)
            }
            Condition::YouAreMonarch => self.monarch == Some(you),
            Condition::WasMonarchAtTurnStart => self.monarch_at_turn_start == Some(you),
            Condition::MonarchIsNotSet => self.monarch.is_none(),
            Condition::CardsInAnyLibrary { cmp, n } => {
                self.players.iter().any(|p| cmp.holds(p.library.len() as i32, *n))
            }
            Condition::MostCommonColor { color, mono } => {
                let mut counts = [0u32; 5];
                for &o in self.battlefield.iter() {
                    for c in self.colors(o) {
                        counts[c.index()] += 1;
                    }
                }
                let most = counts.iter().copied().max().unwrap_or(0);
                most > 0
                    && counts[color.index()] == most
                    && (!*mono || counts.iter().filter(|&&n| n == most).count() == 1)
            }
            Condition::HaveInitiative => self.initiative == Some(you),
            Condition::CastXAtLeast { n } => self.obj(source).cast_x >= *n,
            Condition::Freerunning => self
                .watch
                .combat_damaged_subtypes
                .iter()
                .any(|(s, subs)| *s == you && subs.iter().any(|t| t == "Assassin")),
            Condition::Prowl => {
                let my_subs = &self.obj(source).def.subtypes;
                !my_subs.is_empty()
                    && self
                        .watch
                        .combat_damaged_subtypes
                        .iter()
                        .any(|(s, subs)| *s == you && subs.iter().any(|t| my_subs.iter().any(|m| m == t)))
            }
            Condition::Paired => self.obj(source).zone == Zone::Battlefield && self.obj(source).paired_with.is_some(),
            Condition::SoulbondSelfCanPair => {
                let s = self.obj(source);
                s.zone == Zone::Battlefield
                    && s.controller == you
                    && self.has_type(source, CardType::Creature)
                    && s.paired_with.is_none()
                    && self.battlefield.iter().any(|o| {
                        *o != source
                            && self.obj(*o).controller == you
                            && self.has_type(*o, CardType::Creature)
                            && self.obj(*o).paired_with.is_none()
                    })
            }
            Condition::SoulbondOtherCanPair => {
                let s = self.obj(source);
                s.zone == Zone::Battlefield
                    && s.controller == you
                    && self.has_type(source, CardType::Creature)
                    && s.paired_with.is_none()
                    && self.battlefield.iter().any(|o| {
                        *o != source
                            && self.obj(*o).controller == you
                            && self.has_type(*o, CardType::Creature)
                            && self.obj(*o).paired_with.is_none()
                    })
            }
            Condition::Flipped => self.obj(source).zone == Zone::Battlefield && self.obj(source).flipped,
            Condition::TwoOrMoreOpponents => self.opponents_of(you).len() >= 2,
            Condition::Never => false,
            Condition::MyTurn => self.active == Some(you),
            Condition::MyMainPhase => {
                self.active == Some(you) && matches!(self.step, Some(Step::PrecombatMain | Step::PostcombatMain))
            }
            Condition::SorcerySpeed => {
                self.active == Some(you)
                    && matches!(self.step, Some(Step::PrecombatMain | Step::PostcombatMain))
                    && self.stack.is_empty()
                    && !self.paying_mana
            }
            Condition::InstantSpeed => !self.paying_mana,
            Condition::FirstCombatPhase => !self.combat_phase_done,
            Condition::AfterBlockersAreDeclared => {
                !matches!(self.step, Some(Step::BeginCombat | Step::DeclareAttackers))
            }
            Condition::AfterCombat => matches!(self.step, Some(Step::PostcombatMain | Step::EndTurn | Step::Cleanup)),
            Condition::Morbid => self.creature_died,
            Condition::CompletedDungeon => !self.player(you).completed_dungeons.is_empty(),
            Condition::Landfall => self.player(you).lands_entered > 0,
            Condition::PlayedLand => self.player(you).lands_played > 0,
            Condition::OpponentDealtDamage => self.damaged_players.iter().any(|(_, _, p)| *p != you),
            Condition::CardsInExile { n } => self.exile.len() >= *n,
            Condition::Delirium => {
                self.value(&Amount::Of(crate::card::Value::CardTypesInYourGraveyard), you, source, 0) >= 4
            }
            Condition::FlierCast => self.player(you).flier_cast,
            Condition::YouGainedLife => self.player(you).life_gained > 0,
            Condition::LifeGained { cmp, n } => cmp.holds(self.player(you).life_gained, *n),
            Condition::DrewCards { n } => self.player(you).drawn >= *n,
            Condition::ExiledCardTypes { n } => {
                let zcc = self.obj(source).zcc;
                let mut types: Vec<CardType> = Vec::new();
                for (_, _, c) in self
                    .exiled_for_source
                    .iter()
                    .filter(|(s, z, c)| *s == source && *z == zcc && self.obj(*c).zone == Zone::Exile)
                {
                    for t in &self.obj(*c).def.types {
                        if !types.contains(t) {
                            types.push(*t);
                        }
                    }
                }
                types.len() >= *n
            }
            Condition::Solved => self.obj(source).zone == Zone::Battlefield && self.obj(source).solved,
            Condition::SourceEnteredThisTurn => self.obj(source).entered_turn == self.turn,
            Condition::StartingTown => self.active == Some(you) && self.turn.div_ceil(self.seats() as u32) <= 3,
            Condition::LifeCompare { who, cmp, n, from_starting } => {
                let threshold = if *from_starting { self.starting_life + *n } else { *n };
                (0..self.seats())
                    .filter(|s| {
                        if who == "active" {
                            self.active == Some(*s)
                        } else if who == "you" {
                            *s == you
                        } else {
                            *s != you
                        }
                    })
                    .any(|s| cmp.holds(self.player(s).life, threshold))
            }
            Condition::Suspended => self.obj(source).suspended && self.obj(source).zone == Zone::Exile,
            Condition::TopLibraryCardType { card_type } => {
                self.player(you).library.first().is_some_and(|c| self.has_type(*c, *card_type))
            }
            Condition::EachPlayerCardsInHand { cmp, n } => {
                (0..self.seats()).all(|s| cmp.holds(self.player(s).hand.len() as i32, *n))
            }
            Condition::ColorlessManaSpent { n } => {
                let o = self.obj(source);
                (o.zone == Zone::Stack || o.cast || (o.zone != Zone::Battlefield && o.cast_lki))
                    && o.mana_spent.saturating_sub(o.spent_colors.iter().sum::<u32>()) >= *n
            }
            Condition::Permanents { filter, cmp, n, all } => {
                let count = self
                    .battlefield
                    .iter()
                    .filter(|b| {
                        (*all || self.obj(**b).controller == you) && self.filter_matches(filter, you, Some(source), **b)
                    })
                    .count() as i32;
                cmp.holds(count, *n)
            }
            Condition::SourceCounter { name, n } => {
                let o = self.obj(source);
                matches!(o.zone, Zone::Battlefield | Zone::Exile) && o.counter(name) >= *n
            }
            Condition::Value { of, cmp, n } => cmp.holds(self.value(of, you, source, 0), *n),
            Condition::CastFrom { zone } => {
                let z = match zone.as_str() {
                    "graveyard" => Zone::Graveyard,
                    "exile" => Zone::Exile,
                    _ => Zone::Hand,
                };
                let o = self.obj(source);
                o.cast_from == Some(z)
                    && match o.zone {
                        Zone::Stack => true,
                        Zone::Battlefield => o.cast,
                        _ => o.cast_lki,
                    }
            }
            Condition::OpponentPoison { n } => (0..self.seats()).any(|p| {
                p != you
                    && self.player(p).counters.iter().filter(|(k, _)| k == "poison").map(|(_, c)| *c).sum::<i32>() >= *n
            }),
            Condition::AnotherFlyingEnteredThisTurn => self.watch.entered_permanents.iter().any(|(id, _, ctrl)| {
                *ctrl == you
                    && *id != source
                    && self.has_type(*id, CardType::Creature)
                    && self.has_ability(*id, &AbilityDef::FlyingAbility)
            }),
            Condition::AttackedWithSubtypeThisTurn { subtype } => self
                .attacked_this_turn
                .iter()
                .any(|(id, _)| self.obj(*id).controller == you && self.has_subtype(*id, subtype)),
            Condition::StartingDeckAtLeast { n } => {
                self.objs.iter().filter(|o| o.owner == you && !o.token && o.zone != Zone::Outside).count() >= *n
            }
            Condition::BeforeBlockersOrBeforeCombat => matches!(
                self.step,
                Some(
                    Step::Untap
                        | Step::Upkeep
                        | Step::Draw
                        | Step::PrecombatMain
                        | Step::BeginCombat
                        | Step::DeclareAttackers
                )
            ),
            Condition::SacrificedCostMatches { filter } => self.resolving_item.as_ref().is_some_and(|i| {
                i.sacrificed.first().is_some_and(|&o| self.filter_matches(filter, you, Some(source), o))
            }),
            Condition::AttackedPlayerPoisoned => self.combat_groups.iter().filter(|g| g.left.is_none()).any(|g| {
                self.obj(g.attacker).attacking.is_some_and(|def| {
                    self.player(def).counters.iter().filter(|(k, _)| k == "poison").map(|(_, c)| *c).sum::<i32>() > 0
                })
            }),
            Condition::OpponentGraveyard { n } => {
                (0..self.seats()).any(|p| p != you && self.player(p).graveyard.len() >= *n)
            }
            Condition::Void => self.void_this_turn,
            Condition::SourceEquipped => {
                self.obj(source).zone == Zone::Battlefield
                    && self.attachments(source).any(|a| self.has_subtype(a, "Equipment"))
            }
            Condition::SourceTappedIs { v } => {
                self.obj(source).zone == Zone::Battlefield && self.obj(source).tapped == *v
            }
            Condition::SourceMatches { filter } => self.filter_matches(filter, you, Some(source), source),
            Condition::AttachedMatches { filter } => {
                self.obj(source).zone == Zone::Battlefield
                    && self.attached(source).is_some_and(|a| self.filter_matches(filter, you, Some(source), a))
            }
            Condition::Not { x } => !self.condition_holds(Some(x), you, source),
            Condition::And { xs } => xs.iter().all(|x| self.condition_holds(Some(x), you, source)),
            Condition::Or { xs } => xs.iter().any(|x| self.condition_holds(Some(x), you, source)),
            Condition::MoreCardsInHandThanOpponents => {
                let mine = self.player(you).hand.len();
                (0..self.seats())
                    .filter(|s| *s != you && !self.player(*s).lost)
                    .all(|s| mine > self.player(s).hand.len())
            }
            Condition::BeforeBlockersAreDeclared => self.step.is_some_and(|s| s < Step::DeclareBlockers),
            Condition::ControlCommander => self
                .player(you)
                .commanders
                .iter()
                .any(|c| self.obj(*c).zone == Zone::Battlefield && self.obj(*c).controller == you),
            Condition::ControlACommander => {
                self.battlefield.iter().any(|id| self.obj(*id).is_commander && self.obj(*id).controller == you)
            }
            Condition::AnyGraveyardAtLeast { n } => {
                (0..self.seats()).any(|s| !self.player(s).lost && self.player(s).graveyard.len() >= *n)
            }
            Condition::SourceDoesntHaveDefender => {
                self.obj(source).zone == Zone::Battlefield && !self.has_ability(source, &AbilityDef::DefenderAbility)
            }
            Condition::JaceLoyaltyAtLeast { n } => {
                let total: i32 = self
                    .battlefield
                    .iter()
                    .filter(|&&b| {
                        self.obj(b).controller == you
                            && self.has_type(b, CardType::Planeswalker)
                            && self.has_subtype(b, "Jace")
                    })
                    .map(|&b| self.obj(b).counter("loyalty"))
                    .sum();
                total >= *n
            }
            Condition::NoCreatureAttackingYou => !self
                .battlefield
                .iter()
                .any(|&b| self.obj(b).attacking == Some(you) && self.obj(b).attacking_pw.is_none()),
        }
    }

    /// Whether a static ability's effect, from `src`, gives `id` the ability.
    /// Whether a player has an ability from a static ability of theirs (`GainAbilityControllerEffect`)
    pub fn player_has(&self, seat: Seat, ability: &AbilityDef) -> bool {
        fn gives(g: &Game, e: &EffectDef, src: ObjId, you: Seat, ability: &AbilityDef) -> bool {
            match e {
                EffectDef::GainAbilityControllerEffect { ability: given, .. } => **given == *ability,
                EffectDef::ConditionalContinuousEffect { effect, condition } => {
                    g.condition_holds(Some(condition), you, src) && gives(g, effect, src, you, ability)
                }
                _ => false,
            }
        }
        (*ability == AbilityDef::HexproofAbility && self.player(seat).hexproof_turn == Some(self.turn))
            || self.any_static(|g, src, e| g.obj(src).controller == seat && gives(g, e, src, seat, ability))
            || self.eot_effects.iter().any(|(e, you, _)| {
                *you == seat
                    && matches!(e, EffectDef::GainAbilityControllerEffect { ability: given, until_end_of_turn: true, .. }
                        if **given == *ability)
            })
            || self.player_abilities_until_next_turn.iter().any(|(you, given, _)| *you == seat && given == ability)
    }

    /// The cards in `source`'s exile zone for the permanent it is now (`UnlicensedHearseValue`): each card once, and
    /// only while it's still in exile (one Processor Assault put into a graveyard is out, and exiled again it's in
    /// once)
    pub fn exiled_with_source_count(&self, source: ObjId) -> i32 {
        let zcc = self.obj(source).zcc;
        let mut cards: Vec<ObjId> = Vec::new();
        for (s, z, c) in self.exiled_for_source.iter() {
            if *s == source && *z == zcc && self.obj(*c).zone == Zone::Exile && !cards.contains(c) {
                cards.push(*c);
            }
        }
        cards.len() as i32
    }

    /// Whether a player has protection from `source` (`PlayerImpl.hasProtectionFrom`): a static ability of theirs
    /// gives them protection whose filter `source` matches (Absolute Virtue's "protection from each of your
    /// opponents": a source an opponent controls)
    pub fn player_protected_from(&self, seat: Seat, source: ObjId) -> bool {
        fn gives(g: &Game, e: &EffectDef, src: ObjId, you: Seat, source: ObjId) -> bool {
            match e {
                EffectDef::GainAbilityControllerEffect { ability, .. } => match &**ability {
                    AbilityDef::ProtectionAbility { filter, permanent_only } => {
                        (!*permanent_only || g.obj(source).zone == Zone::Battlefield)
                            && g.filter_matches(filter, you, Some(src), source)
                    }
                    _ => false,
                },
                EffectDef::ConditionalContinuousEffect { effect, condition } => {
                    g.condition_holds(Some(condition), you, src) && gives(g, effect, src, you, source)
                }
                EffectDef::ProtectionFromChosenCardTypeControllerAndCreaturesEffect => {
                    g.obj(src).chosen_type.as_deref().is_some_and(|ct| match ct {
                        "Artifact" => g.has_type(source, CardType::Artifact),
                        "Battle" => g.has_type(source, CardType::Battle),
                        "Creature" => g.has_type(source, CardType::Creature),
                        "Enchantment" => g.has_type(source, CardType::Enchantment),
                        "Instant" => g.has_type(source, CardType::Instant),
                        "Kindred" => g.has_type(source, CardType::Kindred),
                        "Land" => g.has_type(source, CardType::Land),
                        "Planeswalker" => g.has_type(source, CardType::Planeswalker),
                        "Sorcery" => g.has_type(source, CardType::Sorcery),
                        _ => false,
                    })
                }
                _ => false,
            }
        }
        self.any_static(|g, src, e| g.obj(src).controller == seat && gives(g, e, src, seat, source))
            || self.player_abilities_until_next_turn.iter().any(|(you, ability, src)| {
                *you == seat
                    && matches!(ability, AbilityDef::ProtectionAbility { filter, .. }
                        if self.filter_matches(filter, seat, Some(*src), source))
            })
    }

    /// All active `LandwalkAbility` filters on `id`, covering printed, granted, and static grants (e.g.
    /// `Trailblazer's Boots` granting nonbasic landwalk).
    pub fn landwalk_filters(&self, id: ObjId) -> Vec<Filter> {
        let o = self.obj(id);
        let mut out = Vec::new();
        let is_lost = |ability: &AbilityDef| -> bool {
            if o.zone == Zone::Battlefield && self.land_loses_non_mana_abilities(id) {
                return true;
            }
            if !self.lost_until_eot.is_empty()
                && self
                    .lost_until_eot
                    .iter()
                    .any(|(x, z, a, t)| *x == id && *z == o.zcc && a == ability && *t == self.turn)
            {
                return true;
            }
            if !self.lost_until_turn_of.is_empty()
                && self.lost_until_turn_of.iter().any(|(x, z, a, _)| *x == id && *z == o.zcc && a == ability)
            {
                return true;
            }
            if !self.lost_while_on_bf.is_empty()
                && self.lost_while_on_bf.iter().any(|(x, z, a)| *x == id && *z == o.zcc && a == ability)
            {
                return true;
            }
            false
        };
        let mut push_unique = |f: &Filter, ab: &AbilityDef| {
            if !is_lost(ab) && !out.contains(f) {
                out.push(f.clone());
            }
        };
        let lost_all = o.zone == Zone::Battlefield
            && (o.lost_all != 0
                || o.lost_abilities.as_ref().is_some_and(|(s, z, _)| {
                    let a = self.obj(*s);
                    a.zcc == *z && a.zone == Zone::Battlefield && self.attached(*s) == Some(id)
                }));
        if !lost_all {
            for ab in &o.def.abilities {
                if let AbilityDef::LandwalkAbility { filter, .. } = ab {
                    push_unique(filter, ab);
                }
            }
        }
        if o.zone != Zone::Battlefield {
            return out;
        }
        for g in
            self.grants.iter().chain(self.grants_eoc.iter()).chain(self.grants_until_next_eot.iter().map(|(_, _, g)| g))
        {
            if g.target == id && g.zcc == o.zcc {
                if let AbilityDef::LandwalkAbility { filter, .. } = &g.ability {
                    push_unique(filter, &g.ability);
                }
            }
        }
        for (src, src_zcc, tgt, tgt_zcc, ab) in &self.while_tapped_grants {
            if *tgt == id
                && *tgt_zcc == o.zcc
                && self.obj(*src).zone == Zone::Battlefield
                && self.obj(*src).zcc == *src_zcc
                && self.obj(*src).tapped
            {
                if let AbilityDef::LandwalkAbility { filter, .. } = ab {
                    push_unique(filter, ab);
                }
            }
        }
        let lost_at = self.abilities_lost_at(id);
        let collect_static = |e: &EffectDef, src: ObjId, you: Seat, out_filters: &mut Vec<Filter>| {
            fn walk(
                g: &Game,
                e: &EffectDef,
                src: ObjId,
                you: Seat,
                id: ObjId,
                is_lost: &dyn Fn(&AbilityDef) -> bool,
                out_filters: &mut Vec<Filter>,
            ) {
                match e {
                    EffectDef::GainAbilityAllEffect { ability: given, filter, exclude_source, .. } => {
                        if let AbilityDef::LandwalkAbility { filter: lf, .. } = given.as_ref() {
                            if !(*exclude_source && id == src)
                                && g.filter_matches(filter, you, Some(src), id)
                                && !is_lost(given)
                                && !out_filters.contains(lf)
                            {
                                out_filters.push(lf.clone());
                            }
                        }
                    }
                    EffectDef::GainAbilityControlledEffect { ability: given, filter, exclude_source, .. } => {
                        if let AbilityDef::LandwalkAbility { filter: lf, .. } = given.as_ref() {
                            if !(*exclude_source && id == src)
                                && g.obj(id).controller == you
                                && g.filter_matches(filter, you, Some(src), id)
                                && !is_lost(given)
                                && !out_filters.contains(lf)
                            {
                                out_filters.push(lf.clone());
                            }
                        }
                    }
                    EffectDef::GainAbilitySourceEffect { ability: given, duration } => {
                        if let AbilityDef::LandwalkAbility { filter: lf, .. } = given.as_ref() {
                            if *duration != Duration::WhileOnStack
                                && id == src
                                && !is_lost(given)
                                && !out_filters.contains(lf)
                            {
                                out_filters.push(lf.clone());
                            }
                        }
                    }
                    EffectDef::GainAbilityAttachedEffect { ability: given, .. } => {
                        if let AbilityDef::LandwalkAbility { filter: lf, .. } = given.as_ref() {
                            if g.attached(src) == Some(id) && !is_lost(given) && !out_filters.contains(lf) {
                                out_filters.push(lf.clone());
                            }
                        }
                    }
                    EffectDef::GainAbilityPairedEffect { ability: given } => {
                        if let AbilityDef::LandwalkAbility { filter: lf, .. } = given.as_ref() {
                            let paired = g.obj(src).paired_with.is_some_and(|(other, oz)| {
                                g.obj(other).zone == Zone::Battlefield
                                    && g.obj(other).zcc == oz
                                    && (id == src || id == other)
                            });
                            if paired && !is_lost(given) && !out_filters.contains(lf) {
                                out_filters.push(lf.clone());
                            }
                        }
                    }
                    EffectDef::ConditionalContinuousEffect { effect, condition }
                        if g.condition_holds(Some(condition), you, src) =>
                    {
                        walk(g, effect, src, you, id, is_lost, out_filters);
                    }
                    _ => {}
                }
            }
            walk(self, e, src, you, id, &is_lost, out_filters);
        };
        for src in self.battlefield.iter().chain(self.command.iter()).chain(self.graveyard_statics.iter()) {
            let s = self.obj(*src);
            let in_gy = s.zone == Zone::Graveyard;
            let ctrl = if in_gy { s.owner } else { s.controller };
            if lost_at.is_some_and(|at| !in_gy && self.static_at(*src) < at) {
                continue;
            }
            for a in &s.def.abilities {
                if let AbilityDef::SimpleStaticAbility { effects, graveyard, .. } = a {
                    if *graveyard != in_gy {
                        continue;
                    }
                    if s.zone == Zone::Command && s.is_commander && !a.static_works_in_command_zone() {
                        continue;
                    }
                    for e in effects {
                        collect_static(e, *src, ctrl, &mut out);
                    }
                }
            }
        }
        out
    }

    pub fn static_gives(&self, e: &EffectDef, src: ObjId, you: Seat, id: ObjId, ability: &AbilityDef) -> bool {
        match e {
            EffectDef::GainAbilityAllEffect { ability: given, filter, exclude_source, .. } => {
                **given == *ability
                    && !(*exclude_source && id == src)
                    && self.filter_matches(filter, you, Some(src), id)
            }
            EffectDef::GainAbilityControlledEffect { ability: given, filter, exclude_source, .. } => {
                **given == *ability
                    && !(*exclude_source && id == src)
                    && self.obj(id).controller == you
                    && self.filter_matches(filter, you, Some(src), id)
            }
            EffectDef::GainAbilitySourceEffect { ability: given, duration } => {
                *duration != Duration::WhileOnStack && **given == *ability && id == src
            }
            EffectDef::GainAbilityAttachedEffect { ability: given, .. } => {
                **given == *ability && self.attached(src) == Some(id)
            }
            EffectDef::GainAbilityPairedEffect { ability: given } => {
                **given == *ability
                    && self.obj(src).paired_with.is_some_and(|(other, oz)| {
                        self.obj(other).zone == Zone::Battlefield
                            && self.obj(other).zcc == oz
                            && (id == src || id == other)
                    })
            }
            EffectDef::ConditionalContinuousEffect { effect, condition } => {
                self.static_gives(effect, src, you, id, ability) && self.condition_holds(Some(condition), you, src)
            }
            _ => false,
        }
    }

    /// Power and toughness with continuous effects applied: static abilities of permanents, then resolved boosts
    /// (layer 7c; everything here only adds, so the order doesn't matter yet).
    pub fn power_toughness(&self, id: ObjId) -> (i32, i32) {
        self.power_toughness_layers(id, true)
    }

    /// Power and toughness before counters and boosts: the printed values with layers 7a and 7b applied (Java's
    /// `MageInt.getModifiedBaseValue`)
    pub fn base_power_toughness(&self, id: ObjId) -> (i32, i32) {
        self.power_toughness_layers(id, false)
    }

    fn power_toughness_layers(&self, id: ObjId, boosts: bool) -> (i32, i32) {
        let o = self.obj(id);
        let (mut p, mut t) = (o.def.power, o.def.toughness);
        if o.zone != Zone::Battlefield {
            return (p, t);
        }
        // layer 7a: characteristic-defining abilities (that an Aura's base power and toughness in layer 7b replace:
        // Collective Drone enchanted by Ensoul Artifact is 5/5)
        let ensouled = o.becomes_base.is_some()
            && self.battlefield.iter().any(|a| {
                self.obj(*a).def.abilities.iter().any(|b| {
                    matches!(b, AbilityDef::SimpleStaticAbility { effects, .. }
                    if effects.iter().any(|e| match e {
                        EffectDef::BecomesCreatureAttachedEffect { .. } => self.attached(*a) == Some(id),
                        EffectDef::BecomesCreatureAllEffect { filter, duration: Duration::WhileOnBattlefield, .. } => {
                            self.filter_matches(filter, self.obj(*a).controller, Some(*a), id)
                        }
                        _ => false,
                    }))
                })
            });
        for a in o.def.abilities.iter().filter(|_| !ensouled && self.abilities_lost_at(id).is_none()) {
            if let AbilityDef::SimpleStaticAbility { effects, .. } = a {
                for mut e in effects {
                    let mut inner = e;
                    while let EffectDef::ConditionalContinuousEffect { effect, .. } = inner {
                        inner = effect;
                    }
                    if !matches!(
                        inner,
                        EffectDef::SetBasePowerSourceEffect { .. }
                            | EffectDef::SetBaseToughnessSourceEffect { .. }
                            | EffectDef::SetBasePowerToughnessPlusOneSourceEffect { .. }
                            | EffectDef::SetBasePowerToughnessAmountSourceEffect { .. }
                            | EffectDef::SetBasePowerToughnessSourceEffect { .. }
                    ) {
                        continue;
                    }
                    let mut active = true;
                    while let EffectDef::ConditionalContinuousEffect { effect, condition } = e {
                        if !self.condition_holds(Some(condition), o.controller, id) {
                            active = false;
                            break;
                        }
                        e = effect;
                    }
                    if !active {
                        continue;
                    }
                    if let EffectDef::SetBasePowerSourceEffect { amount } = e {
                        p = self.value(amount, o.controller, id, 0);
                    }
                    if let EffectDef::SetBaseToughnessSourceEffect { amount } = e {
                        t = self.value(amount, o.controller, id, 0);
                    }
                    if let EffectDef::SetBasePowerToughnessPlusOneSourceEffect { amount } = e {
                        p = self.value(amount, o.controller, id, 0);
                        t = p + 1;
                    }
                    if let EffectDef::SetBasePowerToughnessAmountSourceEffect { amount } = e {
                        p = self.value(amount, o.controller, id, 0);
                        t = p;
                    }
                    if let EffectDef::SetBasePowerToughnessSourceEffect { count } = e {
                        if count == "exiled_with_source" {
                            // (still in its exile zone: Processor Assault puts one into a graveyard)
                            let n = self.exiled_with_source_count(id);
                            p = n;
                            t = n;
                        } else if count == "controller_life" {
                            let n = self.player(o.controller).life;
                            p = n;
                            t = n;
                        } else if count == "chosen_creature_type" {
                            if let Some(ct) = o.chosen_type.as_deref() {
                                let n = self
                                    .battlefield
                                    .iter()
                                    .filter(|b| self.has_type(**b, CardType::Creature) && self.has_subtype(**b, ct))
                                    .count() as i32;
                                p = n;
                                t = n;
                            }
                        }
                        // Harmonious Grovestrider: the lands you control
                        let counted = match count.as_str() {
                            "creatures_you_control" => Some(CardType::Creature),
                            "lands_you_control" => Some(CardType::Land),
                            "artifacts_you_control" => Some(CardType::Artifact),
                            _ => None,
                        };
                        if let Some(ty) = counted {
                            let n = self
                                .battlefield
                                .iter()
                                .filter(|b| {
                                    let x = self.obj(**b);
                                    x.controller == o.controller && self.has_type(**b, ty)
                                })
                                .count() as i32;
                            p = n;
                            t = n;
                        }
                    }
                }
            }
        }
        // layer 7b, in timestamp order: the last one sets them
        let mut set: Option<(u64, i32, i32)> = o.base_pt.map(|(bp, bt)| (o.base_pt_at, bp, bt));
        let mut later = |at: u64, bp: i32, bt: i32| {
            if set.is_none_or(|(s, _, _)| at >= s) {
                set = Some((at, bp, bt));
            }
        };
        for (x, z, bp, bt, at) in self.base_pt_until_eot.iter() {
            if *x == id && *z == o.zcc {
                later(*at, *bp, *bt);
            }
        }
        // the ones worked out as they're read, resolved and as statics: each characteristic they set, with its
        // timestamp (one setting only the power or only the toughness keeps what the others set for the other)
        let mut power_only: Option<(u64, i32)> = None;
        let mut toughness_only: Option<(u64, i32)> = None;
        let mut dynamic: Vec<(u64, Option<i32>, Option<i32>)> = Vec::new();
        for b in self
            .base_pt_sets
            .iter()
            .chain(self.base_pt_sets_until_turn.iter().map(|(_, b)| b))
            .chain(self.base_pt_sets_until_upkeep.iter().map(|(_, b)| b))
        {
            if b.id == id && b.zcc == o.zcc {
                let v =
                    |a: &Option<crate::card::Amount>| a.as_ref().map(|a| self.value(a, b.controller, b.source, b.x));
                dynamic.push((b.at, v(&b.power), v(&b.toughness)));
            }
        }
        if o.zone == Zone::Battlefield {
            let orig_len = o.printed_def.as_ref().map_or(o.def.abilities.len(), |orig| orig.abilities.len());
            for (i, a) in o.def.abilities.iter().enumerate() {
                if let AbilityDef::SimpleStaticAbility { effects, .. } = a {
                    for e in effects {
                        if let EffectDef::SetBasePtEffect {
                            power,
                            toughness,
                            target: false,
                            duration: Duration::WhileOnBattlefield,
                        } = e
                        {
                            let at = if i >= orig_len { o.entered_at.max(o.base_pt_at) } else { o.entered_at };
                            let v = |a: &Option<crate::card::Amount>| {
                                a.as_ref().map(|a| self.value(a, o.controller, id, 0))
                            };
                            dynamic.push((at, v(power), v(toughness)));
                        }
                    }
                }
            }
        }
        for (at, bp, bt) in dynamic {
            match (bp, bt) {
                (Some(bp), Some(bt)) => later(at, bp, bt),
                (Some(bp), None) if power_only.is_none_or(|(s, _)| at >= s) => power_only = Some((at, bp)),
                (None, Some(bt)) if toughness_only.is_none_or(|(s, _)| at >= s) => toughness_only = Some((at, bt)),
                _ => {}
            }
        }
        for src in self.battlefield.iter().chain(self.command.iter()) {
            let s = self.obj(*src);
            for a in &s.def.abilities {
                if let AbilityDef::SimpleStaticAbility { effects, .. } = a {
                    if s.zone == Zone::Command && s.is_commander && !a.static_works_in_command_zone() {
                        continue;
                    }
                    for e in effects {
                        if let Some((at, bp, bt)) = self.static_base_pt(e, *src, s.controller, id) {
                            later(at, bp, bt);
                        }
                    }
                }
            }
        }
        // static handlers' (`card_statics.rs`), by their timestamps with the others; one setting the toughness alone
        // keeps the power the others set
        for (at, bp, bt) in crate::rules::cards::set_pt(self, id) {
            match (bp, bt) {
                (Some(bp), Some(bt)) => later(at, bp, bt),
                (None, Some(bt)) if toughness_only.is_none_or(|(s, _)| at >= s) => toughness_only = Some((at, bt)),
                (Some(bp), None) if power_only.is_none_or(|(s, _)| at >= s) => power_only = Some((at, bp)),
                _ => {}
            }
        }
        if let Some((_, _, bp, bt)) =
            self.aquamorph_pt.iter().rev().find(|&&(aid, az, _, _)| aid == id && az == self.obj(id).zcc)
        {
            (p, t) = (*bp, *bt);
        }
        if let Some((_, bp, bt)) = set {
            (p, t) = (bp, bt);
        }
        if let Some((at, bt)) = toughness_only {
            if set.is_none_or(|(s, _, _)| at >= s) {
                t = bt;
            }
        }
        if let Some((at, bp)) = power_only {
            if set.is_none_or(|(s, _, _)| at >= s) {
                p = bp;
            }
        }
        if !boosts {
            return (p, t);
        }
        // phased out: Java's counters and the effects that read the battlefield (`getActivePermanents`) skip it;
        // what targeted it (`BoostTargetEffect`) still applies
        if o.phased_out {
            let creature = self.has_type(id, CardType::Creature);
            for b in self.boosts.iter().chain(self.boosts_eoc.iter()) {
                if b.target == id && b.zcc == o.zcc && (creature || b.noncreature_too) {
                    p += b.power;
                    t += b.toughness;
                }
            }
            return (p, t);
        }
        // +1/+1 counters change only a creature's power and toughness (a Vehicle's, while it's crewed)
        if self.has_type(id, CardType::Creature) {
            let counters = o.counter("+1/+1") - o.counter("-1/-1") + 2 * o.counter("+2/+2") - 2 * o.counter("-2/-2");
            p += counters + o.counter("+1/+0") + 2 * o.counter("+2/+0") + o.counter("+1/+2")
                - o.counter("-1/-0")
                - 2 * o.counter("-2/-1");
            t += counters + o.counter("+0/+1") + 2 * o.counter("+0/+2") + 2 * o.counter("+1/+2")
                - o.counter("-0/-1")
                - 2 * o.counter("-0/-2")
                - o.counter("-2/-1");
        }
        // hone counters: each Equipment's give the creature it equips +1/+0 apiece (`ApplyStatusEffect`, layer 7c)
        if self.has_type(id, CardType::Creature) {
            for e in self.battlefield.iter() {
                if self.attached(*e) == Some(id) && self.obj(*e).def.has_subtype("Equipment") {
                    p += self.obj(*e).counter("hone");
                }
            }
        }
        for src in self.battlefield.iter().chain(self.command.iter()) {
            let s = self.obj(*src);
            for a in &s.def.abilities {
                if let AbilityDef::SimpleStaticAbility { effects, .. } = a {
                    if s.zone == Zone::Command && s.is_commander && !a.static_works_in_command_zone() {
                        continue;
                    }
                    for e in effects {
                        let (dp, dt) = self.static_boost(e, *src, s.controller, id, t);
                        p += dp;
                        t += dt;
                    }
                }
            }
        }
        let (dp, dt) = crate::rules::cards::modify_pt(self, id);
        p += dp;
        t += dt;
        // (`BoostTargetEffect` changes only a creature: a Vehicle's boost counts once it's crewed)
        let creature = self.has_type(id, CardType::Creature);
        let mut switched = false;
        for b in self.boosts.iter().chain(self.boosts_eoc.iter()) {
            if b.target == id && b.zcc == o.zcc && (creature || b.noncreature_too) {
                p += b.power;
                t += b.toughness;
                switched ^= b.switch;
            }
        }
        for &(src, src_zcc, tgt, tgt_zcc, dp, dt) in &self.while_tapped_boosts {
            if tgt == id
                && tgt_zcc == o.zcc
                && creature
                && self.obj(src).zone == Zone::Battlefield
                && self.obj(src).zcc == src_zcc
                && self.obj(src).tapped
            {
                p += dp;
                t += dt;
            }
        }
        // layer 7d: switched power and toughness
        if switched {
            (p, t) = (t, p);
        }
        (p, t)
    }

    /// A static ability's layer 7b effect on `id`: its timestamp (its source's, or an Aura's as it was attached) and
    /// the base power and toughness
    fn static_base_pt(&self, e: &EffectDef, src: ObjId, you: Seat, id: ObjId) -> Option<(u64, i32, i32)> {
        match e {
            EffectDef::SetBasePowerToughness7bSourceEffect {
                power,
                toughness,
                duration: Duration::WhileOnBattlefield,
            } if src == id => Some((self.obj(src).entered_at, *power, *toughness)),
            EffectDef::SetBasePowerToughnessAttachedEffect { power, toughness } if self.attached(src) == Some(id) => {
                Some((self.obj(src).attached_at, *power, *toughness))
            }
            EffectDef::BurdenOfProofEffect
                if self.attached(src) == Some(id)
                    && !(self.obj(id).controller == you && self.has_subtype(id, "Detective")) =>
            {
                Some((self.obj(src).attached_at, 1, 1))
            }
            // an Aura's "enchanted … is a 1/1 Frog": its base power and toughness in timestamp order with the others
            EffectDef::BecomesCreatureAttachedEffect { token, .. } if self.attached(src) == Some(id) => {
                Some((self.obj(src).attached_at, token.power, token.toughness))
            }
            EffectDef::BecomesCreatureAllEffect { token, filter, duration: Duration::WhileOnBattlefield, .. }
                if self.filter_matches(filter, you, Some(src), id) =>
            {
                Some((self.obj(src).entered_at, token.power, token.toughness))
            }
            EffectDef::SetBasePowerToughnessAllEffect {
                power,
                toughness,
                duration: Duration::WhileOnBattlefield,
                filter,
            } if self.filter_matches(filter, you, Some(src), id) => {
                Some((self.obj(src).entered_at, self.value(power, you, src, 0), self.value(toughness, you, src, 0)))
            }
            EffectDef::ConditionalContinuousEffect { effect, condition } => {
                self.static_base_pt(effect, src, you, id).filter(|_| self.condition_holds(Some(condition), you, src))
            }
            _ => None,
        }
    }

    /// What a static ability's effect, from `src` controlled by `you`, adds to `id`'s power and toughness.
    fn static_boost(&self, e: &EffectDef, src: ObjId, you: Seat, id: ObjId, cur_t: i32) -> (i32, i32) {
        match e {
            EffectDef::BoostControlledEffect { power, toughness, filter, exclude_source, .. }
                if self.obj(id).controller == you
                    && !(*exclude_source && src == id)
                    && self.filter_matches(filter, you, Some(src), id) =>
            {
                (self.value(power, you, src, 0), self.value(toughness, you, src, 0))
            }
            EffectDef::BoostAllEffect { power, toughness, filter, exclude_source, .. }
                if !(*exclude_source && src == id) && self.filter_matches(filter, you, Some(src), id) =>
            {
                (self.value(power, you, src, 0), self.value(toughness, you, src, 0))
            }
            EffectDef::BoostAllOfChosenSubtypeEffect { power, toughness, exclude_source }
                if !(*exclude_source && src == id)
                    && self.has_type(id, CardType::Creature)
                    && self.obj(src).chosen_type.as_ref().is_some_and(|st| self.has_subtype(id, st)) =>
            {
                (self.value(power, you, src, 0), self.value(toughness, you, src, 0))
            }
            // what the effect would add first: its condition (Drowsing Tyrannodon's "a creature with power 4 or
            // greater") only for one that adds something, as Java checks it only in that effect's layer
            EffectDef::ConditionalContinuousEffect { effect, condition } => {
                let boost = self.static_boost(effect, src, you, id, cur_t);
                if boost != (0, 0) && self.condition_holds(Some(condition), you, src) {
                    boost
                } else {
                    (0, 0)
                }
            }
            // a static "this gets +N/+N" (inside a conditional one)
            EffectDef::BoostSourceEffect { power, toughness, .. } if src == id => {
                (self.value(power, you, src, 0), self.value(toughness, you, src, 0))
            }
            EffectDef::BoostEnchantedEffect { power, toughness } if self.attached(src) == Some(id) => {
                let dp = self.value(power, you, src, 0);
                let dt = if matches!(toughness, crate::card::Amount::Of(crate::card::Value::Snowblind { is_y: true })) {
                    let x_val = -self.value(
                        &crate::card::Amount::Of(crate::card::Value::Snowblind { is_y: false }),
                        you,
                        src,
                        0,
                    );
                    -(x_val.min(cur_t - 1))
                } else {
                    self.value(toughness, you, src, 0)
                };
                (dp, dt)
            }
            EffectDef::BurdenOfProofEffect
                if self.attached(src) == Some(id)
                    && self.obj(id).controller == you
                    && self.has_subtype(id, "Detective") =>
            {
                (2, 2)
            }
            EffectDef::CagedSunBoostEffect
                if self.obj(id).controller == you
                    && self.has_type(id, CardType::Creature)
                    && self.obj(src).chosen_color.is_some_and(|c| self.colors(id).contains(&c)) =>
            {
                (1, 1)
            }
            EffectDef::MoraugAttackBoostEffect
                if self.obj(id).controller == you && self.has_type(id, CardType::Creature) =>
            {
                let z = self.obj(id).zcc;
                let cnt = self.watch.creature_attack_count.iter().filter(|&&(c, cz)| c == id && cz == z).count() as i32;
                (cnt, 0)
            }
            _ => (0, 0),
        }
    }

    /// What a stack object points at, as a player sees it. A trigger nobody chose targets for ("whenever another
    /// creature enters, its controller…") is about a permanent: those that look the same are the same here, so a
    /// trigger for each of 100 tokens is 100 copies of one. Chosen targets are always themselves.
    pub fn target_looks(&self, item: &StackItem) -> Vec<Vec<TargetLook>> {
        let about = self.alike_runs
            && item.delayed.is_none()
            && item.ability.and_then(|(i, _)| self.item_def(item).abilities.get(i)).is_some_and(|a| {
                a.triggered().is_some_and(|(_, _, targets, _)| targets.is_empty()) && a.trigger_modes().is_empty()
            });
        let look = |t: &Target, zcc: Option<&u32>| match t {
            // (one that left and came back isn't what the trigger is about any more)
            Target::Obj(id) if about && zcc == Some(&self.obj(*id).zcc) => {
                self.permanent_look(*id).unwrap_or(TargetLook::Itself(*t))
            }
            _ => TargetLook::Itself(*t),
        };
        let zccs = |g: usize, i: usize| item.target_zcc.get(g).and_then(|z| z.get(i));
        let groups = item.targets.iter().enumerate();
        groups.map(|(g, group)| group.iter().enumerate().map(|(i, t)| look(t, zccs(g, i))).collect()).collect()
    }

    /// None for a permanent that isn't like any other: with attachments, blocked or blocking, face down (its
    /// controller knows which it is), or not on the battlefield any more
    fn permanent_look(&self, id: ObjId) -> Option<TargetLook> {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield
            || o.phased_out
            || o.face_down
            || o.blocked
            || !o.blocking.is_empty()
            || o.attached_to.is_some()
            || self.battlefield.iter().any(|b| self.obj(*b).attached_to.is_some_and(|(host, _)| host == id))
        {
            return None;
        }
        let (power, toughness) = self.power_toughness(id);
        Some(TargetLook::Permanent {
            name: o.def.name.clone(),
            def: LookDef(o.def.clone()),
            token: o.token,
            controller: o.controller,
            tapped: o.tapped,
            attacking: (o.attacking, o.attacking_pw),
            size: (power, toughness, o.damage),
            counters: o.counters.clone(),
        })
    }

    /// A stack object's name as Java gives it: the card's, or `stack ability (<rule text>)`.
    pub fn stack_name(&self, item: &StackItem) -> String {
        let card = self.obj(item.card);
        if let Some(d) = &item.delayed {
            return format!("stack ability ({})", d.rule);
        }
        match item.ability {
            Some((i, _)) => {
                let ability = self.item_def(item).abilities.get(i);
                let rule = ability.and_then(|a| a.on_stack()).map(|(r, ..)| r).unwrap_or("");
                let info = match ability {
                    Some(AbilityDef::TriggeredAbility { check: Some(h), .. }) => crate::rules::cards::find(h.java())
                        .and_then(|h| h.stack_info)
                        .map_or(String::new(), |f| f(self, item)),
                    _ => String::new(),
                };
                format!("stack ability ({}{info})", self.stack_rule(item, rule))
            }
            // a face-down spell is still named by its card on the stack (`Spell.getName`)
            None => card.face_up.as_ref().map_or(card.name(), |f| f.name.as_str()).to_string(),
        }
    }

    /// Resolves stack-only rule placeholders (`ThatPlayerControlsTargetAdjuster` and `{attached}` for
    /// `GainAbilityWithAttachmentEffect`).
    pub fn stack_rule(&self, item: &StackItem, rule: &str) -> String {
        // `TargetsCountAdjuster` on `CycleTriggeredAbility(DestroyTargetEffect)`: when count <= 0 Java clears the
        // target so `DestroyTargetEffect.getText` falls back to "that creature"; when count > 0 it appends the count
        if let Some(AbilityDef::TriggeredAbility { on: Trigger::Cycled, effects, targets, .. }) =
            item.ability.and_then(|(i, _)| self.item_def(item).abilities.get(i))
        {
            if let (
                [EffectDef::DestroyTargetEffect],
                [crate::card::TargetDef::TargetPermanent { min: 0, count: Some(a), .. }],
            ) = (effects.as_slice(), targets.as_slice())
            {
                let n = self.value(a, item.controller, item.card, item.x);
                if n <= 0 {
                    return "When you cycle this card, destroy that creature.".to_string();
                }
                return format!("{} (up to {n} targets).", rule.trim_end_matches('.'));
            }
            if let ([EffectDef::DestroyTargetEffect], [crate::card::TargetDef::TargetPermanent { filter, .. }]) =
                (effects.as_slice(), targets.as_slice())
            {
                if let Some(crate::card::Pred::ManaValueX { cmp, ability: true, .. }) =
                    filter.0.iter().find(|p| matches!(p, crate::card::Pred::ManaValueX { ability: true, .. }))
                {
                    let op = match cmp {
                        crate::card::Cmp::EqualTo => "==",
                        crate::card::Cmp::OrLess => "<=",
                        crate::card::Cmp::OrGreater => ">=",
                        crate::card::Cmp::FewerThan => "<",
                        crate::card::Cmp::MoreThan => ">",
                    };
                    return format!("{} (Mana Value {op} {}).", rule.trim_end_matches('.'), item.x);
                }
            }
        }
        let rule = self.that_player_rule(item, rule);
        let rule = if self.has_type(item.card, CardType::Creature) {
            rule.replace(
                "sacrifice {this} unless it attacked this turn",
                "sacrifice this creature unless it attacked this turn",
            )
        } else {
            rule
        };
        if let Some((att, _)) = item.attached_source {
            if rule.contains("{attached}") {
                return rule.replace("{attached}", &self.name(att));
            }
        }
        rule
    }

    /// `ThatPlayerControlsTargetAdjuster`: on the stack, the target's name gains the player it's about, "… that
    /// player controls (controlled by B)" (in a duel, the controller's opponent)
    pub fn that_player_rule(&self, item: &StackItem, rule: &str) -> String {
        let ability = item.ability.and_then(|(i, _)| self.item_def(item).abilities.get(i));
        if let Some(AbilityDef::TriggeredAbility {
            that_player_controls: true,
            that_player_name,
            that_player_owned,
            ..
        }) = ability
        {
            let them = (item.controller + 1) % self.seats();
            if that_player_name.is_none() && rule.contains("tap target land that player controls") {
                let named = format!("tap target land (controlled by {})", crate::log::player(them));
                return rule.replacen("tap target land that player controls", &named, 1);
            }
            let name = that_player_name.as_deref().unwrap_or("that player controls");
            let how = if *that_player_owned { "owned" } else { "controlled" };
            let named = format!("{name} ({how} by {})", crate::log::player(them));
            return rule.replacen(name, &named, 1);
        }
        if let Some(AbilityDef::TriggeredAbility { targets, .. }) = ability {
            if targets.iter().any(|t| matches!(t, crate::card::TargetDef::TargetDefendingChoicePermanent { .. }))
                && rule.contains("target creature of defending player's choice")
            {
                return rule.replacen("target creature of defending player's choice", "target creature", 1);
            }
        }
        rule.to_string()
    }

    /// Takes an object out of whatever zone list holds it.
    pub fn remove_from_zone(&mut self, id: ObjId) {
        let (zone, owner) = {
            let o = self.obj(id);
            (o.zone, o.owner)
        };
        match zone {
            Zone::Library => self.player_mut(owner).library.retain(|x| *x != id),
            Zone::Hand => self.player_mut(owner).hand.retain(|x| *x != id),
            Zone::Graveyard => self.player_mut(owner).graveyard.retain(|x| *x != id),
            Zone::Battlefield => {
                Arc::make_mut(&mut self.battlefield).retain(|x| *x != id);
                if self.phased.contains(&id) {
                    Arc::make_mut(&mut self.phased).retain(|x| *x != id);
                }
                let o = self.obj_mut(id);
                o.phased_out = false;
                o.phased_indirect = false;
            }
            Zone::Exile => Arc::make_mut(&mut self.exile).retain(|x| *x != id),
            Zone::Command => Arc::make_mut(&mut self.command).retain(|x| *x != id),
            Zone::Outside => {
                let p = self.player_mut(owner);
                p.outside.retain(|x| *x != id);
                p.sideboard = p.sideboard.saturating_sub(1);
            }
            Zone::Stack => {
                Arc::make_mut(&mut self.stack).retain(|x| x.card != id || x.ability.is_some() || x.delayed.is_some())
            }
        }
    }

    /// Moves an object to a zone (its owner's, for hands, libraries and graveyards), at the end of that zone's list
    /// (a library's bottom). A permanent leaving the battlefield forgets its state.
    ///
    /// A creature going from the battlefield to a graveyard dies: its "when this dies" triggers wait. A token that
    /// leaves the battlefield is gone (it goes to no zone's list).
    pub fn move_to(&mut self, id: ObjId, zone: Zone) {
        let from = self.obj(id).zone;
        self.obj_mut(id).countered_spell_lki = None;
        let attachments: Vec<(ObjId, u32)> = if from == Zone::Battlefield && zone != Zone::Battlefield {
            self.attachments(id).map(|a| (a, self.obj(a).zcc)).collect()
        } else {
            Vec::new()
        };
        let requested = zone;
        // a prepared permanent's copy is kept only while it stays: it can't be cast, and the next state check
        // removes it (704.5e)
        if from == Zone::Battlefield {
            if let Some(c) = self.obj_mut(id).prepared_copy.take() {
                if self.obj(c).zone == Zone::Exile {
                    self.obj_mut(c).may_play = None;
                }
            }
        }
        // flashback's exile replaces the move, whichever zone it was to (with Rest in Peace or a Leyline too, the
        // player chooses which applies)
        let flashed_to_graveyard = from == Zone::Stack && self.obj(id).flashback && zone == Zone::Graveyard;
        let zone = if from == Zone::Stack && self.obj(id).flashback { Zone::Exile } else { zone };
        // unearth / The Eighth Doctor: exiled instead, wherever it was going
        let zone = if from == Zone::Battlefield && (self.obj(id).unearthed || self.obj(id).eighth_doctor_played) {
            Zone::Exile
        } else {
            zone
        };
        // madness (`MadnessReplacementEffect`): a card with madness going from a hand to a graveyard is exiled
        // instead, and its trigger fires (`MADNESS_CARD_EXILED`)
        let own_madness = from == Zone::Hand
            && zone == Zone::Graveyard
            && self.obj(id).def.abilities.iter().any(|a| matches!(a, AbilityDef::MadnessAbility { .. }));
        let granted_madness = !own_madness
            && from == Zone::Hand
            && zone == Zone::Graveyard
            && !self.obj(id).def.cost.unpayable
            && self.battlefield.iter().any(|src| {
                let s = self.obj(*src);
                s.controller == self.obj(id).owner
                    && s.def.abilities.iter().any(|a| {
                        matches!(
                            a,
                            AbilityDef::SimpleStaticAbility { effects, .. }
                                if effects.iter().any(|e| matches!(
                                    e,
                                    EffectDef::GrantMadnessInHandEffect { filter }
                                        if self.filter_matches(filter, s.controller, Some(*src), id)
                                ))
                        )
                    })
            });
        let madness = own_madness || granted_madness;
        let zone = if madness { Zone::Exile } else { zone };
        // a disturb card's back face's "if this would be put into a graveyard from anywhere, exile it instead": the
        // back face's, on the battlefield or the stack; Java's card in a hand or library has both faces' abilities,
        // so it applies there too (Galedrifter discarded is exiled; dying as itself, it isn't)
        let disturb_exile =
            |d: &CardDef| d.abilities.iter().any(|a| matches!(a, AbilityDef::DisturbExileAbility { .. }));
        let zone = if zone == Zone::Graveyard
            && (disturb_exile(&self.obj(id).def)
                || (from != Zone::Battlefield && self.obj(id).def.transform_back.as_deref().is_some_and(disturb_exile)))
        {
            Zone::Exile
        } else {
            zone
        };
        // `PutIntoGraveFromAnywhereSourceAbility(RevealAndShuffleIntoLibrarySourceEffect)`:
        // Blightsteel Colossus, Darksteel Colossus, Nexus of Fate, Progenitus
        let shuffle_to_lib = zone == Zone::Graveyard
            && !self.obj(id).token
            && (from != Zone::Battlefield || self.abilities_lost_at(id).is_none())
            && self
                .obj(id)
                .def
                .abilities
                .iter()
                .any(|a| matches!(a, AbilityDef::PutIntoGraveShuffleIntoLibraryAbility { .. }));
        let pulmonic_to_top = !shuffle_to_lib
            && zone == Zone::Graveyard
            && from == Zone::Battlefield
            && !self.obj(id).token
            && self.abilities_lost_at(id).is_none()
            && self
                .obj(id)
                .def
                .abilities
                .iter()
                .any(|a| matches!(a, AbilityDef::PutIntoGraveToTopLibraryAbility { .. }));
        let zone = if shuffle_to_lib || pulmonic_to_top { Zone::Library } else { zone };
        // a spell's copy its own effect exiles (`ExileSpellEffect` moves the copy's card): it's in exile until the
        // next state check (704.5e), where a copy countered or moved any other way just leaves the stack
        let copy_exiled = from == Zone::Stack && zone == Zone::Exile && self.obj(id).flashback && self.obj(id).token;
        self.obj_mut(id).flashback = false;
        if !(from == Zone::Stack && zone == Zone::Battlefield) {
            self.obj_mut(id).escaped = false;
        }
        if from == Zone::Stack && zone != Zone::Battlefield {
            self.obj_mut(id).sneak_defender = None;
        }
        // Rest in Peace (two of them: the player chooses which applies); one of yours only for your cards, one for
        // cards only not for tokens, and the ones resolved this turn
        let gone = self.obj(id);
        let exiles = |e: &EffectDef, you: Seat| match e {
            EffectDef::GraveyardFromAnywhereExileReplacementEffect { only_you, cards_only, .. } => {
                (!only_you || gone.owner == you) && (!cards_only || !gone.token)
            }
            _ => false,
        };
        let rest_in_peace = self
            .battlefield
            .iter()
            .filter(|src| {
                let you = self.obj(**src).controller;
                self.obj(**src).def.abilities.iter().any(|a| match a {
                    AbilityDef::SimpleStaticAbility { effects, .. } => effects.iter().any(|e| {
                        exiles(e, you)
                            && !matches!(
                                e,
                                EffectDef::GraveyardFromAnywhereExileReplacementEffect { duration: Some(_), .. }
                            )
                    }),
                    _ => false,
                })
            })
            .count()
            + self.eot_effects.iter().filter(|(e, you, _)| exiles(e, *you)).count();
        // Leyline of the Void: an opponent's card (not a token)
        let leylines = self
            .battlefield
            .iter()
            .filter(|src| {
                let s = self.obj(**src);
                s.controller != self.obj(id).owner
                    && !self.obj(id).token
                    && s.def.abilities.iter().any(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, .. } => {
                            effects.iter().any(|e| matches!(e, EffectDef::LeylineOfTheVoidEffect))
                        }
                        _ => false,
                    })
            })
            .count();
        // Valgavoth: a card (not a token) you didn't control, going to an opponent's graveyard, exiled with it
        // (one sacrificed earlier in the same action too: Java's short-living LKI, Liliana's "each player sacrifices")
        let valgavoths: Vec<ObjId> = if zone == Zone::Graveyard && !self.obj(id).token {
            self.battlefield
                .iter()
                .copied()
                .chain(self.short_lki.iter().copied().filter(|o| *o != id && !self.battlefield.contains(o)))
                .filter(|src| {
                    let s = self.obj(*src);
                    let o = self.obj(id);
                    // a spell's controller is its stack item's (a card cast from another player's exile)
                    let controller = if from == Zone::Stack {
                        self.stack
                            .iter()
                            .find(|i| i.card == id && i.ability.is_none())
                            .map(|i| i.controller)
                            .or(self.resolving_controller.filter(|(c, _)| *c == id).map(|(_, s)| s))
                            .unwrap_or(o.controller)
                    } else {
                        o.controller
                    };
                    o.owner != s.controller
                        && (!matches!(from, Zone::Battlefield | Zone::Stack) || controller != s.controller)
                        && s.def.abilities.iter().any(|a| match a {
                            AbilityDef::SimpleStaticAbility { effects, .. } => {
                                effects.iter().any(|e| matches!(e, EffectDef::ValgavothTerrorEaterReplacementEffect))
                            }
                            _ => false,
                        })
                })
                .collect()
        } else {
            Vec::new()
        };
        // "if that card would be put into a graveyard this turn, exile it instead"
        let graveyard_exiles =
            if zone == Zone::Graveyard { self.exile_if_graveyard.iter().filter(|x| **x == id).count() } else { 0 };
        let rest_in_peace = rest_in_peace + leylines + valgavoths.len() + graveyard_exiles;
        // static handlers' `ZONE_CHANGE` replacements ("exile it instead"), counted with the engine's graveyard ones
        // for the "which first" question
        let zone = if crate::rules::cards::any_replacement(self, crate::rules::cards::EventType::ZoneChange) {
            let o = self.obj(id);
            let player = if from == Zone::Battlefield { o.controller } else { o.owner };
            let mut ev = crate::rules::cards::Event {
                target: Some(id),
                from: Some(from),
                to: Some(zone),
                ..crate::rules::cards::Event::new(crate::rules::cards::EventType::ZoneChange, player)
            };
            let others = if zone == Zone::Graveyard { rest_in_peace } else { 0 };
            let replaced = crate::rules::cards::replace_event(self, &mut ev, others);
            if replaced && ev.to == Some(from) {
                return;
            }
            ev.to.unwrap_or(zone)
        } else {
            zone
        };
        let rest_in_peace = if zone == Zone::Graveyard { rest_in_peace } else { 0 };
        let valgavoths = if zone == Zone::Graveyard { valgavoths } else { Vec::new() };
        if let Some(&v) = valgavoths.first() {
            let zcc = self.obj(v).zcc;
            self.exiled_for_source.push((v, zcc, id));
        }
        if flashed_to_graveyard && rest_in_peace > 0 {
            let o = self.obj(id);
            self.owed_choices.push(o.owner);
        }
        // with an "if it would die this turn, exile it instead" too, the creature's controller chooses which applies
        // (Snarling Gorehound under Rest in Peace)
        let dies_exiles = if from == Zone::Battlefield && zone == Zone::Graveyard {
            let zcc = self.obj(id).zcc;
            self.exile_if_dies.iter().filter(|e| **e == (id, zcc)).count()
        } else {
            0
        };
        let zone = if zone == Zone::Graveyard && rest_in_peace > 0 {
            if rest_in_peace + dies_exiles > 1 {
                let o = self.obj(id);
                self.owed_choices.push(if from == Zone::Battlefield { o.controller } else { o.owner });
            }
            Zone::Exile
        } else {
            zone
        };
        // Etching of Kumano: a creature dealt damage this turn by a source its controller controlled is exiled, also
        // when the Etching leaves in the same action (Java looks back at it)
        let etchings = if from == Zone::Battlefield
            && zone == Zone::Graveyard
            && self.has_type(id, CardType::Creature)
            && self.obj(id).damaged_by.0 == self.turn
        {
            let mask = self.obj(id).damaged_by.1;
            let here = self.battlefield.iter().filter(|b| {
                let s = self.obj(**b);
                mask & (1 << s.controller) != 0 && self.is_etching(**b)
            });
            let left = self.etchings_left.iter().filter(|(e, c, t)| {
                *t == self.turn && mask & (1 << c) != 0 && self.lookback.contains(e) && !self.battlefield.contains(e)
            });
            here.count() + left.count()
        } else {
            0
        };
        // more than one applies: Java asks the creature's controller which, though each exiles it (two "exile it
        // instead" from Scorching Dragonfire and Shock's... the same replacement twice counts as two)
        let exiles = if from == Zone::Battlefield && zone == Zone::Graveyard {
            let zcc = self.obj(id).zcc;
            self.exile_if_dies.iter().filter(|e| **e == (id, zcc)).count()
        } else {
            0
        };
        if etchings + exiles > 1 {
            let c = self.obj(id).controller;
            self.owed_choices.push(c);
        }
        let etching = etchings > 0;
        if from == Zone::Battlefield && self.is_etching(id) {
            let (c, t) = (self.obj(id).controller, self.turn);
            self.etchings_left.retain(|(_, _, x)| *x == t);
            self.etchings_left.push((id, c, t));
        }
        // "if it would die this turn, exile it instead"
        let exile_dealt_by_source = from == Zone::Battlefield
            && zone == Zone::Graveyard
            && self.has_type(id, CardType::Creature)
            && !self.damaged_by_source.is_empty()
            && (self.battlefield.iter().any(|src| {
                self.damaged_by_source.iter().any(|(s, c, cz)| *s == *src && *c == id && *cz == self.obj(id).zcc)
                    && self.obj(*src).def.abilities.iter().any(|a| match a {
                        AbilityDef::SimpleStaticAbility { effects, .. } => {
                            effects.iter().any(|e| matches!(e, EffectDef::ExileDealtDamageBySourceEffect))
                        }
                        _ => false,
                    })
            }) || self.eot_effects.iter().any(|(e, _, src)| {
                matches!(e, EffectDef::ExileDealtDamageBySourceThisTurnEffect)
                    && self.damaged_by_source.iter().any(|(s, c, cz)| *s == *src && *c == id && *cz == self.obj(id).zcc)
            }));
        let zone = if from == Zone::Battlefield
            && zone == Zone::Graveyard
            && (etching
                || exile_dealt_by_source
                || self.exile_if_dies.contains(&(id, self.obj(id).zcc))
                || self.obj(id).exile_instead_of_dying
                // a finality counter
                || self.obj(id).counter("finality") > 0)
        {
            Zone::Exile
        } else {
            zone
        };
        // dies triggers look back at the battlefield as it was (this one included), and at what left it in the same
        // action (Java's short-living LKI: a sweeper's creatures see each other die)
        let died_controller = self.obj(id).controller;
        if zone == Zone::Exile && matches!(from, Zone::Graveyard | Zone::Battlefield) {
            self.exiled_batch = true;
        }
        if zone == Zone::Exile && from == Zone::Battlefield && self.has_type(id, CardType::Creature) {
            self.watch.exiled_creatures.push(died_controller);
        }
        if from == Zone::Battlefield && zone != Zone::Battlefield {
            let o = self.obj(id);
            let left = LeftSeen {
                id,
                zcc: o.zcc,
                controller: died_controller,
                owner: o.owner,
                to: zone,
                creature: self.has_type(id, CardType::Creature),
                token: o.token,
                // (its printed subtypes it still had: what a handler asks about)
                subtypes: o.def.subtypes.iter().filter(|t| self.has_subtype(id, t)).cloned().collect(),
                died: zone == Zone::Graveyard,
                counters: o.counters.iter().filter(|(_, n)| *n > 0).map(|(c, n)| (c.clone(), *n)).collect(),
                attacking: o.attacking.is_some(),
                toughness: self.power_toughness(id).1,
            };
            self.watch.left_battlefield.push(left);
            if !self.delayed_leaves_sac.is_empty() {
                let zcc = self.obj(id).zcc;
                let mut fired_sacs = Vec::new();
                self.delayed_leaves_sac.retain(|&(w, wz, wolf, wolf_z, ctrl, eot)| {
                    if w == id && wz == zcc {
                        fired_sacs.push((wolf, wolf_z, ctrl, eot));
                        false
                    } else {
                        true
                    }
                });
                for (wolf, wolf_z, ctrl, eot) in fired_sacs {
                    let (rule, src_id, src_zcc) = if eot {
                        ("When that creature leaves the battlefield this turn, sacrifice it.".into(), wolf, wolf_z)
                    } else {
                        (
                            "When {this} leaves the battlefield, that creature's controller sacrifices it.".into(),
                            id,
                            zcc,
                        )
                    };
                    let delayed = Delayed {
                        rule,
                        sacrifice: vec![(wolf, wolf_z)],
                        warp_exile: Vec::new(),
                        effects: Vec::new(),
                        source_zcc: src_zcc,
                        fixed: Vec::new(),
                        return_tapped: Vec::new(),
                        targets: Vec::new(),
                        condition: None,
                    };
                    self.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src_id, ctrl) });
                }
            }
            if let Some((to, to_zcc)) = self.obj(id).attached_to {
                if self.obj(to).zone == Zone::Battlefield
                    && self.obj(to).zcc == to_zcc
                    && self.abilities_lost_at(id).is_none()
                {
                    let fired = self.triggers([id], |_, _, _, t| matches!(t, Trigger::Unattached));
                    for mut t in fired {
                        t.targets = vec![vec![Target::Obj(to)]];
                        t.target_zcc = vec![vec![to_zcc]];
                        self.pending.push(t);
                    }
                }
            }
        }
        if from == Zone::Battlefield && zone == Zone::Graveyard {
            let seen = (
                died_controller,
                self.has_type(id, CardType::Artifact),
                self.has_type(id, CardType::Creature),
                self.obj(id).token,
            );
            self.watch.dies.push(seen);
        }
        if from == Zone::Battlefield && zone == Zone::Graveyard && self.obj(id).counter("oil") > 0 {
            self.watch.oil_died.push(died_controller);
        }
        let lki_power = if from == Zone::Battlefield { self.power_toughness(id).0 } else { 0 };
        let lki_mv = self.obj(id).def.mana_value() as i32;
        if from == Zone::Graveyard && zone != Zone::Graveyard && self.has_type(id, CardType::Creature) {
            let owner = self.obj(id).owner;
            self.watch.creature_left_gy.push(owner);
        }
        if from == Zone::Library && zone == Zone::Graveyard {
            let zcc = self.obj(id).zcc + 1;
            self.watch.library_to_gy_cards.push((id, zcc));
        }
        if from == Zone::Battlefield && zone == Zone::Graveyard && self.has_type(id, CardType::Creature) {
            self.creature_died = true;
            self.creatures_died += 1;
            self.watch.died.push(died_controller);
        }
        if from == Zone::Battlefield && zone == Zone::Graveyard && self.has_subtype(id, "Zubera") {
            self.watch.zuberas_died += 1;
        }
        if from != zone {
            let zname = |z: Zone| match z {
                Zone::Battlefield => "BATTLEFIELD",
                Zone::Graveyard => "GRAVEYARD",
                Zone::Hand => "HAND",
                Zone::Exile => "EXILED",
                Zone::Library => "LIBRARY",
                Zone::Stack => "STACK",
                Zone::Command => "COMMAND",
                Zone::Outside => "OUTSIDE",
            };
            let fnm = zname(from);
            let tnm = zname(zone);
            let fired = self.triggers([id], |_, _, _, t| match t {
                Trigger::SourceZoneChange { from: f, to: tz } => (f == "ALL" || f == fnm) && (tz == "ALL" || tz == tnm),
                _ => false,
            });
            self.pending.extend(fired);
        }
        if zone == Zone::Library && from != Zone::Library && !self.obj(id).token {
            let owner = self.obj(id).owner;
            let sources = self.trigger_sources();
            let fired = self.triggers(sources, |g, src, you, t| match t {
                Trigger::PutIntoLibrary { filter, who } => {
                    (who.is_empty() || Game::whose(who, you, owner)) && g.filter_matches(filter, you, Some(src), id)
                }
                _ => false,
            });
            self.pending.extend(fired);
        }
        if zone == Zone::Exile {
            if from == Zone::Hand || from == Zone::Battlefield {
                let owner = self.obj(id).owner;
                let res_ctrl = self.resolving_item.as_ref().map(|i| i.controller);
                let hb_sources = self.trigger_sources();
                let hb_fired = self.triggers(hb_sources, |_, _, you, t| {
                    matches!(t, Trigger::HeroOfBretagardExiled)
                        && ((from == Zone::Hand && owner == you)
                            || (from == Zone::Battlefield && res_ctrl == Some(you)))
                });
                for mut t in hb_fired {
                    t.x = 1;
                    self.pending.push(t);
                }
                let rn_sources = self.trigger_sources();
                let rn_fired = self.triggers(rn_sources, |_, _, you, t| {
                    matches!(t, Trigger::RanarExiled)
                        && ((from == Zone::Hand && owner == you)
                            || (from == Zone::Battlefield && res_ctrl == Some(you)))
                });
                self.pending.extend(rn_fired);
            }
            self.watch.exiled += 1;
        }
        // "whenever a card is put into a graveyard from anywhere" (`ZONE_CHANGE` to a graveyard): its source on the
        // battlefield now, or a delayed trigger's holder ("… this turn": Duskmantle Guildmage), a card (not a token)
        // of the filter whose owner is `who`
        let into_graveyard = |g: &Game, src: ObjId, you: Seat, t: &Trigger| match t {
            Trigger::PutIntoGraveyardAll { filter, who, include_tokens } => {
                src != id
                    && (g.obj(src).zone == Zone::Battlefield || g.delayed_holders().any(|h| h == src))
                    && (!g.obj(id).token || *include_tokens)
                    && Game::whose(who, you, g.obj(id).owner)
                    && g.filter_matches(filter, you, Some(src), id)
            }
            _ => false,
        };
        let into_graveyard_zone = |g: &Game, src: ObjId, you: Seat, t: &Trigger| match t {
            Trigger::PutIntoGraveyardAllInZone { filter, who, zone } => {
                src != id
                    && ((zone == "graveyard" && g.obj(src).zone == Zone::Graveyard)
                        || (zone == "exile" && g.obj(src).zone == Zone::Exile))
                    && !g.obj(id).token
                    && Game::whose(who, you, g.obj(id).owner)
                    && g.filter_matches(filter, you, Some(src), id)
            }
            _ => false,
        };
        if from == Zone::Battlefield {
            self.zone_batch(id, from, zone, ZoneBatchAt::Left);
        }
        let dies = if from == Zone::Battlefield && zone == Zone::Graveyard {
            let mut sources: Vec<ObjId> =
                self.lookback.iter().copied().filter(|o| !self.battlefield.contains(o)).collect();
            sources.extend(self.battlefield.iter().copied());
            sources.extend(self.delayed_holders());
            self.trigger_cause = Some(TriggerCause::Died(id));
            let fired = self.triggers(sources, |g, src, you, t| match t {
                Trigger::Dies
                | Trigger::EntersOrDies
                | Trigger::OpponentCastsOnYourTurnOrDies
                | Trigger::EntersOrLeaves
                | Trigger::LeavesBattlefield
                | Trigger::LeavesOrUntapsSource
                | Trigger::EndStepOrSourceLeaves => src == id,
                Trigger::DiesOwner => src == id && g.obj(id).owner == you,
                Trigger::ModularDies => src == id && g.obj(id).counter("+1/+1") > 0,
                Trigger::DiesIfCreature => src == id && g.has_type(id, CardType::Creature),
                Trigger::OpponentCausesYourLandToDie => {
                    g.has_type(id, CardType::Land)
                        && g.obj(id).owner == you
                        && g.resolving_item.as_ref().is_some_and(|i| i.controller != you)
                }
                // the source counts too unless it says "another", but it must match like the others
                // (Bishop of Wings, a Human, isn't "an Angel you control")
                Trigger::DiesAll {
                    filter,
                    include_self,
                    this_unfiltered,
                    graveyard: false,
                    only_to_controller_graveyard,
                    ..
                } => {
                    ((src == id && *this_unfiltered)
                        || (src != id || *include_self) && g.filter_matches(filter, you, Some(src), id))
                        && (!*only_to_controller_graveyard || g.obj(id).owner == you)
                }
                Trigger::ArtifactDiesToGyWithMv => died_controller == you && g.has_type(id, CardType::Artifact),
                Trigger::CreatureWithP1P1CountersDiesOrCommandZone => {
                    died_controller == you && g.has_type(id, CardType::Creature) && g.obj(id).counter("+1/+1") > 0
                }
                Trigger::ArtifactDiesNotSacrificed => {
                    died_controller == you
                        && g.has_type(id, CardType::Artifact)
                        && !g.watch.sacrificed_objs.iter().any(|&(_, sid, _)| sid == id)
                }
                Trigger::PeltCollector => src != id && died_controller == you,
                Trigger::SyrKonrad => src != id && g.has_type(id, CardType::Creature),
                Trigger::DiesAttached { .. } | Trigger::DiesAttachedNecroticPlague => {
                    g.obj(src).attached_to.is_some_and(|(a, _)| a == id)
                }
                Trigger::DealtDamageAttachedAndDied { filter, .. } => {
                    g.filter_matches(filter, you, Some(src), id)
                        && g.obj(src).attached_to.or(g.obj(src).lki_attached_to).is_some_and(|(a, _)| {
                            g.damaged_by_source.iter().any(|(s, c, cz)| *s == a && *c == id && *cz == g.obj(id).zcc)
                        })
                }
                Trigger::LeavesAll { filter, to_hand: false } => g.filter_matches(filter, you, Some(src), id),
                Trigger::PutIntoGraveyardAll { .. } => into_graveyard(g, src, you, t),
                _ => false,
            });
            // "whenever a creature dies while this card is in your graveyard" (Furious Forebear): cards already in a
            // graveyard, not the one dying, nor one that went there since its player last passed, cast or made mana
            // (Java's short-living LKI still sees it on the battlefield)
            let grave: Vec<ObjId> = (0..self.seats())
                .flat_map(|p| self.player(p).graveyard.clone())
                .filter(|o| *o != id && !self.lookback.contains(o) && !self.short_lki.contains(o))
                .collect();
            let from_graveyard = self.triggers(grave, |g, src, you, t| {
                g.obj(src).zone == Zone::Graveyard
                    && matches!(t, Trigger::DiesAll { filter, graveyard: true, .. } if g.filter_matches(filter, you, Some(src), id))
            });
            self.trigger_cause = None;
            let mut fired = self.pelt_collector(fired, id);
            // Hushbringer: a creature dying triggers nothing
            let mut from: Vec<ObjId> = fired.iter().map(|t| t.card).collect();
            let before = from.clone();
            self.dont_cause_triggers(id, true, &mut from);
            if from != before {
                fired.retain(|t| from.contains(&t.card));
            }
            for t in fired.iter_mut() {
                let is_dies_all = match self.trigger_of(t) {
                    Some(Trigger::DiesAll { .. }) => true,
                    Some(Trigger::Or { ts }) => ts.iter().any(|x| matches!(x, Trigger::DiesAll { .. })),
                    _ => false,
                };
                if is_dies_all {
                    t.died = Some((id, died_controller));
                    t.died_counters = self.obj(id).counters.iter().map(|(_, n)| *n).sum();
                }
                if matches!(
                    self.trigger_of(t),
                    Some(Trigger::ModularDies | Trigger::CreatureWithP1P1CountersDiesOrCommandZone)
                ) {
                    t.x = self.obj(id).counter("+1/+1");
                }
            }
            // a source that left in the same action triggers as the permanent it was (Morbid Opportunist dying with
            // the others: its "once each turn" counts that object, not the card in the graveyard)
            for t in fired.iter_mut() {
                if t.card != id && !self.battlefield.contains(&t.card) && t.from_delayed.is_none() {
                    if let Some((_, zcc)) = t.ability.as_mut() {
                        *zcc = zcc.saturating_sub(1);
                    }
                }
            }
            // (a card in a graveyard triggers as that card, Hushbringer stopping it too), each in its place in Java's
            // trigger order
            let mut from_graveyard = from_graveyard;
            let mut from: Vec<ObjId> = from_graveyard.iter().map(|t| t.card).collect();
            let before = from.clone();
            self.dont_cause_triggers(id, true, &mut from);
            if from != before {
                from_graveyard.retain(|t| from.contains(&t.card));
            }
            for t in from_graveyard {
                let k = self.trigger_key(&t);
                let at = fired.iter().position(|f| self.trigger_key(f) > k).unwrap_or(fired.len());
                fired.insert(at, t);
            }
            // blitz: its granted "When this creature dies, draw a card."
            if self.obj(id).blitzed {
                let delayed = Delayed {
                    rule: "When this creature dies, draw a card.".into(),
                    sacrifice: Vec::new(),
                    warp_exile: Vec::new(),
                    effects: vec![EffectDef::DrawCardSourceControllerEffect { amount: crate::card::Amount::Fixed(1) }],
                    source_zcc: self.obj(id).zcc,
                    fixed: Vec::new(),
                    return_tapped: Vec::new(),
                    targets: Vec::new(),
                    condition: None,
                };
                fired.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(id, died_controller) });
            }
            let grave_exile: Vec<ObjId> = (0..self.seats())
                .flat_map(|p| self.player(p).graveyard.iter().copied())
                .chain(self.exile.iter().copied())
                .filter(|o| *o != id)
                .collect();
            fired.extend(self.triggers(grave_exile, |g, src, you, t| into_graveyard_zone(g, src, you, t)));
            fired
        } else if from == Zone::Battlefield && zone != Zone::Battlefield {
            let mut sources: Vec<ObjId> =
                self.lookback.iter().copied().filter(|o| !self.battlefield.contains(o)).collect();
            sources.extend(self.battlefield.iter().copied());
            sources.extend(self.delayed_holders());
            self.trigger_cause = Some(TriggerCause::Left(id));
            let fired = self.triggers(sources, |g, src, you, t| match t {
                Trigger::LeavesBattlefield
                | Trigger::LeavesOrUntapsSource
                | Trigger::EntersOrLeaves
                | Trigger::EndStepOrSourceLeaves => src == id,
                Trigger::LeavesAll { filter, to_hand } => {
                    (!*to_hand || zone == Zone::Hand) && g.filter_matches(filter, you, Some(src), id)
                }
                Trigger::ExiledFromBattlefield { filter } => {
                    zone == Zone::Exile && g.filter_matches(filter, you, Some(src), id)
                }
                Trigger::CreatureWithP1P1CountersDiesOrCommandZone => {
                    zone == Zone::Command
                        && g.obj(id).controller == you
                        && g.has_type(id, CardType::Creature)
                        && g.obj(id).counter("+1/+1") > 0
                }
                _ => false,
            });
            self.trigger_cause = None;
            fired
        } else if zone == Zone::Graveyard && from != Zone::Graveyard {
            let sources: Vec<ObjId> = self.battlefield.iter().copied().chain(self.delayed_holders()).collect();
            let mut fired = self.triggers(sources, |g, src, you, t| {
                into_graveyard(g, src, you, t)
                    || matches!(t, Trigger::SyrKonrad) && !g.obj(id).token && g.has_type(id, CardType::Creature)
            });
            let grave_exile: Vec<ObjId> = (0..self.seats())
                .flat_map(|p| self.player(p).graveyard.iter().copied())
                .chain(self.exile.iter().copied())
                .filter(|o| *o != id)
                .collect();
            fired.extend(self.triggers(grave_exile, |g, src, you, t| into_graveyard_zone(g, src, you, t)));
            fired
        } else if from == Zone::Graveyard && zone != Zone::Graveyard {
            let sources: Vec<ObjId> = self.battlefield.iter().copied().collect();
            let mut fired = self.triggers(sources, |g, src, you, t| match t {
                Trigger::SyrKonrad => g.obj(id).owner == you && g.has_type(id, CardType::Creature),
                Trigger::CardLeavesYourGraveyard { filter, your_turn } => {
                    g.obj(id).owner == you
                        && (!*your_turn || g.active == Some(you))
                        && g.filter_matches(filter, you, Some(src), id)
                }
                _ => false,
            });
            let grave_sources: Vec<ObjId> =
                (0..self.seats()).flat_map(|p| self.player(p).graveyard.iter().copied()).filter(|o| *o != id).collect();
            fired.extend(self.triggers(grave_sources, |g, src, you, t| match t {
                Trigger::CardLeavesOpponentGraveyard { filter } => {
                    g.obj(src).zone == Zone::Graveyard
                        && g.obj(id).owner != you
                        && g.filter_matches(filter, you, Some(src), id)
                }
                _ => false,
            }));
            fired
        } else {
            Vec::new()
        };
        let p1p1 = self.obj(id).counters.iter().find(|(c, _)| c == "+1/+1").map_or(0, |c| c.1);
        let (power, toughness) = self.power_toughness(id);
        let mut dies = dies;
        if from == Zone::Battlefield && zone != Zone::Battlefield {
            let leaving_ctrl = self.obj(id).controller;
            let leaving_zcc = self.obj(id).zcc;
            let attached_auras: Vec<ObjId> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&a| !self.obj(a).phased_out && self.obj(a).attached_to == Some((id, leaving_zcc)))
                .collect();
            if !attached_auras.is_empty() {
                let tp_fired = self
                    .triggers(attached_auras, |_, _, _, t| matches!(t, Trigger::EnchantedLeavesReturnFromGraveyard));
                for mut t in tp_fired {
                    t.targets = vec![vec![Target::Player(leaving_ctrl)]];
                    t.target_zcc = vec![vec![0]];
                    dies.push(t);
                }
            }
            let dagger_hits: Vec<(ObjId, u32, Seat)> = self
                .acidic_dagger_leave
                .iter()
                .filter(|(tgt, tz, src, sz)| {
                    *tgt == id
                        && *tz == leaving_zcc
                        && self.obj(*src).zone == Zone::Battlefield
                        && self.obj(*src).zcc == *sz
                })
                .map(|&(_, _, src, sz)| (src, sz, self.obj(src).controller))
                .collect();
            for (src, sz, ctrl) in dagger_hits {
                let delayed = Delayed {
                    rule: "Sacrifice Acidic Dagger.".into(),
                    sacrifice: Vec::new(),
                    warp_exile: Vec::new(),
                    effects: vec![EffectDef::SacrificeSourceEffect],
                    source_zcc: sz,
                    fixed: Vec::new(),
                    return_tapped: Vec::new(),
                    targets: Vec::new(),
                    condition: None,
                };
                dies.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, ctrl) });
            }
        }
        for t in dies.iter_mut() {
            if matches!(self.trigger_of(t), Some(Trigger::CreatureWithP1P1CountersDiesOrCommandZone)) {
                t.x = p1p1;
            }
            // "whenever a creature dies, … that card": a fixed target pointer at the card in the graveyard
            // (`DiesCreatureTriggeredAbility`'s setTargetPointer)
            // (the card it becomes in the graveyard: the move comes after its triggers are found); `PLAYER`: at
            // its controller
            if from == Zone::Battlefield
                && zone == Zone::Graveyard
                && matches!(self.trigger_of(t), Some(Trigger::DealtDamageAttachedAndDied { .. }))
            {
                if matches!(self.trigger_of(t), Some(Trigger::DealtDamageAttachedAndDied { target_creature: true, .. }))
                {
                    if let Some((att, az)) = self.obj(t.card).attached_to.or(self.obj(t.card).lki_attached_to) {
                        t.targets = vec![vec![Target::Obj(att)]];
                        t.target_zcc = vec![vec![az]];
                    }
                } else if matches!(
                    t.ability.and_then(|(i, _)| self.item_def(t).abilities.get(i)),
                    Some(crate::card::AbilityDef::TriggeredAbility { set_target_pointer: true, .. })
                ) {
                    t.targets = vec![vec![Target::Obj(id)]];
                    t.target_zcc = vec![vec![self.obj(id).zcc + 1]];
                }
            }
            if from == Zone::Battlefield
                && zone == Zone::Graveyard
                && matches!(self.trigger_of(t), Some(Trigger::DiesAll { .. } | Trigger::OpponentCausesYourLandToDie))
            {
                match t.ability.and_then(|(i, _)| self.item_def(t).abilities.get(i)) {
                    Some(crate::card::AbilityDef::TriggeredAbility { set_target_pointer: true, .. }) => {
                        t.targets = vec![vec![Target::Obj(id)]];
                        t.target_zcc = vec![vec![self.obj(id).zcc + 1]];
                    }
                    Some(crate::card::AbilityDef::TriggeredAbility { set_target_pointer_player: true, .. }) => {
                        t.targets = vec![vec![Target::Player(died_controller)]];
                        t.target_zcc = vec![vec![0]];
                    }
                    _ => {}
                }
            }
            if zone == Zone::Graveyard
                && from != Zone::Graveyard
                && matches!(
                    self.trigger_of(t),
                    Some(Trigger::PutIntoGraveyardAll { .. } | Trigger::PutIntoGraveyardAllInZone { .. })
                )
            {
                match t.ability.and_then(|(i, _)| self.item_def(t).abilities.get(i)) {
                    Some(crate::card::AbilityDef::TriggeredAbility { set_target_pointer: true, .. }) => {
                        t.targets = vec![vec![Target::Obj(id)]];
                        t.target_zcc = vec![vec![self.obj(id).zcc + 1]];
                    }
                    Some(crate::card::AbilityDef::TriggeredAbility { set_target_pointer_player: true, .. }) => {
                        t.targets = vec![vec![Target::Player(self.obj(id).owner)]];
                        t.target_zcc = vec![vec![0]];
                    }
                    _ => {}
                }
            }
            if matches!(self.trigger_of(t), Some(Trigger::LeavesAll { .. })) {
                t.x = p1p1;
                t.left = Some(id);
            }
            // its own leave triggers remember its power as it last was (`SourcePermanentPowerValue`)
            if t.card == id && t.lki_power.is_none() {
                t.lki_power = Some(power);
            }
            if t.card == id && t.lki_toughness.is_none() {
                t.lki_toughness = Some(toughness);
            }
            // a copy's (Mockingbird as Greedy Freebooter): the ability is the copied one, whatever the card is after
            // and one an effect gave it until end of turn (Fake Your Own Death's "When this creature dies, …"): the
            // card in the graveyard doesn't have it
            if t.card == id
                && t.ability.is_some()
                && t.def.is_none()
                && (self.obj(id).copied_def.is_some()
                    || self.obj(id).land_type_base.is_some()
                    || self.obj(id).merge_base.is_some())
            {
                t.def = Some(self.obj(id).def.clone());
            }
        }
        // "when that creature dies this turn" (delayed triggers are checked before the others, in the order made)
        if from == Zone::Battlefield && zone != Zone::Graveyard && !self.when_dies.is_empty() {
            let zcc = self.obj(id).zcc;
            self.when_dies.retain(|w| !(w.0 == id && w.1 == zcc));
        }
        if from == Zone::Battlefield && zone == Zone::Graveyard && !self.when_dies.is_empty() {
            let (zcc, turn) = (self.obj(id).zcc, self.turn);
            self.when_dies.retain(|w| w.2 == 0 || w.2 == turn);
            let (now, rest): (Vec<_>, Vec<_>) =
                std::mem::take(&mut self.when_dies).into_iter().partition(|w| w.0 == id && w.1 == zcc);
            self.when_dies = rest;
            // ("under your control": `onlyControlled` leaves out one that died under another player's control)
            let died_owner = self.obj(id).owner;
            let now: Vec<_> = now
                .into_iter()
                .filter(|w| {
                    let counter_ok = self
                        .when_dies_counter
                        .iter()
                        .filter(|(s, o, z, _)| *s == w.4.card && *o == w.0 && *z == w.1)
                        .all(|(_, _, _, c)| self.obj(id).counter(c) > 0);
                    counter_ok
                        && (died_controller == w.4.controller
                            || !self.when_dies_controlled.contains(&(w.4.card, w.0, w.1)))
                        && (died_owner == w.4.controller || !self.when_dies_owned.contains(&(w.4.card, w.0, w.1)))
                        && w.4
                            .delayed
                            .as_ref()
                            .is_none_or(|d| self.condition_holds(d.condition.as_ref(), w.4.controller, w.4.card))
                })
                .collect();
            for (k, (_, _, _, to_player, mut item)) in now.into_iter().enumerate() {
                // (`setValue("creatureDied", …)`: what a handler's value reads)
                item.died = Some((id, died_controller));
                if to_player {
                    item.targets = vec![vec![Target::Player(died_controller)]];
                    item.target_zcc = vec![vec![0]];
                } else if self.when_dies_card.contains(&(item.card, id, zcc)) {
                    let mut d = item.delayed.as_deref().cloned().unwrap();
                    d.fixed = vec![(id, zcc + 1)];
                    item.delayed = Some(Arc::new(d));
                } else if self.when_dies_perm.contains(&(item.card, id, zcc)) {
                    let mut d = item.delayed.as_deref().cloned().unwrap();
                    d.fixed = vec![(id, zcc)];
                    item.delayed = Some(Arc::new(d));
                }
                dies.insert(k, item);
            }
        }
        // haunt (`HauntAbility`): dying haunt creature exiles itself haunting target creature;
        // dying haunted creature triggers any exiled card haunting it
        if from == Zone::Battlefield && zone == Zone::Graveyard {
            let zcc = self.obj(id).zcc;
            if self.obj(id).serra_paragon_played {
                let ctrl = self.obj(id).controller;
                let delayed = Delayed {
                    rule: "When this permanent is put into a graveyard from the battlefield, exile it and you gain 2 \
                           life."
                        .into(),
                    sacrifice: Vec::new(),
                    warp_exile: Vec::new(),
                    effects: vec![
                        EffectDef::ExileTargetEffect,
                        EffectDef::GainLifeEffect { amount: crate::card::Amount::Fixed(2) },
                    ],
                    source_zcc: zcc,
                    fixed: vec![(id, zcc + 1)],
                    return_tapped: Vec::new(),
                    targets: Vec::new(),
                    condition: None,
                };
                dies.insert(0, StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(id, ctrl) });
            }
            if self.obj(id).def.abilities.iter().any(|a| matches!(a, AbilityDef::HauntAbility { creature: true, .. })) {
                let owner = self.obj(id).owner;
                let delayed = Delayed {
                    rule: "Haunt <i>(When this creature dies, exile it haunting target creature.)</i>".into(),
                    sacrifice: Vec::new(),
                    warp_exile: Vec::new(),
                    effects: vec![EffectDef::HauntExileEffect],
                    source_zcc: zcc + 1,
                    fixed: Vec::new(),
                    return_tapped: Vec::new(),
                    targets: vec![crate::card::TargetDef::TargetPermanent {
                        filter: crate::card::Filter(vec![crate::card::Pred::Type { t: CardType::Creature }]),
                        min: 1,
                        max: 1,
                        distribute: None,
                        x_count: false,
                        count: None,
                    }],
                    condition: None,
                };
                dies.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(id, owner) });
            }
            if !self.haunting.is_empty() {
                let (triggered, kept): (Vec<_>, Vec<_>) =
                    std::mem::take(&mut self.haunting).into_iter().partition(|(_, _, c, cz)| *c == id && *cz == zcc);
                self.haunting = kept;
                for (card_id, exile_zcc, _, _) in triggered {
                    let o = self.obj(card_id);
                    if o.zone == Zone::Exile && o.zcc == exile_zcc {
                        let owner = o.owner;
                        if let Some((i, _)) = o
                            .def
                            .abilities
                            .iter()
                            .enumerate()
                            .find(|(_, a)| matches!(a, AbilityDef::HauntAbility { .. }))
                        {
                            dies.push(StackItem { ability: Some((i, exile_zcc)), ..StackItem::spell(card_id, owner) });
                        }
                    }
                }
            }
        }
        // earthbend's delayed trigger (delayed triggers are checked before the others)
        if from == Zone::Battlefield && matches!(zone, Zone::Graveyard | Zone::Exile) {
            let zcc = self.obj(id).zcc;
            // one for each time it was earthbent
            while let Some(k) = self.earthbent.iter().position(|e| *e == (id, zcc)) {
                self.earthbent.remove(k);
                let delayed = Delayed {
                    rule: "When it dies or is exiled, return it to the battlefield tapped.".into(),
                    sacrifice: Vec::new(),
                    warp_exile: Vec::new(),
                    effects: Vec::new(),
                    source_zcc: 0,
                    fixed: Vec::new(),
                    return_tapped: vec![(id, zcc + 1)],
                    targets: Vec::new(),
                    condition: None,
                };
                let owner = self.obj(id).owner;
                dies.insert(0, StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(id, owner) });
            }
        }
        if from == Zone::Battlefield && zone != Zone::Battlefield {
            let zcc = self.obj(id).zcc;
            let (back, kept): (Vec<_>, Vec<_>) =
                self.exiled_until_leaves.iter().copied().partition(|(s, z, _)| *s == id && *z == zcc);
            self.exiled_until_leaves = kept;
            let controller = self.obj(id).controller;
            self.returning.extend(back.into_iter().map(|(_, _, c)| (controller, c)));
            let (back_hand, kept_hand): (Vec<_>, Vec<_>) =
                self.exiled_until_leaves_hand.iter().copied().partition(|(s, z, _)| *s == id && *z == zcc);
            self.exiled_until_leaves_hand = kept_hand;
            for (_, _, c) in back_hand {
                if self.obj(c).zone == Zone::Exile {
                    self.move_to(c, Zone::Hand);
                }
            }
        }
        if from == Zone::Library && zone == Zone::Graveyard {
            let new_zcc = self.obj(id).zcc;
            self.library_to_gy_this_turn.push((id, new_zcc));
        }
        if from == Zone::Battlefield && zone != Zone::Battlefield {
            let c = self.obj(id).controller;
            self.player_mut(c).permanent_left = true;
            if !self.has_type(id, CardType::Land) {
                self.void_this_turn = true;
            }
        }
        // what lost its abilities while this was on the battlefield gets them back
        if from == Zone::Battlefield {
            let zcc = self.obj(id).zcc;
            for b in self.battlefield.iter().copied().collect::<Vec<_>>() {
                if self.obj(b).lost_abilities.as_ref().is_some_and(|(s, z, _)| *s == id && *z == zcc) {
                    let o = self.obj_mut(b);
                    if let Some((_, _, def)) = o.lost_abilities.take() {
                        o.def = def;
                    }
                }
            }
            let o = self.obj_mut(id);
            if let Some((_, _, def)) = o.lost_abilities.take() {
                o.def = def;
            }
        }
        // its abilities waiting or on the stack keep the face they came from (a transformed card's leaving shows its
        // front again)
        // (a mutated permanent's too: its abilities from the cards under it)
        if from == Zone::Battlefield && (self.obj(id).front.is_some() || self.obj(id).merge_base.is_some()) {
            let face = self.obj(id).def.clone();
            for t in Arc::make_mut(&mut self.stack).iter_mut().chain(self.pending.iter_mut()) {
                if t.card == id && t.ability.is_some() && t.def.is_none() {
                    t.def = Some(face.clone());
                }
            }
        }
        let pt_lki = (from == Zone::Battlefield).then(|| self.power_toughness(id));
        if from == Zone::Battlefield {
            let kept = [
                AbilityDef::DeathtouchAbility,
                AbilityDef::LifelinkAbility,
                AbilityDef::InfectAbility,
                AbilityDef::WitherAbility,
            ]
            .into_iter()
            .filter(|a| self.has_ability(id, a))
            .collect();
            self.obj_mut(id).lki_keywords = kept;
            let o = self.obj_mut(id);
            // (a face-down one had none of its card's: its dies triggers don't fire)
            o.lki_def =
                (o.land_type_base.is_some() || o.face_up.is_some() || o.front.is_some() || o.merge_base.is_some())
                    .then(|| o.def.clone());
        } else {
            let o = self.obj_mut(id);
            o.lki_keywords.clear();
            o.lki_def = None;
        }
        self.remove_from_zone(id);
        // a transformed permanent's front, its card again after the effects that changed its back are undone
        let mut left_front = None;
        let mut left_face_up = None;
        {
            let o = self.obj_mut(id);
            o.toughness_lki = pt_lki.map(|p| p.1);
            o.power_lki = pt_lki.map(|p| p.0);
            // a face-down spell or permanent is its card again anywhere else (a face-down spell stays face down onto
            // the battlefield)
            if (from == Zone::Stack && zone != Zone::Battlefield) || from == Zone::Battlefield {
                if let Some(def) = o.face_up.take() {
                    o.def = def.clone();
                    left_face_up = Some(def);
                }
                o.face_down = false;
            }
            if from == Zone::Stack {
                if let Some(def) = o.adventurer.take() {
                    o.def = def;
                }
                // a spell cast transformed (a defeated Siege's back) is its front again anywhere but the battlefield
                if zone != Zone::Battlefield {
                    if let Some(def) = o.front.take() {
                        o.def = def;
                    }
                }
            }
            if from == Zone::Battlefield {
                o.cast_lki = o.cast;
                o.suspected_lki = o.marks.iter().any(|m| m == "suspected");
                if let Some(def) = o.front.take() {
                    o.def = def.clone();
                    left_front = Some(def);
                }
                o.damaged_by = (0, 0);
            }
            o.on_adventure = false;
            o.flashback_turn = None;
            o.flashback_free = false;
            o.solved = false;
            o.exile_instead_of_dying = false;
            o.unearthed = false;
            o.serra_paragon_played = false;
            o.eighth_doctor_played = false;
            o.may_play = None;
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.may_play_if = None;
            o.any_mana = false;
            o.play_free = false;
            o.exiled_face_down = false;
            o.cast_only = false;
            o.chosen_name = None;
            o.chosen_color = None;
            o.secret_opponent = None;
            o.info.clear();
            o.last_exiled_with = if from == Zone::Exile { o.exiled_with } else { None };
            o.exiled_with = None;
            o.transformed_in_place = false;
            o.flipped = false;
            o.paired_with = None;
            o.ring_bearer = false;
            o.squad_count = 0;
            o.play_tax = 0;
            o.play_cost = None;
            o.play_tapped = false;
            o.pay_tax = 0;
            o.exerted = false;
            o.powered_up = 0;
            o.marks.clear();
            o.creature_types = None;
            o.base_pt = None;
            o.regen_shields = 0;
            o.warp_from = None;
            if !(from == Zone::Stack && zone == Zone::Battlefield) {
                o.warped = false;
                o.evoked = false;
                o.prowled = false;
                o.phyrexian_paid = 0;
                o.alternative_paid = false;
                o.impending = false;
                o.dashed = false;
                // kept as it last was on the battlefield (Vibrance's "if {G}{G} was spent" after its evoke sacrifice)
                if from != Zone::Stack && from != Zone::Battlefield {
                    o.spent_colors = [0; 5];
                }
                o.blitzed = false;
                o.offspring = false;
                // kept as it last was on the battlefield (its enters trigger's "if the gift was promised" after it
                // died, as Java's condition reads the source's last known information: Scrapshooter)
                if from != Zone::Battlefield {
                    o.gift_promised = false;
                }
            }
        }
        let owner = self.obj(id).owner;
        if zone != Zone::Battlefield {
            let o = self.obj(id);
            if let Some(defender) = o.attacking {
                let left = (defender, o.attacking_pw.map(|p| p.0), o.blocked, o.blocked_by.clone());
                if let Some(g) = self.combat_groups.iter_mut().find(|g| g.attacker == id && g.left.is_none()) {
                    g.left = Some(left);
                }
            }
        }
        let eoc_def = if zone != Zone::Battlefield {
            let pos = self.eoc_defs.iter().position(|(x, _)| *x == id);
            pos.map(|pos| self.eoc_defs.remove(pos).1)
        } else {
            None
        };
        {
            let keep_counters = !matches!(zone, Zone::Hand | Zone::Library)
                && self.obj(id).def.abilities.iter().any(|a| {
                    matches!(a, AbilityDef::SimpleStaticAbility { effects, .. }
                        if effects.iter().any(|e| matches!(e, EffectDef::SkullbriarEffect)))
                });
            let o = self.obj_mut(id);
            if zone == Zone::Battlefield && from != Zone::Battlefield && !keep_counters {
                o.counters.clear();
            }
            if zone != Zone::Battlefield {
                o.tapped = false;
                o.damage = 0;
                o.transform_count = 0;
                o.devoured = 0;
                o.devoured_subtypes.clear();
                o.played_as_land = false;
                if !(from == Zone::Stack && zone == Zone::Battlefield) && zone != Zone::Stack {
                    o.emerged_toughness = None;
                }
                if from != Zone::Stack {
                    o.convoked.clear();
                }
                if from == Zone::Battlefield {
                    o.lki_counters = if keep_counters { o.counters.clone() } else { std::mem::take(&mut o.counters) };
                }
                if !keep_counters {
                    o.counters.clear();
                }
                o.attacking = None;
                o.attacking_pw = None;
                o.banded_cards.clear();
                o.loyalty_used = 0;
                o.kicked = false;
                o.kicked_costs.clear();
                o.cast = false;
                o.lki_attached_to = if from == Zone::Battlefield { o.attached_to } else { None };
                o.lki_attached_to_player = if from == Zone::Battlefield { o.attached_to_player } else { None };
                o.lki_attachments = attachments;
                o.attached_to = None;
                o.attached_to_player = None;
                o.uncounterable = false;
                o.foretold_turn = None;
                o.plotted_turn = None;
                o.suspended = false;
                if let Some((def, _, _)) = o.land_type_base.take() {
                    o.def = def;
                }
                if from != Zone::Battlefield {
                    o.granted_attachments.clear();
                }
                if let Some(def) = o.becomes_base.take() {
                    o.def = def;
                }
                o.licid_aura = None;
                // a mutated permanent's own card (its merged cards follow it below); what made it a creature applied
                // over the merged permanent
                if let Some(def) = o.merge_base.take() {
                    o.def = def;
                }
                o.becomes_auras.clear();
                o.becomes_over_eot = false;
                if let Some(def) = o.until_end_of_turn_def.take() {
                    o.def = def;
                }
                if let Some(def) = eoc_def {
                    o.def = def;
                }
                o.lost_all = 0;
                o.lost_all_at = 0;
                o.copied_def = None;
                o.eot_copy = None;
                if let Some(def) = o.pre_guildpact.take() {
                    o.def = def;
                    o.guildpact_order.clear();
                }
                if let Some(def) = o.printed_def.take() {
                    o.def = def;
                }
                // (Aetherwing crewed: its back as it was before it became a creature)
                if let Some(def) = left_front.take() {
                    o.def = def;
                }
                // a face-down one's card, whatever was given to its face-down 2/2 (backup's ability)
                if let Some(def) = left_face_up.take() {
                    o.def = def;
                }
                o.cast_x = 0;
                if from == Zone::Battlefield {
                    o.lki_class_level = o.class_level;
                }
                o.class_level = 1;
                o.class_gained.clear();
                o.blocking.clear();
                o.blocks = 0;
                o.blocked = false;
                o.blocked_by.clear();
                if from == Zone::Battlefield {
                    o.lki_controller = Some(o.controller);
                }
                o.controller = o.owner;
                o.deathtouched = false;
            }
            if from != Zone::Battlefield && !matches!(zone, Zone::Battlefield | Zone::Stack) {
                o.adventure_zone = zone;
            }
            // the zone it entered the battlefield from (`EntersTheBattlefieldEvent.getFromZone`)
            if zone == Zone::Battlefield {
                o.lki_controller = None;
                o.entered_from = Some(from);
                o.granted_attachments.clear();
            }
            o.zone = zone;
            o.zcc += 1;
        }
        if zone != Zone::Battlefield {
            self.zone_batch(id, from, zone, ZoneBatchAt::Moved);
        }
        if self.events.is_some() {
            self.record(GameEvent {
                target: Some(Target::Obj(id)),
                source: self.resolving.map(|(_, card)| card),
                player: Some(owner),
                from: Some(from),
                to: Some(zone),
                ..GameEvent::new(EventKind::Zone)
            });
        }
        if zone == Zone::Exile && !self.obj(id).exiled_face_down {
            let mv = self.obj(id).def.mana_value() as i32;
            if mv > self.watch.max_exiled_mv_this_turn {
                self.watch.max_exiled_mv_this_turn = mv;
            }
        }
        if from == Zone::Graveyard && zone != Zone::Graveyard {
            self.left_graveyard.push(id);
            self.watch.left_graveyard.push(owner);
        }
        if zone == Zone::Graveyard && from != Zone::Graveyard && !self.obj(id).token {
            let zcc = self.obj(id).zcc;
            self.watch.to_graveyard.push((id, zcc, from == Zone::Battlefield));
        }
        if zone == Zone::Graveyard && from == Zone::Library {
            self.watch.library_to_graveyard.push(owner);
        }
        if madness && self.obj(id).zone == Zone::Exile {
            if own_madness {
                let fired = self.triggers([id], |_, src, _, t| src == id && matches!(t, Trigger::MadnessExiled));
                self.pending.extend(fired);
            } else if granted_madness {
                let (cost, mut d, zcc, card_owner) = {
                    let o = self.obj(id);
                    (o.def.cost.text.clone(), (*o.def).clone(), o.zcc, o.owner)
                };
                let idx = d.abilities.len();
                d.abilities.push(AbilityDef::TriggeredAbility {
                    on: Trigger::MadnessExiled,
                    effects: vec![EffectDef::MadnessCastEffect { cost: cost.clone(), life: 0 }],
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
                    rule: format!("Madness {cost}"),
                });
                self.pending.push(StackItem {
                    ability: Some((idx, zcc)),
                    def: Some(Arc::new(d)),
                    ..StackItem::spell(id, card_owner)
                });
            }
        }
        // "when this card is put into a graveyard from …" (`ZoneChangeTriggeredAbility` to the graveyard): the card
        // there triggers, with the batch's other triggers of this move
        if from != Zone::Graveyard
            && self.obj(id).zone == Zone::Graveyard
            && !self.obj(id).token
            && (from == Zone::Battlefield || !self.graveyard_loses_abilities())
            && self
                .obj(id)
                .def
                .abilities
                .iter()
                .any(|a| matches!(a.trigger(), Some(Trigger::PutIntoGraveyardSource { .. })))
        {
            let fz = match from {
                Zone::Library => "library",
                Zone::Hand => "hand",
                Zone::Battlefield => "battlefield",
                Zone::Stack => "stack",
                Zone::Exile => "exile",
                _ => "",
            };
            let own = self.triggers([id], |_, src, _, t| {
                src == id && matches!(t, Trigger::PutIntoGraveyardSource { from: f } if f.is_empty() || f == fz)
            });
            if !own.is_empty() {
                dies.extend(own);
                dies.sort_by_key(|t| self.trigger_key(t));
            }
        }
        // DISCARDED_CARD, after the move (a card from a hand to a graveyard is a discarded one)
        if from == Zone::Hand && requested == Zone::Graveyard {
            self.discarded.push((owner, id));
            self.watch.discarded.push(owner);
            // (and the card itself, for a trigger of an `OrTriggeredAbility(Zone.ALL, …)`: Bartered Cow's "when you
            // discard it")
            let mut sources = self.trigger_sources();
            if !sources.contains(&id) {
                sources.push(id);
            }
            let fired = self.triggers(sources, |g, src, you, t| match t {
                Trigger::Discards { who, filter } => {
                    (src != id
                        || g.obj(id)
                            .def
                            .abilities
                            .iter()
                            .any(|a| matches!(a.trigger(), Some(Trigger::Or { ts }) if ts.iter().any(|x| x == t))))
                        && Game::whose(who, you, owner)
                        && g.filter_matches(filter, you, Some(src), id)
                }
                _ => false,
            });
            for mut t in fired {
                let a = t.ability.and_then(|(i, _)| self.item_def(&t).abilities.get(i));
                if matches!(a, Some(AbilityDef::TriggeredAbility { set_target_pointer_player: true, .. })) {
                    t.targets = vec![vec![Target::Player(owner)]];
                    t.target_zcc = vec![vec![0]];
                }
                t.discarded = Some(id);
                self.pending.push(t);
            }
        }
        for mut t in dies {
            // "whenever one or more … die": once a batch, after the batch's other triggers
            if matches!(self.trigger_of(&t), Some(Trigger::DiesAll { batch: true, .. })) {
                let entry = t.died.map(|(d_id, _)| (d_id, self.obj(d_id).zcc, Zone::Graveyard));
                if let Some(existing) = self
                    .batch_pending
                    .iter_mut()
                    .find(|b| b.card == t.card && b.ability == t.ability && b.from_delayed == t.from_delayed)
                {
                    if let Some(e) = entry {
                        if !existing.batch.contains(&e) {
                            existing.batch.push(e);
                        }
                    }
                } else {
                    if let Some(e) = entry {
                        t.batch.push(e);
                    }
                    self.batch_pending.push(t);
                }
                continue;
            }
            // a dead permanent's own trigger is its graveyard card's
            if t.card == id {
                t.ability = t.ability.map(|(i, _)| (i, self.obj(id).zcc));
            }
            // "that player": the dead permanent's controller
            let a = t.ability.and_then(|(i, _)| self.item_def(&t).abilities.get(i));
            if matches!(a, Some(AbilityDef::TriggeredAbility { set_target_pointer_player: true, .. })) {
                t.targets = vec![vec![Target::Player(died_controller)]];
                t.target_zcc = vec![vec![0]];
            }
            // "when this dies, return it …" (`SetTargetPointer.CARD`): the card in the graveyard
            let at_card = t.ability.and_then(|(i, _)| self.item_def(&t).abilities.get(i));
            if t.card == id
                && self.trigger_of(&t) == Some(&Trigger::Dies)
                && matches!(at_card, Some(AbilityDef::TriggeredAbility { set_target_pointer: true, .. }))
            {
                t.targets = vec![vec![Target::Obj(id)]];
                t.target_zcc = vec![vec![self.obj(id).zcc]];
            }
            // "return that card": the card in the graveyard
            if t.card != id && self.trigger_of(&t) == Some(&Trigger::DiesAttached { no_card: false }) {
                t.targets = vec![vec![Target::Obj(id)]];
                t.target_zcc = vec![vec![self.obj(id).zcc]];
            }
            if matches!(self.trigger_of(&t), Some(Trigger::DiesAttachedNecroticPlague)) {
                t.controller = died_controller;
            }
            if matches!(self.trigger_of(&t), Some(Trigger::ArtifactDiesToGyWithMv)) {
                t.x = lki_mv;
            }
            if matches!(self.trigger_of(&t), Some(Trigger::ExiledFromBattlefield { .. })) {
                t.x = lki_power;
            }
            self.pending.push(t);
        }
        if copy_exiled {
            Arc::make_mut(&mut self.exile).push(id);
        }
        // a mutated permanent's merged cards go where it goes, before it (`PermanentImpl.moveToZone` moves each
        // mutation first); the list stays as its last known information (`SourceMutatedCount`)
        if from == Zone::Battlefield && zone != Zone::Battlefield && !self.obj(id).merged.is_empty() {
            self.obj_mut(id).merged_top = None;
            for c in self.obj(id).merged.clone() {
                let o = self.obj_mut(c);
                o.zone = zone;
                o.zcc += 1;
                o.controller = o.owner;
                let (owner, token) = (o.owner, o.token);
                if token {
                    continue;
                }
                match zone {
                    Zone::Library => self.player_mut(owner).library.push(c),
                    Zone::Hand => self.player_mut(owner).hand.push(c),
                    Zone::Graveyard => {
                        self.player_mut(owner).graveyard.push(c);
                        let zcc = self.obj(c).zcc;
                        self.watch.to_graveyard.push((c, zcc, true));
                    }
                    Zone::Exile => Arc::make_mut(&mut self.exile).push(c),
                    Zone::Command => Arc::make_mut(&mut self.command).push(c),
                    Zone::Outside => self.player_mut(owner).outside.push(c),
                    Zone::Stack | Zone::Battlefield => {}
                }
            }
        }
        if self.obj(id).token && zone != Zone::Battlefield {
            return;
        }
        // a melded permanent's two cards go where it goes, each a card of its own (`ZonesHandler`'s `MeldCard`
        // halves); the melded permanent itself is in no zone's list
        if from == Zone::Battlefield && zone != Zone::Battlefield && !self.obj(id).melded.is_empty() {
            let halves = std::mem::take(&mut self.obj_mut(id).melded);
            if matches!(zone, Zone::Graveyard | Zone::Library) && halves.len() == 2 {
                let owner = self.obj(id).owner;
                self.owed_meld_orders.push((owner, halves[0], halves[1]));
            }
            for h in halves {
                let o = self.obj_mut(h);
                o.zone = zone;
                o.zcc += 1;
                o.controller = o.owner;
                let owner = o.owner;
                match zone {
                    Zone::Library => self.player_mut(owner).library.push(h),
                    Zone::Hand => self.player_mut(owner).hand.push(h),
                    Zone::Graveyard => {
                        let gy = &mut self.player_mut(owner).graveyard;
                        if !gy.contains(&h) {
                            gy.push(h);
                        }
                    }
                    Zone::Exile => Arc::make_mut(&mut self.exile).push(h),
                    Zone::Command => Arc::make_mut(&mut self.command).push(h),
                    Zone::Outside => self.player_mut(owner).outside.push(h),
                    Zone::Stack | Zone::Battlefield => {}
                }
            }
            return;
        }
        if zone == Zone::Exile && !self.obj(id).exiled_face_down {
            let mv = self.obj(id).def.mana_value() as i32;
            if mv > self.watch.max_exiled_mv_this_turn {
                self.watch.max_exiled_mv_this_turn = mv;
            }
        }
        if from == Zone::Graveyard && zone != Zone::Graveyard {
            self.graveyard_statics.retain(|x| *x != id);
        }
        match zone {
            Zone::Library => {
                if shuffle_to_lib {
                    let lib = &mut self.player_mut(owner).library;
                    lib.insert(0, id);
                    let mut library = lib.clone();
                    self.rng.shuffle(&mut library);
                    self.player_mut(owner).library = library;
                } else if pulmonic_to_top {
                    self.player_mut(owner).library.insert(0, id);
                } else {
                    self.player_mut(owner).library.push(id);
                }
            }
            Zone::Hand => self.player_mut(owner).hand.push(id),
            Zone::Graveyard => {
                if self
                    .obj(id)
                    .def
                    .abilities
                    .iter()
                    .any(|a| matches!(a, AbilityDef::SimpleStaticAbility { graveyard: true, .. }))
                    && !self.graveyard_statics.contains(&id)
                {
                    self.graveyard_statics.push(id);
                }
                if self.obj(id).def.is_permanent_card() {
                    self.player_mut(owner).descended += 1;
                }
                if self.obj(id).def.is(CardType::Creature) || self.obj(id).def.is(CardType::Planeswalker) {
                    let zcc = self.obj(id).zcc;
                    self.watch.to_graveyard_this_combat.push((id, zcc));
                }
                let gy = &mut self.player_mut(owner).graveyard;
                if !gy.contains(&id) {
                    gy.push(id);
                }
            }
            Zone::Battlefield => {
                if !self.has_type(id, CardType::Land) {
                    let c = self.obj(id).controller;
                    self.player_mut(c).nonlands_entered += 1;
                }
                let seen = (
                    self.obj(id).controller,
                    self.has_type(id, CardType::Artifact),
                    self.has_type(id, CardType::Creature),
                    self.has_subtype(id, "Goblin"),
                );
                self.watch.entered.push(seen);
                let zcc = self.obj(id).zcc;
                self.watch.entered_permanents.push((id, zcc, self.obj(id).controller));
                let at = self.timestamp();
                let o = self.obj_mut(id);
                o.sick = true;
                o.entered_at = at;
                o.merged.clear();
                Arc::make_mut(&mut self.battlefield).push(id)
            }
            Zone::Exile => Arc::make_mut(&mut self.exile).push(id),
            Zone::Command => Arc::make_mut(&mut self.command).push(id),
            Zone::Stack => {}
            Zone::Outside => self.player_mut(owner).outside.push(id),
        }
        // CR 903.9a/b: when a commander moves to graveyard, exile, hand, or library from elsewhere, its owner may
        // put it into the command zone. We record the zcc here and ask at the next SBA check (or immediately when
        // moving to hand/library via check_state_and_triggered).
        if self.commander_rules.enabled && self.obj(id).is_commander {
            let zcc = self.obj(id).zcc;
            if from != Zone::Command && matches!(zone, Zone::Graveyard | Zone::Exile | Zone::Hand | Zone::Library) {
                self.obj_mut(id).commander_zone_pending = Some(zcc);
            } else {
                self.obj_mut(id).commander_zone_pending = None;
            }
        }
        if from != Zone::Command
            && self.obj(id).zone == Zone::Command
            && !self.obj(id).token
            && self.obj(id).is_commander
        {
            let sources = self.trigger_sources();
            let fired = self
                .triggers(sources, |_, _, you, t| matches!(t, Trigger::CommanderPutIntoCommandZone) && you == owner);
            self.pending.extend(fired);
        }
    }
}

/// The ability a continuous effect gives (`GainAbility…Effect`)
fn given_ability(e: &EffectDef) -> Option<&AbilityDef> {
    match e {
        EffectDef::GainAbilityAllEffect { ability, .. }
        | EffectDef::GainAbilityControlledEffect { ability, .. }
        | EffectDef::GainAbilitySourceEffect { ability, .. }
        | EffectDef::GainAbilityAttachedEffect { ability, .. }
        | EffectDef::GainAbilityPairedEffect { ability } => Some(ability),
        EffectDef::ConditionalContinuousEffect { effect, .. } => given_ability(effect),
        _ => None,
    }
}

/// a basic mana ability with no other costs or effects, which Leyline of the Guildpact's any-color one replaces
fn guildpact_basic(a: &AbilityDef) -> bool {
    matches!(
        a,
        AbilityDef::WhiteManaAbility { effects, cost }
        | AbilityDef::BlueManaAbility { effects, cost }
        | AbilityDef::BlackManaAbility { effects, cost }
        | AbilityDef::RedManaAbility { effects, cost }
        | AbilityDef::GreenManaAbility { effects, cost }
            if effects.is_empty() && cost.is_empty()
    )
}
