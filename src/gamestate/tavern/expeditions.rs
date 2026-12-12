#[cfg(feature = "serde")]
extern crate serde;
use chrono::{DateTime, Local};
use log::warn;
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;

use super::*;
use crate::{
    command::*,
    error::SFError,
    gamestate::{ServerTime, *},
    response::Vals,
};

/// Anything related to things you can do in the tavern
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Tavern {
    /// All the available quests
    pub quests: [Quest; 3],
    /// How many seconds the character still has left to do adventures
    #[doc(alias = "alu")]
    pub thirst_for_adventure_sec: u32,
    /// Whether or not skipping with mushrooms is allowed
    pub mushroom_skip_allowed: bool,
    /// The amount of beers we already drank today
    pub beer_drunk: u8,
    /// The amount of quicksand glasses we have and can use to skip quests
    pub quicksand_glasses: u32,
    /// The thing the player is currently doing (either questing or working)
    pub current_action: CurrentAction,
    /// The amount of silver earned per hour working the guard jobs
    pub guard_wage: u64,
    /// The toilet, if it has been unlocked
    pub toilet: Option<Toilet>,
    /// The dice game you can play with the weird guy in the tavern
    pub dice_game: DiceGame,
    /// Information about everything related to expeditions
    pub expeditions: ExpeditionsEvent,
    /// Decides if you can go on expeditions, or quests, when this event is
    /// currently ongoing
    pub questing_preference: ExpeditionSetting,
    /// The result of playing the shell game
    pub gamble_result: Option<GambleResult>,
    /// Total amount of beers you can drink today
    pub beer_max: u8,
}

/// Information about everything related to expeditions
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ExpeditionsEvent {
    /// The time the expeditions mechanic was enabled at
    pub start: Option<DateTime<Local>>,
    /// The time until which expeditions will be available
    pub end: Option<DateTime<Local>>,
    /// The expeditions available to do
    pub available: Vec<AvailableExpedition>,
    /// The expedition the player is currently doing. Accessible via the
    /// `active()` method.
    pub(crate) active: Option<Expedition>,
}

impl Toilet {
    /// Updates the daily sacrifice count, without creating a locked toilet.
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    pub(crate) fn update_sacrifices(
        data: &Vals<'_>,
        toilet: &mut Option<Toilet>,
    ) {
        if data.len() < 3 {
            data.ignore_all("short toilet state");
            return;
        }
        data.ignore(0..2, "unknown toilet state values");
        toilet.get_or_insert_with(Default::default).sacrifices_left =
            data.i64_or(2, 0) as u32;
        data.ignore(3.., "extra toilet state values");
    }

    #[allow(clippy::unnecessary_wraps)]
    pub(crate) fn update(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Result<(), SFError> {
        self.aura = data.u32_or(0, 0);
        self.mana_currently = data.u32_or(1, 0);
        // TODO: What is this? Last time we flushed/got an item?
        let _unknown_time = data.server_time_opt(2, server_time);
        self.mana_total = data.u32_or(3, 1000);
        data.ignore(4.., "extra toilet values");
        Ok(())
    }
}

/// The state of an ongoing expedition
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Expedition {
    /// The items collected durign the expedition
    pub items: [Option<ExpeditionThing>; 4],

    /// The thing, that we are searching on this expedition
    pub target_thing: ExpeditionThing,
    /// The amount of the target item we have found
    pub target_current: u8,
    /// The amount of the target item that we are supposed to find
    pub target_amount: u8,

    /// The level we are currently clearing. Starts at 1
    pub current_floor: u8,
    ///  The heroism we have collected so far
    pub heroism: i32,

    pub(crate) floor_stage: i64,

    /// Choose one of these rewards
    pub(crate) rewards: Vec<Reward>,
    pub(crate) halftime_for_boss_id: i64,
    /// If we encountered a boss, this will contain information about it
    pub(crate) boss: ExpeditionBoss,
    /// The different encounters, that you can choose between. Should be 3
    pub(crate) encounters: Vec<ExpeditionEncounter>,
    pub(crate) busy_until: Option<DateTime<Local>>,
    pub(crate) busy_since: Option<DateTime<Local>>,
}

impl Expedition {
    pub(crate) fn update_encounters(&mut self, data: &Vals<'_>) {
        if !data.len().is_multiple_of(2) {
            warn!("weird encounters: {data:?}");
        }
        let complete = data.len() / 2;
        self.encounters = (0..complete)
            .map(|idx| {
                let pair = data.window(idx * 2..(idx + 1) * 2);
                let raw = pair
                    .value(0)
                    .and_then(|raw| raw.parse::<i64>().ok())
                    .unwrap_or_default();
                let typ = FromPrimitive::from_i64(raw).unwrap_or_else(|| {
                    warn!("Unknown encounter: {raw}");
                    ExpeditionThing::Unknown
                });
                let heroism = pair
                    .value(1)
                    .and_then(|raw| raw.parse::<i64>().ok())
                    .map_or(0, |raw| {
                        i32::try_from(raw).unwrap_or_else(|_| {
                            warn!(
                                "Invalid value for e heroism in server \
                                 response: {raw}"
                            );
                            0
                        })
                    });
                ExpeditionEncounter { typ, heroism }
            })
            .collect();
        data.ignore(complete * 2.., "odd encounter tail");
    }

    pub(crate) fn update_state(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        let floor_stage = data.i64_or(2, 0);
        let raw_target = data.i64_or(3, 0);
        let target_thing = ExpeditionThing::from_i64(raw_target)
            .unwrap_or_else(|| {
                if !matches!(raw_target, 0 | -1) {
                    warn!(
                        "There might be a new expedition target -> \
                         {raw_target}"
                    );
                }
                ExpeditionThing::Unknown
            });
        let target_current = data.u8_or(7, 100);
        let target_amount = data.u8_or(8, 100);
        let current_floor = data.u8_or(0, 0);
        let heroism = data.i32_or(13, 0);
        let busy_since = data.server_time_opt(15, server_time);
        let busy_until = data.server_time_opt(16, server_time);

        let mut items = self.items;
        for (raw, item) in data.slice(9..13).iter().zip(items.iter_mut()) {
            let x = raw.parse::<i64>().unwrap_or_default();
            *item = match ExpeditionThing::from_i64(x) {
                None if x != 0 => {
                    warn!("Unknown item: {x}");
                    Some(ExpeditionThing::Unknown)
                }
                other => other,
            };
        }
        data.ignore(1, "unknown expedition state value");
        data.ignore(4..7, "unknown expedition state values");
        data.ignore(14, "unknown expedition state value");
        data.ignore(17.., "extra expedition state values");

        self.floor_stage = floor_stage;
        self.target_thing = target_thing;
        self.target_current = target_current;
        self.target_amount = target_amount;
        self.current_floor = current_floor;
        self.heroism = heroism;
        self.busy_since = busy_since;
        self.busy_until = busy_until;
        self.items = items;
    }

    /// Returns the current stage the player is doing. This is dependent on
    /// time, because the timers are lazily evaluated. That means it might
    /// flip from Waiting->Encounters/Finished between calls
    #[must_use]
    pub fn current_stage(&self) -> ExpeditionStage {
        let cross_roads =
            || ExpeditionStage::Encounters(self.encounters.clone());

        match self.floor_stage {
            1 => cross_roads(),
            2 => ExpeditionStage::Boss(self.boss),
            3 => ExpeditionStage::Rewards(self.rewards.clone()),
            4 => match self.busy_until {
                Some(x) if x > Local::now() => ExpeditionStage::Waiting {
                    busy_until: x,
                    busy_since: self.busy_since.unwrap_or_default(),
                },
                _ if self.current_floor == 10 => ExpeditionStage::Finished,
                _ => cross_roads(),
            },
            _ => ExpeditionStage::Unknown,
        }
    }

    /// Checks, if the last timer of this expedition has run out
    #[must_use]
    pub fn is_finished(&self) -> bool {
        matches!(self.current_stage(), ExpeditionStage::Finished)
    }
}

/// The current thing, that would be on screen, when using the web client
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ExpeditionStage {
    /// Choose one of these rewards after winning against the boss
    Rewards(Vec<Reward>),
    /// If we encountered a boss, this will contain information about it
    Boss(ExpeditionBoss),
    /// The different encounters, that you can choose between. Should be <= 3
    Encounters(Vec<ExpeditionEncounter>),
    /// We have to wait until the specified time to continue in the expedition.
    /// When this is `< Local::now()`, you can send the update command to
    /// update the expedition stage, which will make `current_stage()`
    /// yield the new encounters
    Waiting {
        /// The time at which the next stage will be available
        busy_since: DateTime<Local>,
        /// The start time of this waiting period
        busy_until: DateTime<Local>,
    },
    /// The expedition has finished and you can choose another one
    Finished,
    /// Something strange happened and the current stage is not known. Feel
    /// free to try anything from logging in again to just continuing
    Unknown,
}

impl Default for ExpeditionStage {
    fn default() -> Self {
        ExpeditionStage::Encounters(Vec::new())
    }
}

/// The monster you fight after 5 and 10 expedition encounters
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ExpeditionBoss {
    /// The monster id of this boss
    pub id: i64,
    /// The amount of items this boss is supposed to drop
    pub items: u8,
}

impl ExpeditionBoss {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Self, SFError> {
        let raw = data.i64(0)?;
        let id = raw.wrapping_neg();
        let raw_items = data
            .value(1)
            .and_then(|raw| raw.parse::<i64>().ok())
            .unwrap_or_default();
        let items = u8::try_from(raw_items).unwrap_or_else(|_| {
            warn!(
                "Invalid value for exp monster items in server response: \
                 {raw_items}"
            );
            3
        });
        data.ignore(2.., "extra expedition boss values");
        Ok(Self { id, items })
    }
}

/// One of up to three encounters you can find. In comparison to
/// `ExpeditionThing`, this also includes the expected heroism
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ExpeditionEncounter {
    /// The type of thing you engage, or find on this path
    pub typ: ExpeditionThing,
    /// The base heroism you get from picking this encounter. This does not
    /// contains the bonus from bounties
    pub heroism: i32,
}

/// The type of something you can encounter on the expedition. Can also be found
/// as the target, or in the items section
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs, clippy::doc_markdown)]
pub enum ExpeditionThing {
    #[default]
    Unknown = 0,

    Dummy1 = 1,
    Dummy2 = 2,
    Dummy3 = 3,

    ToiletPaper = 11,

    Bait = 21,
    /// New name: `DragonTaming`
    Dragon = 22,

    CampFire = 31,
    Phoenix = 32,
    /// New name: `ExtinguishedCampfire`
    BurntCampfire = 33,

    UnicornHorn = 41,
    Donkey = 42,
    Rainbow = 43,
    /// New name: `UnicornWhisperer`
    Unicorn = 44,

    CupCake = 51,
    /// New name: `SucklingPig`
    Cake = 61,

    SmallHurdle = 71,
    BigHurdle = 72,
    /// New name: `PodiumClimber`
    WinnersPodium = 73,

    Socks = 81,
    ClothPile = 82,
    /// New name: `RevealingLady`
    RevealingCouple = 83,

    SwordInStone = 91,
    BentSword = 92,
    BrokenSword = 93,

    Well = 101,
    Girl = 102,
    /// New name: `BewitchedStew`
    Balloons = 103,

    Prince = 111,
    /// New name: `ToxicFountainCure`
    RoyalFrog = 112,

    Hand = 121,
    Feet = 122,
    Body = 123,
    // New name: BuildAFriend
    Klaus = 124,

    Key = 131,
    Suitcase = 132,

    FishingRod = 141,
    FishingBait = 142,
    Merman = 143,

    Mugs = 151,
    DraftBeer = 152,
    Barkeeper = 153,

    Chicken = 161,
    Tiger = 162,
    RidingStan = 163,

    // These may just be the event ones
    Cupid = 171,
    LovestruckShakes = 172,
    LoveBirds = 173,

    // Seasonal event expeditions
    ReservedLounger = 181,
    DrinkingBinge = 182,
    BeachGoer = 183,

    LeafBlower = 191,
    LeafWhirl = 192,
    LeafBeetle = 193,

    SnowBalls = 201,
    Decorations = 202,
    SnowShakes = 203,

    // Dont know if they all exist tbh
    DummyBounty = 1000,
    ToiletPaperBounty = 1001,
    DragonBounty = 1002,
    BurntCampfireBounty = 1003,
    UnicornBounty = 1004,
    WinnerPodiumBounty = 1007,
    RevealingCoupleBounty = 1008,
    BrokenSwordBounty = 1009,
    BaloonBounty = 1010,
    FrogBounty = 1011,
    KlausBounty = 1012,
    // 1013 has to be a bounty for something, right?
    MermanBounty = 1014,
    BarkeeperBounty = 1015,
    StanBounty = 1016,
    LoveBirdBounty = 1017,
    TouristBounty = 1018,
    AutumnBounty = 1019,
    SnowmanBounty = 1020,
}

impl ExpeditionThing {
    /// Returns the associated bounty item required to get a +10 bonus for
    /// picking up this item
    #[must_use]
    #[allow(clippy::enum_glob_use)]
    pub fn required_bounty(&self) -> Option<ExpeditionThing> {
        use ExpeditionThing::*;
        Some(match self {
            Dummy1 | Dummy2 | Dummy3 => DummyBounty,
            ToiletPaper => ToiletPaperBounty,
            Dragon => DragonBounty,
            BurntCampfire => BurntCampfireBounty,
            Unicorn => UnicornBounty,
            WinnersPodium => WinnerPodiumBounty,
            RevealingCouple => RevealingCoupleBounty,
            BrokenSword => BrokenSwordBounty,
            Balloons => BaloonBounty,
            RoyalFrog => FrogBounty,
            Klaus => KlausBounty,
            Merman => MermanBounty,
            RidingStan => StanBounty,
            Barkeeper => BarkeeperBounty,
            LoveBirds => LoveBirdBounty,
            BeachGoer => TouristBounty,
            LeafBeetle => AutumnBounty,
            SnowShakes => SnowmanBounty,
            _ => return None,
        })
    }

    /// If the thing is a bounty, this will contain all the things, that receive
    /// a bonus
    #[must_use]
    #[allow(clippy::enum_glob_use)]
    pub fn is_bounty_for(&self) -> Option<&'static [ExpeditionThing]> {
        use ExpeditionThing::*;
        Some(match self {
            DummyBounty => &[Dummy1, Dummy2, Dummy3],
            ToiletPaperBounty => &[ToiletPaper],
            DragonBounty => &[Dragon],
            BurntCampfireBounty => &[BurntCampfire],
            UnicornBounty => &[Unicorn],
            WinnerPodiumBounty => &[WinnersPodium],
            RevealingCoupleBounty => &[RevealingCouple],
            BrokenSwordBounty => &[BrokenSword],
            BaloonBounty => &[Balloons],
            FrogBounty => &[RoyalFrog],
            KlausBounty => &[Klaus],
            MermanBounty => &[Merman],
            StanBounty => &[RidingStan],
            BarkeeperBounty => &[Barkeeper],
            LoveBirdBounty => &[LoveBirds],
            TouristBounty => &[BeachGoer],
            AutumnBounty => &[LeafBeetle],
            SnowmanBounty => &[SnowShakes],
            _ => return None,
        })
    }
}

/// Information about a possible expedition, that you could start
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AvailableExpedition {
    /// The target, that will be collected during the expedition
    pub target: ExpeditionThing,
    /// The amount of thirst for adventure, that selecting this expedition
    /// costs and also the expected time the two waiting periods take
    pub thirst_for_adventure_sec: u32,
    /// The first location, that you visit during the expedition. Might
    /// influence the haltime monsters type
    pub location_1: Location,
    /// The second location, that you visit during the expedition. Might
    /// influence the final monsters type
    pub location_2: Location,
    /// Anything special about this expedition, that may be relevant for us to
    /// pick this
    pub special: Option<ExpeditionSpecial>,
}

impl AvailableExpedition {
    pub(crate) fn parse(data: &Vals<'_>) -> Self {
        let raw_target = data.i64_or(0, 0);
        let target =
            ExpeditionThing::from_i64(raw_target).unwrap_or_else(|| {
                if !matches!(raw_target, 0 | -1) {
                    warn!(
                        "There might be a new expedition typ -> {raw_target}"
                    );
                }
                ExpeditionThing::Unknown
            });
        data.ignore(1..4, "unused expedition fields");
        let location_1 = data.enum_opt(4).unwrap_or_default();
        let location_2 = data.enum_opt(5).unwrap_or_default();
        let thirst_for_adventure_sec = data.u32_or(6, 600);
        let special = data.enum_opt(7);
        data.ignore(8.., "extra expedition fields");
        Self {
            target,
            thirst_for_adventure_sec,
            location_1,
            location_2,
            special,
        }
    }
}
