//! The built-in style presets, ported from `muxtools.subtitle.styles`.

use crate::ass::color::Color;
use crate::ass::style::Style;
use crate::presets::{Preset, with_complementary};

/// The shared arguments every preset starts from
/// (`muxtools.subtitle.styles.default_style_args`).
pub fn preset_base_style() -> Style {
    Style {
        bold: true,
        italic: false,
        underline: false,
        strike_out: false,
        scale_x: 100.0,
        scale_y: 100.0,
        spacing: 0.0,
        angle: 0.0,
        encoding: 1,
        alignment: 2,
        border_style: 1,
        primary_color: Color::new(0xFF, 0xFF, 0xFF, 0x00),
        secondary_color: Color::new(0xFF, 0x00, 0x00, 0x00),
        outline_color: Color::new(0x00, 0x00, 0x00, 0x00),
        back_color: Color::new(0x00, 0x00, 0x00, 0xA0),
        ..Style::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn preset(
    name: &str,
    description: &str,
    fontname: &str,
    fontsize: f64,
    outline: f64,
    shadow: f64,
    margin_l: i64,
    margin_r: i64,
    margin_v: i64,
) -> Preset {
    let mut style = preset_base_style();
    style.name = "Default".to_string();
    style.fontname = fontname.to_string();
    style.fontsize = fontsize;
    style.outline = outline;
    style.shadow = shadow;
    style.margin_l = margin_l;
    style.margin_r = margin_r;
    style.margin_v = margin_v;
    with_complementary(Preset {
        name: name.to_string(),
        description: description.to_string(),
        styles: vec![style],
    })
}

/// All eight built-in presets, in canonical order.
pub fn builtin_presets() -> Vec<Preset> {
    let cabin = preset(
        "cabin",
        "Cabin preset. https://fonts.google.com/specimen/Cabin",
        "Cabin",
        85.0,
        3.2,
        1.5,
        180,
        180,
        50,
    );

    let cabin_f = preset(
        "cabin_f",
        "A custom Cabin variant with adjusted font size and margins (by RaptoR).",
        "Cabin F",
        75.0,
        3.2,
        1.5,
        180,
        180,
        55,
    );

    let mut presets = vec![
        preset(
            "gandhi",
            "A GandhiSans-Bold preset, commonly used by GJM and MTBB. https://www.fontsquirrel.com/fonts/gandhi-sans",
            "Gandhi Sans",
            75.0,
            3.6,
            1.5,
            180,
            180,
            55,
        ),
        cabin,
        cabin_f,
        preset(
            "lato",
            "Lato preset. https://fonts.google.com/specimen/Lato",
            "Lato",
            75.0,
            3.2,
            1.5,
            180,
            180,
            55,
        ),
        preset(
            "merriweather",
            "Merriweather preset. https://fonts.google.com/specimen/Merriweather",
            "Merriweather",
            78.0,
            3.3,
            1.5,
            180,
            180,
            55,
        ),
        preset(
            "amazon_ember",
            "Amazon Ember preset. https://developer.amazon.com/en-US/alexa/branding",
            "Amazon Ember",
            78.0,
            3.5,
            1.3,
            180,
            180,
            55,
        ),
        preset(
            "ltf",
            "LinotypeFinnegan Medium preset, commonly used by Commie and Kaleido.",
            "LTFinnegan Medium",
            72.0,
            3.6,
            1.5,
            185,
            185,
            60,
        ),
        preset(
            "fira",
            "Fira Sans Medium preset. https://fonts.google.com/specimen/Fira+Sans",
            "Fira Sans Medium",
            70.0,
            3.6,
            2.5,
            185,
            185,
            56,
        ),
    ];

    // The LTF preset is not bold; Fira additionally scales X to 103.
    presets[6].styles[0].bold = false;
    for style in presets[6].styles.iter_mut().skip(1) {
        style.bold = false;
    }
    presets[7].styles[0].bold = false;
    presets[7].styles[0].scale_x = 103.0;
    for style in presets[7].styles.iter_mut().skip(1) {
        style.bold = false;
        style.scale_x = 103.0;
    }

    presets
}
