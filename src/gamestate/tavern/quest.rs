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
    gamestate::{
        ServerTime,
        items::{ITEM_PARSE_LEN, Item},
    },
    response::Vals,
};

impl DiceGame {
    pub(crate) fn update(&mut self, data: &Vals<'_>, server_time: ServerTime) {
        self.next_free = data.server_time_opt(0, server_time);
        self.remaining = data.u8_or(1, 0);
        data.ignore(2.., "extra dice values");
    }

    pub(crate) fn update_status(&mut self, data: &Vals<'_>) {
        let mut valid = true;
        let mut dices = Vec::with_capacity(data.len());
        for raw in data.iter() {
            match raw.parse::<u8>().ok().and_then(DiceType::from_u8) {
                Some(typ) => dices.push(typ),
                None => valid = false,
            }
        }
        self.current_dice = if valid { dices } else { Vec::new() };
    }

    pub(crate) fn update_reward(
        &mut self,
        data: &Vals<'_>,
    ) -> Result<(), SFError> {
        let raw = data.u32(0)?;
        let win_typ =
            DiceType::from_u32(raw.saturating_sub(1)).ok_or_else(|| {
                SFError::ParsingError(format!(
                    "{}: {}",
                    "dice reward type", raw
                ))
            })?;
        let amount = data.u32(1)?;
        data.ignore(2.., "extra dice reward values");
        self.reward = Some(DiceReward { win_typ, amount });
        Ok(())
    }
}

impl Tavern {
    /// Checks if the player is currently doing anything. Note that this may
    /// change between calls, as expeditions finish without sending any collect
    /// commands. In most cases you should match on the `current_action`
    /// yourself and collect/wait, if necessary, but if you want a quick sanity
    /// check somewhere, to make sure you are idle, this is the function for you
    #[must_use]
    pub fn is_idle(&self) -> bool {
        match self.current_action {
            CurrentAction::Idle => true,
            CurrentAction::Expedition => self.expeditions.active.is_none(),
            _ => false,
        }
    }

    /// Gives you the same tasks, that the person in the tavern would present
    /// you with. When expeditions are available and they are not disabled by
    /// the `questing_preference`, they will be shown. Otherwise you will get
    /// quests
    #[must_use]
    pub fn available_tasks(&self) -> AvailableTasks<'_> {
        if self.questing_preference == ExpeditionSetting::PreferExpeditions
            && self.expeditions.is_event_ongoing()
        {
            AvailableTasks::Expeditions(&self.expeditions.available)
        } else {
            AvailableTasks::Quests(&self.quests)
        }
    }

    /// The expedition/questing setting can only be changed, before any
    /// alu/thirst for adventure is used that day
    #[must_use]
    pub fn can_change_questing_preference(&self) -> bool {
        self.thirst_for_adventure_sec == 6000 && self.beer_drunk == 0
    }

    pub(crate) fn update_quests(&mut self, data: &Vals<'_>) {
        data.ignore(0..2, "quest header values");
        let quest_data = data.window(2..data.len());
        let complete = quest_data.len() / 7;
        for (idx, quest) in self.quests.iter_mut().enumerate().take(complete) {
            quest.update(&quest_data.window(idx * 7..(idx + 1) * 7));
        }
        quest_data.ignore(complete * 7.., "partial quest tail");
        data.ignore(23.., "values beyond the third quest");
    }

    pub(crate) fn update_quest_items(
        &mut self,
        data: &Vals<'_>,
    ) -> Result<(), SFError> {
        let complete = data.len() / ITEM_PARSE_LEN;
        for (idx, quest) in
            self.quests.iter_mut().enumerate().take(complete.min(3))
        {
            let chunk =
                data.window(idx * ITEM_PARSE_LEN..(idx + 1) * ITEM_PARSE_LEN);
            quest.item = Item::parse(&chunk)?;
        }
        let leftover = data.len() % ITEM_PARSE_LEN;
        if leftover > 0 {
            warn!(
                "Server response contains {leftover} leftover values when \
                 chunked by {ITEM_PARSE_LEN}"
            );
        }
        data.ignore(complete * ITEM_PARSE_LEN.., "partial quest item tail");
        data.ignore(3 * ITEM_PARSE_LEN.., "quest items beyond the third slot");
        Ok(())
    }
}

/// One of the three possible quests in the tavern
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Quest {
    /// The length of this quest in sec (without item enchantment)
    pub base_length: u32,
    /// The silver reward for this quest (without item enchantment)
    pub base_silver: u32,
    /// The xp reward for this quest (without item enchantment)
    pub base_experience: u32,
    /// The item reward for this quest
    pub item: Option<Item>,
    /// The place where this quest takes place. Useful for the scrapbook
    pub location_id: Location,
    /// The enemy you fight in this quest. Useful for the scrapbook
    pub monster_id: u16,
}

/// The background/location for a quest, or another activity
#[derive(Debug, Default, Clone, PartialEq, Eq, Copy, FromPrimitive, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum Location {
    #[default]
    SprawlingJungle = 1,
    SkullIsland,
    EvernightForest,
    StumbleSteppe,
    ShadowrockMountain,
    SplitCanyon,
    BlackWaterSwamp,
    FloodedCaldwell,
    TuskMountain,
    MoldyForest,
    Nevermoor,
    BustedLands,
    Erogenion,
    Magmaron,
    SunburnDesert,
    Gnarogrim,
    Northrunt,
    BlackForest,
    Maerwynn,
    PlainsOfOzKorr,
    RottenLands,
}

impl Quest {
    /// Checks if this is a red quest, which means a special enemy + extra
    /// rewards
    #[must_use]
    pub fn is_red(&self) -> bool {
        matches!(self.monster_id, 139 | 145 | 148 | 152 | 155 | 157)
    }

    pub(crate) fn update(&mut self, data: &Vals<'_>) {
        // NOTE: [0], [1] are just flavor text
        data.ignore(0..2, "quest flavor text");
        let raw_monster_id = -data.i64_or(2, 0);
        self.monster_id = u16::try_from(raw_monster_id).unwrap_or_else(|_| {
            warn!(
                "Invalid value for quest monster id in server response: \
                 {raw_monster_id}"
            );
            0
        });
        self.location_id = data.enum_opt(3).unwrap_or_default();
        self.base_length = data.u32_or(4, 100_000);
        self.base_experience = data.u32_or(5, 0);
        self.base_silver = data.u32_or(6, 0);
        data.ignore(7.., "extra quest values");
    }
}

/// The thing the player is currently doing
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CurrentAction {
    /// The character is not doing anything and can basically do anything
    #[default]
    Idle,
    /// The character is working on guard duty right now. If `busy_until <
    /// Local::now()`, you can send a `WorkFinish` command
    CityGuard {
        /// The total amount of hours the character has decided to work
        hours: u8,
        /// The time at which the guard job will be over
        busy_until: DateTime<Local>,
    },
    /// The character is doing a quest right now. If `busy_until <
    /// Local::now()` you can send a `FinishQuest` command
    Quest {
        /// 0-2 index into tavern quest array
        quest_idx: u8,
        /// The time, at which the quest can be finished
        busy_until: DateTime<Local>,
    },
    /// The player is currently doing an expedition. This can be wrong, if the
    /// last expedition timer elapsed since sending the last request
    Expedition,
    /// The character is not able to do something, but we do not know what.
    /// Most likely something from a new update
    Unknown(Option<DateTime<Local>>),
}
