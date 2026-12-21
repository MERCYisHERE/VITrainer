use alloc::{format, string::String, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Game, Result};

pub const ROOT: u32 = 502;
const FIRST_PAGE: u32 = 503;
const TITLES: [&str; 3] = ["Background", "Header Logo", "Open & Close"];
static TRANSITION_PREVIEW: AtomicU32 = AtomicU32::new(0);

enum Control {
    Choice(&'static [&'static str]),
    Slider { min: u16, max: u16, step: u16, unit: &'static str },
}

struct OptionRow {
    key: &'static str,
    label: &'static str,
    control: Control,
    default: u16,
}

const BACKGROUND: &[OptionRow] = &[
    OptionRow { key: "motion_bg", label: "Animation", control: Control::Choice(&[
        "Off", "Snowfall", "Reactive Triangles", "Signal Lines", "Drifting Embers", "Orbit Grid",
        "Rain on Glass", "Circuit Routes", "Aurora Ribbons", "Constellation Map", "Selection Ripples",
    ]), default: 0 },
    OptionRow { key: "motion_bg_speed", label: "Speed", control: Control::Slider { min: 25, max: 250, step: 5, unit: "%" }, default: 100 },
    OptionRow { key: "motion_bg_origin", label: "Start At", control: Control::Choice(&["Top Of Header", "Below Header", "Highlighted Row"]), default: 1 },
    OptionRow { key: "motion_bg_color", label: "Color", control: Control::Choice(&["Theme Accent", "White", "Ice Blue", "Purple", "Warm Gold", "Mint", "Coral"]), default: 0 },
    OptionRow { key: "motion_bg_density", label: "Density", control: Control::Slider { min: 10, max: 100, step: 5, unit: "%" }, default: 45 },
    OptionRow { key: "motion_bg_opacity", label: "Opacity", control: Control::Slider { min: 10, max: 100, step: 5, unit: "%" }, default: 40 },
    OptionRow { key: "motion_aurora_rows", label: "Aurora Ribbon Height", control: Control::Slider { min: 1, max: 3, step: 1, unit: "" }, default: 1 },
];

const LOGO: &[OptionRow] = &[
    OptionRow { key: "motion_logo", label: "Animation", control: Control::Choice(&[
        "Off", "Breathe", "Soft Float", "Focus Pulse", "Slow Tilt", "Light Sweep",
        "Prism Sweep", "Underline Trace", "Perspective Rock", "Satin Glint", "Soft Lock-In",
    ]), default: 0 },
    OptionRow { key: "motion_logo_speed", label: "Speed", control: Control::Slider { min: 25, max: 250, step: 5, unit: "%" }, default: 100 },
    OptionRow { key: "motion_logo_strength", label: "Intensity", control: Control::Slider { min: 5, max: 100, step: 5, unit: "%" }, default: 50 },
    OptionRow { key: "motion_logo_color", label: "Sweep Color", control: Control::Choice(&["Theme Accent", "White", "Ice Blue", "Purple", "Warm Gold", "Mint", "Coral"]), default: 1 },
];

const TRANSITION: &[OptionRow] = &[
    OptionRow { key: "motion_transition", label: "Animation", control: Control::Choice(&[
        "Off", "Classic Slide & Fade", "Fade", "Soft Scale", "Vertical Drift", "Wipe Reveal",
        "Right Glide", "Center Shutter", "Lens Pull", "Hinge Drop", "Diagonal Reveal",
    ]), default: 1 },
    OptionRow { key: "motion_open_ms", label: "Open Duration", control: Control::Slider { min: 70, max: 520, step: 10, unit: " ms" }, default: 140 },
    OptionRow { key: "motion_close_ms", label: "Close Duration", control: Control::Slider { min: 70, max: 520, step: 10, unit: " ms" }, default: 140 },
    OptionRow { key: "motion_transition_strength", label: "Travel & Scale", control: Control::Slider { min: 10, max: 150, step: 5, unit: "%" }, default: 100 },
];

const SECTIONS: [&[OptionRow]; 3] = [BACKGROUND, LOGO, TRANSITION];

impl OptionRow {
    fn read(&self, g: &Game<'_>) -> u16 {
        let value = g.store().get_i64(&format!("style.{}", self.key)).unwrap_or(i64::from(self.default));
        match self.control {
            Control::Choice(items) => value.clamp(0, (items.len() - 1) as i64) as u16,
            Control::Slider { min, max, .. } => value.clamp(i64::from(min), i64::from(max)) as u16,
        }
    }

    fn row(&self, g: &Game<'_>) -> Row {
        let value = self.read(g);
        let row = Row::action(self.label).with_horizontal_adjustment(true);
        match self.control {
            Control::Choice(items) => row.detail(items[value as usize]),
            Control::Slider { min, max, unit, .. } => row.detail(format!("{value}{unit}"))
                .with_slider(((value - min) * 100 / (max - min)) as u8),
        }.description("Use D-pad Left or Right to change this setting.")
    }
}

fn section(g: &Game<'_>, index: usize) -> Page {
    let mut rows: Vec<_> = SECTIONS[index].iter().map(|opt| opt.row(g)).collect();
    if index == 0 {
        let height = BACKGROUND.len() - 1;
        rows[height] = BACKGROUND[height].row(g)
            .description("Set the height in menu rows. Aurora Ribbons always rise from the footer.");
    }
    if index == 2 {
        rows.push(Row::action("Preview Transition").description("Replay the opening animation with these settings."));
    }
    Page::new(FIRST_PAGE + index as u32, TITLES[index], rows)
}

pub fn root(g: &Game<'_>) -> Page {
    let rows: Vec<_> = TITLES.iter().enumerate().map(|(i, &label)| {
        let animation = &SECTIONS[i][0];
        let Control::Choice(items) = animation.control else { unreachable!() };
        Row::submenu(label).detail(items[animation.read(g) as usize])
    }).collect();
    Page::new(ROOT, "Menu Animations", rows)
}

pub fn append_style(g: &Game<'_>, style: &mut String) {
    use core::fmt::Write;
    for option in SECTIONS.iter().copied().flatten() {
        let _ = write!(style, "\n{}={}", option.key, option.read(g));
    }
    let _ = write!(style, "\nmotion_preview={}", TRANSITION_PREVIEW.load(Relaxed));
}

pub fn event(g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
    if let Event::Selected { page: ROOT, row } = *event {
        if row < SECTIONS.len() {
            menu.push(section(g, row));
        }
        return Ok(true);
    }
    if matches!(*event, Event::Selected { page, row } if page == FIRST_PAGE + 2 && row == TRANSITION.len()) {
        TRANSITION_PREVIEW.fetch_add(1, Relaxed);
        g.set_menu_style(&super::style_spec(g));
        return Ok(true);
    }
    let Event::Adjust { page, right } = *event else { return Ok(false) };
    let Some(index) = page.checked_sub(FIRST_PAGE).map(|id| id as usize).filter(|&id| id < SECTIONS.len()) else {
        return Ok(false);
    };
    let Some(row) = menu.page().map(|view| view.selected()) else { return Ok(false) };
    let Some(opt) = SECTIONS[index].get(row) else { return Ok(false) };
    let current = opt.read(g);
    let next = match opt.control {
        Control::Choice(items) => {
            let n = items.len() as u16;
            (current + if right { 1 } else { n - 1 }) % n
        }
        Control::Slider { min, max, step, .. } => if right {
            current.saturating_add(step).min(max)
        } else {
            current.saturating_sub(step).max(min)
        },
    };
    if current != next {
        g.store().set(&format!("style.{}", opt.key), next)?;
        g.set_menu_style(&super::style_spec(g));
        if let Some(page) = menu.open_page_mut(ROOT) {
            page.set_rows(root(g).rows);
        }
        if let Some(page) = menu.page_mut() {
            page.set_rows(section(g, index).rows);
        }
    }
    Ok(true)
}
