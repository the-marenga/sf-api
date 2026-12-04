#[cfg(feature = "serde")]
extern crate serde;
use enum_map::*;
use log::*;
use num_derive::*;
use strum::*;

use crate::{command::*, gamestate::*, response::*};

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use chrono::{DateTime, Local};
    use enum_map::EnumMap;

    use super::*;
    use crate::{
        error::SFError,
        gamestate::{
            ServerTime, rewards::RewardType, unlockables::HabitatType,
        },
        response::Vals,
    };

    fn local_time(timestamp: i64) -> DateTime<Local> {
        DateTime::from_timestamp(timestamp, 0)
            .unwrap()
            .naive_utc()
            .and_local_timezone(Local)
            .latest()
            .unwrap()
    }

    #[test]
    fn wheel_reward_preserves_mappings_and_ignores_extras() {
        let cases = [
            (0, 10, false, WheelRewardType::Mushrooms, 10),
            (1, 11, false, WheelRewardType::Wood, 11),
            (1, 12, true, WheelRewardType::Arcane, 12),
            (2, 13, false, WheelRewardType::ExperienceXL, 13),
            (3, 14, false, WheelRewardType::Stone, 14),
            (4, 15, false, WheelRewardType::SilverXL, 15),
            (5, 2, false, WheelRewardType::Item, 1),
            (6, 17, false, WheelRewardType::WoodXL, 17),
            (7, 18, false, WheelRewardType::Experience, 18),
            (8, 19, false, WheelRewardType::StoneXL, 19),
            (9, 20, false, WheelRewardType::Silver, 20),
            (9, 21, true, WheelRewardType::Souls, 21),
            (999, 22, false, WheelRewardType::Unknown, 22),
        ];
        for (raw_typ, amount, upgraded, expected_typ, expected_amount) in cases
        {
            let raw = format!("{raw_typ}/{amount}/ignored/also-ignored");
            let data = Vals::from(raw.as_str());
            let reward = WheelReward::parse(&data, upgraded).unwrap();
            assert_eq!(reward.typ, expected_typ);
            assert_eq!(reward.amount, expected_amount);
            data.assert_all_read();
        }
    }

    #[test]
    fn upgraded_wheel_pet_reward_is_strict_and_normalizes_amount() {
        let data = Vals::from("3/21/extra");
        let reward = WheelReward::parse(&data, true).unwrap();
        assert_eq!(reward.typ, WheelRewardType::PetItem(PetItem::GoldenEgg));
        assert_eq!(reward.amount, 1);
        data.assert_all_read();

        let invalid = Vals::from("3/999/extra");
        let err = WheelReward::parse(&invalid, true).unwrap_err();
        assert!(matches!(
            err,
            SFError::ParsingError(ref msg)
                if msg == "pet wheel reward type: 999"
        ));

        for raw in ["", "1", "bad/2", "1/bad"] {
            let data = Vals::from(raw);
            assert!(WheelReward::parse(&data, false).is_err());
        }
    }

    #[test]
    fn wheel_update_handles_full_and_truncated_data() {
        let mut wheel = Wheel {
            lucky_coins: 77,
            ..Default::default()
        };
        let full = Vals::from("ignored/12/1700000000/extra");
        wheel.update(&full, ServerTime::default());
        assert_eq!(wheel.spins_today, 12);
        assert_eq!(wheel.next_free_spin, Some(local_time(1_700_000_000)));
        assert_eq!(wheel.lucky_coins, 77);
        full.assert_all_read();

        let truncated = Vals::from("ignored/not-a-number");
        wheel.update(&truncated, ServerTime::default());
        assert_eq!(wheel.spins_today, 0);
        assert_eq!(wheel.next_free_spin, None);
        truncated.assert_all_read();
    }

    #[test]
    fn wheel_result_update_keeps_previous_result_on_error() {
        let mut wheel = Wheel {
            result: Some(WheelReward {
                typ: WheelRewardType::Mushrooms,
                amount: 5,
            }),
            ..Default::default()
        };
        let valid = Vals::from("5/2");
        wheel.update_result(&valid, false).unwrap();
        assert_eq!(wheel.result.unwrap().typ, WheelRewardType::Item);
        valid.assert_all_read();

        let invalid = Vals::from("3/999");
        assert!(wheel.update_result(&invalid, true).is_err());
        let previous = wheel.result.unwrap();
        assert_eq!(previous.typ, WheelRewardType::Item);
        assert_eq!(previous.amount, 1);
        invalid.assert_all_read();
    }

    #[test]
    fn calendar_reward_preserves_mappings_and_unknowns() {
        let cases = [
            (1, CalendarRewardType::Silver),
            (2, CalendarRewardType::Mushrooms),
            (3, CalendarRewardType::Experience),
            (4, CalendarRewardType::Wood),
            (5, CalendarRewardType::Stone),
            (6, CalendarRewardType::Souls),
            (7, CalendarRewardType::Arcane),
            (8, CalendarRewardType::Runes),
            (10, CalendarRewardType::Item),
            (11, CalendarRewardType::Attribute(AttributeType::Strength)),
            (12, CalendarRewardType::Attribute(AttributeType::Dexterity)),
            (
                13,
                CalendarRewardType::Attribute(AttributeType::Intelligence),
            ),
            (
                14,
                CalendarRewardType::Attribute(AttributeType::Constitution),
            ),
            (15, CalendarRewardType::Attribute(AttributeType::Luck)),
            (16, CalendarRewardType::Fruit(HabitatType::Shadow)),
            (17, CalendarRewardType::Fruit(HabitatType::Light)),
            (18, CalendarRewardType::Fruit(HabitatType::Earth)),
            (19, CalendarRewardType::Fruit(HabitatType::Fire)),
            (20, CalendarRewardType::Fruit(HabitatType::Water)),
            (21, CalendarRewardType::LevelUp),
            (22, CalendarRewardType::Potion(PotionType::EternalLife)),
            (23, CalendarRewardType::TenQuicksandGlasses),
            (24, CalendarRewardType::Potion(PotionType::Strength)),
            (25, CalendarRewardType::Potion(PotionType::Dexterity)),
            (26, CalendarRewardType::Potion(PotionType::Intelligence)),
            (27, CalendarRewardType::Potion(PotionType::Constitution)),
            (28, CalendarRewardType::Potion(PotionType::Luck)),
            (999, CalendarRewardType::Unknown),
        ];
        for (raw_typ, expected_typ) in cases {
            let raw = format!("{raw_typ}/42/extra");
            let data = Vals::from(raw.as_str());
            let reward = CalendarReward::parse(&data);
            assert_eq!(reward.typ, expected_typ);
            assert_eq!(reward.amount, 42);
            data.assert_all_read();
        }

        let malformed = Vals::from("bad/also-bad");
        let reward = CalendarReward::parse(&malformed);
        assert_eq!(reward.typ, CalendarRewardType::Unknown);
        assert_eq!(reward.amount, 0);
        malformed.assert_all_read();
    }

    #[test]
    fn calendar_update_ignores_a_partial_reward_tail() {
        let mut calendar = Calendar {
            rewards: vec![CalendarReward {
                typ: CalendarRewardType::Unknown,
                amount: 0,
            }],
            ..Default::default()
        };
        let data = Vals::from("1/10/2/20/999");
        calendar.update_rewards(&data);
        data.assert_all_read();
        assert_eq!(calendar.rewards.len(), 2);
        assert_eq!(calendar.rewards[0].typ, CalendarRewardType::Silver);
        assert_eq!(calendar.rewards[0].amount, 10);
        assert_eq!(calendar.rewards[1].typ, CalendarRewardType::Mushrooms);
        assert_eq!(calendar.rewards[1].amount, 20);
    }

    #[test]
    fn events_short_response_does_not_mutate_state() {
        let ends = local_time(1_700_000_000);
        let mut events = Events {
            active: HashSet::from([Event::ExceptionalXPEvent]),
            sales: EnumMap::default(),
            ends: Some(ends),
        };
        events.sales[Sale::BlackFriday] = true;
        let data = Vals::from("0/1/2/3/4/5/6/blackfridaysale/unknownsale");
        events.update(&data, ServerTime::default());
        data.assert_all_read();
        assert_eq!(events.active, HashSet::from([Event::ExceptionalXPEvent]));
        assert!(events.sales[Sale::BlackFriday]);
        assert_eq!(events.ends, Some(ends));
    }

    #[test]
    fn events_apply_flags_sales_and_unknown_sale_warnings() {
        let mut events = Events::default();
        let data = Vals::from(
            "0/5/1700000000/0/1700000000/0/0/0/blackfridaysale/unknownsale/99",
        );
        events.update(&data, ServerTime::default());
        data.assert_all_read();
        assert_eq!(
            events.active,
            HashSet::from([Event::ExceptionalXPEvent, Event::TidyToiletTime,])
        );
        assert!(events.sales[Sale::BlackFriday]);
        assert_eq!(events.ends, Some(local_time(1_700_000_000)));

        let no_sale = Vals::from("0/0/0/0/1700000000/0/0/0");
        events.update(&no_sale, ServerTime::default());
        no_sale.assert_all_read();
        assert!(events.active.is_empty());
        assert!(!events.sales[Sale::BlackFriday]);
    }

    #[test]
    fn pre_christmas_sale_parses() {
        let mut events = Events::default();
        let data = Vals::from("0/0/0/0/1700000000/0/0/0/prechristmassale");
        events.update(&data, ServerTime::default());
        data.assert_all_read();
        assert!(events.sales[Sale::PreChristmas]);
    }

    #[test]
    fn advent_calendar_handles_empty_zero_malformed_and_negative_values() {
        let mut specials = TimedSpecials::default();
        for raw in ["", "0/3/25/extra", "bad/3/25/extra"] {
            let data = Vals::from(raw);
            specials.update_advent_calendar(&data);
            data.assert_all_read();
            assert!(specials.advent_calendar.is_none());
        }

        let positive = Vals::from("3/25/extra");
        specials.update_advent_calendar(&positive);
        positive.assert_all_read();
        let reward = specials.advent_calendar.as_ref().unwrap();
        assert_eq!(reward.typ, RewardType::Mushrooms);
        assert_eq!(reward.amount, 25);

        let negative = Vals::from("-1/30/extra");
        specials.update_advent_calendar(&negative);
        negative.assert_all_read();
        let reward = specials.advent_calendar.as_ref().unwrap();
        assert_eq!(reward.typ, RewardType::Unknown);
        assert_eq!(reward.amount, 30);
    }

    #[test]
    fn task_parses_valid_unknown_and_malformed_values() {
        let valid = Vals::from("1/3/10/2/extra");
        let task = Task::parse(&valid);
        assert_eq!(task.typ, TaskType::DrinkBeer);
        assert_eq!(task.current, 3);
        assert_eq!(task.target, 10);
        assert_eq!(task.point_reward, 2);
        valid.assert_all_read();

        let unknown = Vals::from("999/1/2/3");
        assert_eq!(Task::parse(&unknown).typ, TaskType::Unknown);
        unknown.assert_all_read();

        let malformed = Vals::from("bad/-1/not-a-number/-5");
        let task = Task::parse(&malformed);
        assert_eq!(task.typ, TaskType::Unknown);
        assert_eq!(task.current, 0);
        assert_eq!(task.target, u64::MAX);
        assert_eq!(task.point_reward, 0);
        malformed.assert_all_read();
    }

    #[test]
    fn daily_and_event_tasks_ignore_partial_tails() {
        let mut daily = DailyTasks {
            tasks: vec![Task {
                typ: TaskType::Unknown,
                current: 0,
                target: 1,
                point_reward: 0,
            }],
            ..Default::default()
        };
        let daily_data = Vals::from("2/1/1/5/1/4/2/6/2/99");
        daily.update_tasks(&daily_data);
        daily_data.assert_all_read();
        assert_eq!(daily.tasks.len(), 2);
        assert_eq!(daily.tasks[0].current, 1);
        assert_eq!(daily.tasks[0].target, 5);
        assert_eq!(daily.tasks[1].current, 2);
        assert_eq!(daily.tasks[1].target, 6);

        let mut event = EventTasks {
            tasks: vec![Task {
                typ: TaskType::Unknown,
                current: 0,
                target: 1,
                point_reward: 0,
            }],
            ..Default::default()
        };
        let event_data = Vals::from("1/1/5/1/4/2/6/2/99");
        event.update_tasks(&event_data);
        event_data.assert_all_read();
        assert_eq!(event.tasks.len(), 2);
        assert_eq!(event.tasks[0].point_reward, 1);
        assert_eq!(event.tasks[1].point_reward, 2);
    }

    #[test]
    fn event_task_info_handles_theme_sentinels_unknowns_and_extras() {
        let cases = [
            ("1700000000/1700000100/0/extra", EventTaskTheme::Unknown),
            ("1700000000/1700000100/-1/extra", EventTaskTheme::Unknown),
            ("1700000000/1700000100/245/extra", EventTaskTheme::Unknown),
            ("1700000000/1700000100/2/extra", EventTaskTheme::Gambler),
            ("1700000000/1700000100/999/extra", EventTaskTheme::Unknown),
        ];
        for (raw, expected_theme) in cases {
            let data = Vals::from(raw);
            let mut info = EventTasks::default();
            info.update_info(&data, ServerTime::default());
            data.assert_all_read();
            assert_eq!(info.theme, expected_theme);
            assert_eq!(info.start, Some(local_time(1_700_000_000)));
            assert_eq!(info.end, Some(local_time(1_700_000_100)));
        }
    }

    #[test]
    fn reward_parse_vals_uses_tolerant_field_defaults() {
        let valid = Vals::from("4/25/extra");
        let reward = Reward::parse_vals(&valid);
        assert_eq!(reward.typ, RewardType::Silver);
        assert_eq!(reward.amount, 25);
        valid.assert_all_read();

        let malformed = Vals::from("bad/-1");
        let reward = Reward::parse_vals(&malformed);
        assert_eq!(reward.typ, RewardType::Unknown);
        assert_eq!(reward.amount, 0);
        malformed.assert_all_read();
    }

    #[test]
    fn reward_chest_parses_full_data_and_rejects_truncated_counts() {
        let full = Vals::from("1/100/2/4/10/5/20");
        let chest = RewardChest::parse(&full).unwrap();
        assert!(chest.opened);
        assert_eq!(chest.required_points, 100);
        assert_eq!(chest.rewards.len(), 2);
        assert_eq!(chest.rewards[0].typ, RewardType::Silver);
        assert_eq!(chest.rewards[0].amount, 10);
        assert_eq!(chest.rewards[1].typ, RewardType::LuckyCoins);
        assert_eq!(chest.rewards[1].amount, 20);
        full.assert_all_read();

        for raw in ["0/100/2/4/10", "0/100/999999999"] {
            let truncated = Vals::from(raw);
            assert!(matches!(
                RewardChest::parse(&truncated),
                Err(SFError::ParsingError(_))
            ));
        }

        let bad_header = Vals::from("0/not-points/0");
        assert!(RewardChest::parse(&bad_header).is_err());
    }

    #[test]
    fn parse_rewards_preserves_per_chest_fallback_without_advancing_on_error() {
        let data = Vals::from("0/10/1/4/5/0/not-points/0/4/5/6");
        let chests = parse_rewards(&data);
        data.assert_all_read();
        assert_eq!(chests[0].required_points, 10);
        assert_eq!(chests[0].rewards.len(), 1);
        assert_eq!(chests[0].rewards[0].typ, RewardType::Silver);
        assert_eq!(chests[0].rewards[0].amount, 5);
        for fallback in &chests[1..] {
            assert!(!fallback.opened);
            assert_eq!(fallback.required_points, 0);
            assert!(fallback.rewards.is_empty());
        }
    }

    #[test]
    fn parse_rewards_ignores_values_after_the_third_chest() {
        let data = Vals::from("0/10/0/0/20/0/0/30/0/999/888");
        let chests = parse_rewards(&data);
        data.assert_all_read();
        assert_eq!(chests[0].required_points, 10);
        assert_eq!(chests[1].required_points, 20);
        assert_eq!(chests[2].required_points, 30);
        assert!(chests.iter().all(|chest| chest.rewards.is_empty()));
    }
}

mod calendar;
pub use calendar::*;
mod events;
pub use events::*;
mod tasks;
pub use tasks::*;
mod wheel;
pub use wheel::*;

impl Calendar {
    pub(crate) fn update_rewards(&mut self, data: &Vals<'_>) {
        self.rewards.clear();
        let complete_len = data.len() / 2 * 2;
        self.rewards = data
            .window(0..complete_len)
            .chunks(2)
            .map(|reward| CalendarReward::parse(&reward))
            .collect();
        data.ignore(complete_len..data.len(), "partial calendar reward");
    }
}

/// Everything, that changes over time
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TimedSpecials {
    /// All of the events active in the tavern
    pub events: Events,
    /// The stuff you can do for bonus rewards
    pub tasks: Tasks,
    /// Grants rewards once a day
    pub calendar: Calendar,
    /// Dr. Abawuwu's wheel
    pub wheel: Wheel,
    /// The daily reward you can collect before christmas
    pub advent_calendar: Option<Reward>,
}

impl Task {
    pub(crate) fn parse(data: &Vals<'_>) -> Task {
        let raw_typ = data.i64_or(0, 0);
        let typ = TaskType::parse(raw_typ);

        if typ == TaskType::Unknown {
            warn!("Unknown task: {data:?} {raw_typ}");
        }
        let task = Task {
            typ,
            current: data.u64_or(1, 0),
            target: data.u64_or(2, u64::MAX),
            point_reward: data.u32_or(3, 0),
        };
        data.ignore(4..data.len(), "extra task values");
        task
    }
}

/// Something you can unlock for completing tasks
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RewardChest {
    /// Whether or not this chest has been unlocked
    pub opened: bool,
    /// The amount of points required to open this chest
    pub required_points: u32,
    /// The things you will get for opening this chest
    pub rewards: Vec<Reward>,
}

/// The reward for opening a chest
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Reward {
    /// The type of the thing you are getting
    pub typ: RewardType,
    /// The amount of `typ` you get
    pub amount: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Copy, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The type of reward contained in a reward chest or advent calendar door
pub enum RewardType {
    /// Points for the Hellevator event.
    HellevatorPoints,
    /// Key cards for the Hellevator event.
    HellevatorCards,
    /// Mushrooms currency.
    Mushrooms,
    /// Silver coins.
    Silver,
    /// Lucky coins for the wheel.
    LuckyCoins,
    /// Wood fortress resource.
    Wood,
    /// Stone fortress resource.
    Stone,
    /// Arcane splinters blacksmith resource.
    Arcane,
    /// Metal blacksmith resource.
    Metal,
    /// Souls underworld resource.
    Souls,
    /// Pet fruit of a specific habitat.
    Fruit(HabitatType),
    /// A legendary gem.
    LegendaryGem,
    /// Gold fidget spinner.
    GoldFidget,
    /// Silver fidget spinner.
    SilverFidget,
    /// Bronze fidget spinner.
    BronzeFidget,
    /// A gem.
    Gem,
    /// A fruit basket.
    FruitBasket,
    /// Experience points.
    XP,
    /// A pet egg.
    Egg,
    /// Quicksand glasses / hourglasses.
    QuicksandGlass,
    /// Hall of Fame honor.
    Honor,
    /// Tavern beer.
    Beer,
    /// A portrait frame.
    Frame,
    /// A rented mount.
    Mount(Mount),
    /// An unknown reward type.
    Unknown,
}

impl RewardType {
    #[must_use]
    pub(crate) fn parse(val: i64) -> RewardType {
        match val {
            1 => RewardType::HellevatorPoints,
            2 => RewardType::HellevatorCards,
            3 => RewardType::Mushrooms,
            4 => RewardType::Silver,
            5 => RewardType::LuckyCoins,
            6 => RewardType::Wood,
            7 => RewardType::Stone,
            8 => RewardType::Arcane,
            9 => RewardType::Metal,
            10 => RewardType::Souls,
            11 => RewardType::Fruit(HabitatType::Shadow),
            12 => RewardType::Fruit(HabitatType::Light),
            13 => RewardType::Fruit(HabitatType::Earth),
            14 => RewardType::Fruit(HabitatType::Fire),
            15 => RewardType::Fruit(HabitatType::Water),
            16 => RewardType::LegendaryGem,
            17 => RewardType::GoldFidget,
            18 => RewardType::SilverFidget,
            19 => RewardType::BronzeFidget,
            20..=22 => RewardType::Gem,
            23 => RewardType::FruitBasket,
            24 => RewardType::XP,
            25 => RewardType::Egg,
            26 => RewardType::QuicksandGlass,
            27 => RewardType::Honor,
            28 => RewardType::Beer,
            29 => RewardType::Frame,
            30 => RewardType::Mount(Mount::Cow),
            31 => RewardType::Mount(Mount::Horse),
            32 => RewardType::Mount(Mount::Tiger),
            33 => RewardType::Mount(Mount::Dragon),
            x => {
                warn!("Unknown reward type: {x}");
                RewardType::Unknown
            }
        }
    }
}

impl Reward {
    pub(crate) fn parse_vals(data: &Vals<'_>) -> Reward {
        let typ = RewardType::parse(data.i64_or(0, 0));
        let amount = u64::try_from(data.i64_or(1, 0)).unwrap_or(0);
        data.ignore(2..data.len(), "extra reward values");
        Reward { typ, amount }
    }
}
/// The type of event, that is currently happening on the server
#[derive(Debug, Clone, Copy, FromPrimitive, PartialEq, Eq, Hash, EnumIter)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum Event {
    ExceptionalXPEvent = 0,
    GloriousGoldGalore,
    TidyToiletTime,
    AssemblyOfAwesomeAnimals,
    FantasticFortressFestivity,
    DaysOfDoomedSouls,
    WitchesDance,
    SandsOfTimeSpecial,
    ForgeFrenzyFestival,
    EpicShoppingSpreeExtravaganza,
    EpicQuestExtravaganza,
    EpicGoodLuckExtravaganza,
    OneBeerTwoBeerFreeBeer,
    PieceworkParty,
    LuckyDay,
    CrazyMushroomHarvest,
    HolidaySale,
    ValentinesBlessing,
    BlackGemRush,
    RumbleForRiches,
}
