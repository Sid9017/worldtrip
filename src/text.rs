//! Interface strings in Simplified Chinese and English.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

/// A string in both languages.
#[derive(Clone, Copy, Debug)]
pub struct Text {
    pub zh: &'static str,
    pub en: &'static str,
}

impl Text {
    pub const fn new(zh: &'static str, en: &'static str) -> Text {
        Text { zh, en }
    }

    pub fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Zh => self.zh,
            Lang::En => self.en,
        }
    }
}

/// Simplified Chinese unless Gizlet asks for English.
pub fn default_lang() -> Lang {
    let var = std::env::var("GIZLET_LANG").unwrap_or_default();
    if var.to_ascii_lowercase().starts_with("en") {
        Lang::En
    } else {
        Lang::Zh
    }
}

pub const TITLE: Text = Text::new("墨游天下", "Worldtrip");
pub const CONTINUE: Text = Text::new("继续旅程", "Continue");
pub const NEW_JOURNEY: Text = Text::new("新的旅程", "New journey");
pub const LANGUAGE: Text = Text::new("English", "中文");
pub const SELECT: Text = Text::new("选择", "Select");
pub const BACK: Text = Text::new("返回", "Back");

pub const ATLAS: Text = Text::new("地图", "Atlas");
pub const MENU: Text = Text::new("菜单", "Menu");
pub const EXAMINE: Text = Text::new("查看", "Examine");
pub const ACTIVATE: Text = Text::new("点亮", "Activate");
pub const RIDE: Text = Text::new("骑马", "Ride");
pub const WALK: Text = Text::new("步行", "On foot");
pub const DISMOUNT: Text = Text::new("下马", "Dismount");
pub const ARRIVED: Text = Text::new("踏上旅途", "The journey begins");
pub const WAYSTONE_LIT: Text = Text::new("驿站石已点亮", "Waystone lit");
pub const WAYSTONE_SUB: Text = Text::new("可在地图中传送至此", "Travel here from the Atlas");
pub const ALREADY_LIT: Text = Text::new("这块驿站石已点亮", "This waystone is already lit");
pub const SOLVED_BEFORE: Text = Text::new("此谜已解", "Already solved");

pub const ZOOM: Text = Text::new("缩放", "Zoom");
pub const TRAVEL: Text = Text::new("传送", "Travel");
pub const YOU: Text = Text::new("你的位置", "You are here");
pub const NO_WAYSTONES: Text = Text::new("还没有点亮的驿站石", "No waystones lit yet");
pub const EXPLORED: Text = Text::new("已探索", "Explored");
pub const CELLS: Text = Text::new("格", "cells");

pub const ROTATE: Text = Text::new("转动", "Turn");
pub const RING: Text = Text::new("选环", "Ring");
pub const LEAVE: Text = Text::new("离开", "Leave");
pub const SUNSTONE_HINT: Text = Text::new("把每一环的太阳纹转到顶端", "Turn every ring until its sun mark points up");
pub const SUNSTONE_SUB: Text = Text::new("阿兹特克历法石 · 1479 年", "Aztec calendar stone · 1479");
pub const LINKED: Text = Text::new("带动", "Also turns");
pub const UNLOCKED: Text = Text::new("石锁开启！", "The lock opens!");
pub const COLLECT: Text = Text::new("收下", "Collect");

pub const WORKSHOP: Text = Text::new("工坊", "Workshop");
pub const MATERIALS: Text = Text::new("材料", "Materials");
pub const CRAFT: Text = Text::new("制作", "Make");
pub const OWNED: Text = Text::new("已拥有", "Owned");
pub const NOT_ENOUGH: Text = Text::new("材料不足", "Not enough materials");
pub const SUMMONED: Text = Text::new("骏马应召而来！", "A horse answers your call!");
pub const SPEED: Text = Text::new("速度", "Speed");
pub const NOTHING_YET: Text = Text::new("空空如也", "Nothing yet");

pub const CODEX: Text = Text::new("游记", "Codex");
pub const SITES: Text = Text::new("名胜", "Sites");
pub const SOLVED: Text = Text::new("已解开", "Solved");
pub const UNSOLVED: Text = Text::new("未解开", "Unsolved");
pub const LIT: Text = Text::new("已点亮", "Lit");
pub const UNLIT: Text = Text::new("未点亮", "Unlit");

pub const PAUSED: Text = Text::new("暂停", "Paused");
pub const RESUME: Text = Text::new("继续", "Resume");
pub const TO_TITLE: Text = Text::new("保存并回到标题", "Save and quit to title");
pub const QUIT_HINT: Text = Text::new("按住 Select + Start 两秒退出游戏", "Hold Select + Start for 2 s to quit");
pub const SAVE_FAILED: Text = Text::new("进度没能保存", "Progress could not be saved");
