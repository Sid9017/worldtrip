use super::catalog::{events, year_text, Trial, ERAS, ERA_YEARS, TOTAL};
use super::journal::Outcome;
use super::{illustration, route, Chapter, Page};
use crate::art::{self, pal::*, Glyph};
use crate::gfx::{self, fade, Align};
use crate::ink;
use crate::text::Lang;

pub(super) fn draw(chapter: &Chapter, [a, b, x, y]: [&str; 4]) {
    if chapter.page == Page::Route {
        draw_route(chapter, b);
        return;
    }
    art::paper();
    if chapter.page == Page::Atlas {
        draw_atlas(chapter, b);
        return;
    }
    let Some(journal) = &chapter.journal else {
        heading("第一章  中国", "墨游天下");
        illustration::draw(34.0, 107.0, 266.0, 277.0, "river", 1129);
        for (i, (era, years)) in ERAS.iter().zip(ERA_YEARS).enumerate() {
            let y = 130.0 + 44.0 * i as f32;
            choice(era, 330.0, y, 276.0, i == chapter.sel);
            gfx::text(years, 598.0, y + 3.0, 14.0, SEPIA, Align::Right);
        }
        prompt(a, "选择出生时代", b, "返回");
        error(chapter);
        return;
    };
    let id = if chapter.page == Page::Codex { chapter.sel } else { journal.current };
    let event = &events()[id];
    let era = ERAS[event.era];
    if chapter.page == Page::Mechanism {
        heading(event.title, &format!("{era}  /  {}", event.site));
        let puzzle = chapter.puzzle.as_ref().unwrap();
        puzzle.draw(320.0, 234.0, Lang::Zh);
        puzzle.draw_controls(a, b);
        return;
    }
    let subtitle = format!("{era}  /  {}  /  {}", event.year, event.site);
    heading(if chapter.page == Page::Epitaph { "墓志" } else { event.title }, &subtitle);
    let scene = if chapter.page == Page::Epitaph { "book" } else { event.scene };
    illustration::draw(28.0, 107.0, 266.0, 269.0, scene, id as u32);
    let folio = format!("第 {} 世   /   已阅 {} / {}", journal.lives, journal.records.len(), TOTAL);
    gfx::text(&folio, 28.0, 385.0, 14.0, SEPIA, Align::Left);
    match chapter.page {
        Page::Warning => {
            right_text("事件提示", 112.0, 19.0);
            right_text("本段涉及历史上的战乱、迫害或强制迁徙等经历。剧情从普通人的视角展开。", 151.0, 17.0);
            prompt(a, "继续", "Start", "回标题");
        }
        Page::Story => {
            gfx::text(event.role, 320.0, 109.0, 15.0, SEPIA, Align::Left);
            right_text(event.context, 141.0, 17.0);
            for (i, line) in event.choices.iter().enumerate() {
                choice(line, 320.0, 288.0 + 49.0 * i as f32, 291.0, i == chapter.sel);
            }
            prompt(a, "确认", x, "游记");
            extra_prompt(y, "图册");
        }
        Page::Result => {
            let outcome = journal.result.expect("result page has outcome");
            let name = match outcome {
                Outcome::Success => "记入游记",
                Outcome::Setback => "留下遗憾",
                _ => "此世已尽",
            };
            right_text(name, 112.0, 20.0);
            let text = match outcome {
                Outcome::Success => event.results[0],
                Outcome::Setback => event.results[1],
                Outcome::DiedWithoutSupplies => "手边的水粮已经用完。这一次，你没能撑到行程的终点。",
                Outcome::DiedOnRoad => "险情追上了你。同行的人接过你的残图，把尚未走完的路记了下来。",
                Outcome::DiedInEvent => "你决定留下。同行的人等到天明，仍未等到你回来。",
            };
            right_text(text, 153.0, 17.0);
            let bottom = right_text("史实", 256.0, 15.0);
            gfx::text_wrapped(event.note, 320.0, 262.0 + bottom, 290.0, 15.0, 22.0, SEPIA, Align::Left);
            prompt(a, if journal.next_in_life().is_some() { "下一事件" } else { "查看墓志" }, "Start", "回标题");
        }
        Page::Epitaph => {
            let origin = &events()[journal.origin];
            let end = if journal.result.is_some_and(Outcome::fatal) {
                event.anchor
            } else {
                (origin.anchor + 50).max(event.anchor)
            };
            right_text(&format!("生于{}，卒于{}。", year_text(origin.anchor - 16), year_text(end)), 112.0, 17.0);
            right_text(&format!("{}人，最初以{}的身份踏上旅途。", origin.site, origin.role), 175.0, 17.0);
            let reason = match journal.result {
                Some(Outcome::DiedOnRoad) => "途中遇险",
                Some(Outcome::DiedWithoutSupplies) => "水粮耗尽",
                Some(Outcome::DiedInEvent) => "留下后失踪",
                _ => "晚年终老",
            };
            let recorded =
                journal.records.range(journal.origin..=journal.current).filter(|(_, bits)| **bits & 1 != 0).count();
            right_text(&format!("{reason}。本世记下 {recorded} 件事。"), 243.0, 17.0);
            right_text(
                &format!(
                    "转生将从{}代的{}开始。前世残图继续保留。",
                    ERAS[events()[journal.rebirth_target()].era],
                    events()[journal.rebirth_target()].site
                ),
                293.0,
                16.0,
            );
            prompt(a, if journal.records.len() == TOTAL { "阅完本章" } else { "转生" }, "Start", "回标题");
        }
        Page::Codex => {
            let stamp = match journal.records.get(&id).copied() {
                Some(bits) if bits & 1 != 0 => "完成",
                Some(_) => "已目睹",
                None => "未经历",
            };
            right_text(&format!("游记 {} / {}   {stamp}", id + 1, TOTAL), 112.0, 17.0);
            right_text(&format!("{}  /  {}", route::sheet_name(event), event.role), 151.0, 15.0);
            right_text(event.note, 190.0, 17.0);
            gfx::text("左右翻页  上下跳十页", 320.0, 340.0, 15.0, SEPIA, Align::Left);
            prompt(b, "返回", y, "图册");
        }
        Page::Pattern => {
            let p = chapter.pattern.as_ref().unwrap();
            right_text(
                if chapter.inspected {
                    "照草图的顺序选择四个步骤。"
                } else {
                    "从左到右记下工序，然后合上草图。"
                },
                115.0,
                17.0,
            );
            let labels = super::pattern_steps(event.title);
            for (i, &step) in if chapter.inspected { p.order.as_slice() } else { &[0, 1, 2, 3] }.iter().enumerate() {
                let x = 349.0 + i as f32 * 71.0;
                mark(step, x, 190.0, chapter.inspected && i == p.cursor);
                gfx::text(labels[step], x, 216.0, 15.0, INK, Align::Center);
            }
            if chapter.inspected {
                right_text(&format!("已摆放 {} / 4", p.solved), 253.0, 17.0);
            }
            prompt(a, if chapter.inspected { "落子" } else { "合上草图" }, b, "放弃机关");
        }
        Page::Supply => {
            let stock = chapter.supply.as_ref().unwrap();
            let (food, water) = stock.requirement(id);
            right_text(&format!("第 {} / {} 日", stock.day + 1, stock.days), 112.0, 19.0);
            right_text(&format!("现有  粮 {}   水 {}", stock.food, stock.water), 163.0, 18.0);
            right_text(&format!("今天需要  粮 {food}   水 {water}"), 206.0, 18.0);
            choice("补一份粮后赶路", 320.0, 276.0, 290.0, chapter.sel == 0);
            choice("补一份水后赶路", 320.0, 325.0, 290.0, chapter.sel == 1);
            prompt(a, "出发", "Start", "回标题");
        }
        Page::Passage | Page::Years => {
            let text = if chapter.page == Page::Years {
                "年岁流转"
            } else if chapter.passage == 0 {
                "离岸"
            } else {
                "抵岸"
            };
            right_text(text, 118.0, 20.0);
            let detail = if chapter.page == Page::Years {
                event.note
            } else if chapter.passage == 0 {
                "江岸在水雾里退远。你把眼下走过的一段留在图册里。"
            } else {
                event.note
            };
            right_text(detail, 163.0, 17.0);
            prompt(a, "翻页", "Start", "回标题");
        }
        Page::Risk => {
            right_text(event.results[1], 116.0, 17.0);
            choice("与同行人一起撤离", 320.0, 277.0, 291.0, chapter.sel == 0);
            choice("冒险留下，独自等候", 320.0, 326.0, 291.0, chapter.sel == 1);
            prompt(a, "确认", "Start", "回标题");
        }
        Page::Complete => {
            right_text("第一章已阅完", 112.0, 22.0);
            right_text(&format!("共走过 {} 世，游记已收录全部 {} 件事件。", journal.lives, TOTAL), 160.0, 17.0);
            right_text("前世残图和游记随下一世保留。", 248.0, 16.0);
            prompt(a, "再入一世", b, "回标题");
        }
        Page::Mechanism | Page::Start | Page::Route | Page::Atlas => unreachable!(),
    }
    error(chapter);
}

fn heading(title: &str, subtitle: &str) {
    gfx::text(subtitle, 28.0, 23.0, 15.0, SEPIA, Align::Left);
    gfx::text_spaced(title, 28.0, 47.0, 32.0, 2.0, INK, Align::Left);
    gfx::line(28.0, 94.0, 612.0, 94.0, 1.0, SEPIA);
}

fn right_text(text: &str, y: f32, size: f32) -> f32 {
    gfx::text_wrapped(text, 320.0, y, 290.0, size, size * 1.48, INK, Align::Left)
}

fn choice(label: &str, x: f32, y: f32, width: f32, selected: bool) {
    if selected {
        gfx::rect(x, y - 5.0, width, 34.0, fade(VERMILION, 0.1));
        gfx::rect(x + 5.0, y + 5.0, 7.0, 8.0, VERMILION);
        gfx::line(x, y + 29.0, x + width, y + 29.0, 1.4, VERMILION);
    } else {
        gfx::line(x, y + 29.0, x + width, y + 29.0, 0.7, fade(SEPIA, 0.65));
    }
    gfx::text(label, x + 20.0, y, 16.0, INK, Align::Left);
}

fn mark(symbol: usize, x: f32, y: f32, selected: bool) {
    let col = if selected { VERMILION } else { INK };
    art::rect_line(x - 21.0, y - 21.0, 42.0, 42.0, 1.0, col);
    match symbol {
        0 => art::circle_line(x, y, 9.0, 2.3, col),
        1 => gfx::tri((x - 10.0, y + 8.0), (x, y - 10.0), (x + 10.0, y + 8.0), col),
        2 => gfx::rect(x - 8.0, y - 8.0, 16.0, 16.0, col),
        _ => {
            gfx::rect(x - 2.0, y - 10.0, 4.0, 20.0, col);
            gfx::rect(x - 10.0, y - 2.0, 20.0, 4.0, col);
        }
    }
}

fn prompt(a: &str, yes: &str, b: &str, no: &str) {
    gfx::line(28.0, 424.0, 612.0, 424.0, 0.7, SEPIA);
    for (x, button, label, hot) in [(30.0, a, yes, true), (252.0, b, no, false)] {
        if button.is_empty() {
            continue;
        }
        let w = art::button(button, x, 440.0, 19.0, hot);
        gfx::text(label, x + w + 9.0, 440.0, 16.0, INK, Align::Left);
    }
}

fn extra_prompt(button: &str, label: &str) {
    let width = art::button(button, 474.0, 440.0, 19.0, false);
    gfx::text(label, 483.0 + width, 440.0, 16.0, INK, Align::Left);
}

fn draw_atlas(chapter: &Chapter, b: &str) {
    let Some((sheet, terrain)) = &chapter.sheet else { return };
    let event = &events()[chapter.sel];
    let journal = chapter.journal.as_ref().unwrap();
    let era = ERAS[event.era];
    heading(route::name(*sheet), &format!("{era}  /  图册"));
    let (west, north, east, south) = route::bounds(*sheet);
    let (ox, oy, ow, oh) = (29.0, 113.0, 582.0, 249.0);
    let project = |(x, y)| (ox + (x - west) / (east - west) * ow, oy + (y - north) / (south - north) * oh);
    let color = |kind| match kind {
        0 | 1 => fade(WATER, 0.48),
        2 => fade(WATER, 0.74),
        5 => fade(SEPIA, 0.30),
        6 => fade(GOLD, 0.28),
        _ => fade(SEPIA, 0.14),
    };
    for row in 0..27 {
        for col in 0..60 {
            let x = west + (east - west) * (col as f32 + 0.5) / 60.0;
            let y = north + (south - north) * (row as f32 + 0.5) / 27.0;
            let kind = if *sheet < 5 {
                terrain.at_f(x, y)
            } else {
                terrain.overview[((y as usize / 16).min(terrain.overview_h as usize - 1)) * terrain.overview_w as usize
                    + (x as usize / 16).min(terrain.overview_w as usize - 1)]
            };
            gfx::rect(
                ox + col as f32 * ow / 60.0,
                oy + row as f32 * oh / 27.0,
                ow / 60.0 + 0.3,
                oh / 27.0 + 0.3,
                color(kind),
            );
        }
    }
    art::rect_line(ox, oy, ow, oh, 1.0, SEPIA);
    for &(_, x, y) in journal.traces.range((*sheet, 0, 0)..(*sheet + 1, 0, 0)) {
        let (x, y) = project((x as f32, y as f32));
        if (ox..ox + ow).contains(&x) && (oy..oy + oh).contains(&y) {
            gfx::circle(x, y, 1.8, fade(SEPIA, 0.5));
        }
    }
    for (id, stop) in events().iter().enumerate() {
        if stop.era == event.era && route::sheet_id(stop) == *sheet && id != chapter.sel {
            let (x, y) = project(route::project(stop, *sheet));
            gfx::circle(x, y, 2.8, if journal.records.contains_key(&id) { INK } else { SEPIA });
        }
    }
    let (x, y) = project(route::project(event, *sheet));
    art::circle_line(x, y, 6.0, 1.3, VERMILION);
    gfx::circle(x, y, 2.4, VERMILION);
    gfx::text(&format!("{}  /  {}", event.site, event.title), 29.0, 376.0, 18.0, INK, Align::Left);
    gfx::text("左右查看同一时代的事件", 610.0, 382.0, 14.0, SEPIA, Align::Right);
    prompt(b, "返回", "", "");
}

fn error(chapter: &Chapter) {
    if let Some(text) = chapter.error {
        gfx::text(text, 610.0, 400.0, 15.0, VERMILION, Align::Right);
    }
}

fn draw_route(chapter: &Chapter, b: &str) {
    let route = chapter.route.as_ref().unwrap();
    let world = &route.world;
    let a = crate::assets::get();
    let cam = world.cam;
    ink::draw_map(&world.map, cam, a.map_shader);
    ink::draw_marks(&world.map, cam, 0.0);
    world.tracks.draw(cam);
    ink::draw_fog(&world.fog, &world.spread, cam, a.fog_shader);
    let journal = chapter.journal.as_ref().unwrap();
    let (left, top, w, h) = cam.window(0);
    for &(_, x, y) in journal.traces.range((route.sheet, 0, 0)..(route.sheet + 1, 0, 0)) {
        if (left..left + w).contains(&x) && (top..top + h).contains(&y) {
            let (px, py) = cam.screen(x as f32 + 0.5, y as f32 + 0.5);
            gfx::circle(px, py, 3.0, fade(SEPIA, 0.33));
        }
    }
    if let Some(&(x, y)) = route.targets.get(route.reached) {
        let (x, y) = cam.screen(x, y);
        let x = x.clamp(20.0, 620.0);
        let y = y.clamp(86.0, 398.0);
        art::circle_line(x, y, 10.0, 2.0, VERMILION);
        gfx::circle(x, y, 3.4, VERMILION);
    }
    let (x, y) = cam.screen(world.pos.0, world.pos.1);
    art::traveller(x, y + 5.0, world.face, world.walk, world.moving, 1.0);
    let event = &events()[journal.current];
    art::sheet(16.0, 12.0, 360.0, 61.0);
    gfx::text(event.site, 26.0, 20.0, 20.0, INK, Align::Left);
    let action = match route.trial {
        Trial::Escape => "赶往避险处",
        Trial::Delivery => "到达交接点",
        _ => "查看标记位置",
    };
    gfx::text(&format!("{action}  {}/{}", route.reached, route.targets.len()), 26.0, 45.0, 15.0, SEPIA, Align::Left);
    if let Some(left) = route.time_left {
        art::sheet(523.0, 12.0, 101.0, 46.0);
        gfx::text(&format!("{} 秒", left.ceil()), 573.0, 24.0, 18.0, VERMILION, Align::Center);
    }
    art::sheet(16.0, 419.0, 608.0, 46.0);
    art::glyph(Glyph::Boot, 36.0, 442.0);
    gfx::text("沿朱红标记前进", 52.0, 432.0, 16.0, INK, Align::Left);
    gfx::text(&format!("{b} 放弃   Start 回标题"), 596.0, 432.0, 15.0, INK, Align::Right);
}
