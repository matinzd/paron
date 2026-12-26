//! Views that blur what is behind them.

use super::{Attributes, Colour, Components, Graph, VIEW_PARTS, at, id_of, number, refuse_others};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The styles of a blur, in the order of `UIBlurEffect.Style`.
const BLURS: [&str; 21] = [
    "extraLight",
    "light",
    "dark",
    "extraDark",
    "regular",
    "prominent",
    "systemUltraThinMaterial",
    "systemThinMaterial",
    "systemMaterial",
    "systemThickMaterial",
    "systemChromeMaterial",
    "systemUltraThinMaterialLight",
    "systemThinMaterialLight",
    "systemMaterialLight",
    "systemThickMaterialLight",
    "systemChromeMaterialLight",
    "systemUltraThinMaterialDark",
    "systemThinMaterialDark",
    "systemMaterialDark",
    "systemThickMaterialDark",
    "systemChromeMaterialDark",
];
const REGULAR: u8 = 4;
const PROMINENT: u8 = 5;
/// The first style that is a material of the system.
const MATERIAL: u8 = 6;

/// The first one that is dark, whatever the system looks like.
const FIRST_DARK: u8 = 16;

/// The styles of a vibrancy, in the order of `UIVibrancyEffectStyle`.
const VIBRANCIES: [&str; 8] = [
    "label",
    "secondaryLabel",
    "tertiaryLabel",
    "quaternaryLabel",
    "fill",
    "secondaryFill",
    "tertiaryFill",
    "separator",
];

/// The view that holds what an effect view shows in front of its effect.
pub(super) fn content_view(view: &Element) -> Option<&Element> {
    let mut children = view.children.iter();
    children
        .find(|child| child.attribute("key") == Some("contentView"))
        .filter(|_| view.name == "visualEffectView")
}

/// The tint of what is in front of a vibrancy, whatever the document says.
pub(super) fn tint(graph: &mut Graph, vibrancy: &Element) -> Result<usize, String> {
    let blur = style(vibrancy.child("blurEffect"))?;
    if blur < MATERIAL || vibrancy.attribute("style") != Some("label") {
        return Ok(super::white(graph));
    }
    let grey = if blur < FIRST_DARK { 0.0 } else { 1.0 };
    let colour = Colour {
        components: Components::Grey(grey),
        alpha: 0.96,
    };
    Ok(super::colour_object(graph, vec![], &colour))
}

/// What an effect view has after what every view has.
pub(super) fn attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let effects = ["blurEffect", "vibrancyEffect"];
    refuse_others(
        element,
        &[&VIEW_PARTS[..], &effects].concat(),
        &["contentView"],
    )?;
    let effect = match element.child("vibrancyEffect") {
        Some(vibrancy) => {
            let blur = style(vibrancy.child("blurEffect"))?;
            let mut values = Attributes::new();
            let style = vibrancy.attribute("style").unwrap_or("secondaryLabel");
            let style = VIBRANCIES.iter().position(|known| *known == style);
            let style = style.ok_or("this style of a vibrancy is not supported yet")?;
            if blur >= MATERIAL {
                values.push(("UIVibrancyEffectVibrancyStyle", Value::Small(style as u8)));
            }
            let keys = [
                "UIVibrancyEffectBlurMaterialStyle",
                "UIVibrancyEffectBlurAutomaticStyle",
                "UIVibrancyEffectBlurStyle",
            ];
            values.extend(blur_values(keys, blur));
            graph.add("UIVibrancyEffect", values)
        }
        None => {
            let keys = [
                "UIBlurEffectMaterialStyle",
                "UIBlurEffectAutomaticStyle",
                "UIBlurEffectStyle",
            ];
            let blur = style(element.child("blurEffect"))?;
            graph.add("UIBlurEffect", blur_values(keys, blur))
        }
    };
    let content = content_view(element).map(id_of).transpose()?;
    attributes.extend([
        ("UIVisualEffectViewEffect", at(effect)),
        ("UIVisualEffectViewGroupName", Value::Nil),
        (
            "UIVisualEffectViewContentView",
            content.map_or(Value::Nil, |id| at(graph.ids[id])),
        ),
    ]);
    Ok(())
}

fn style(blur: Option<&Element>) -> Result<u8, String> {
    let Some(blur) = blur else {
        return Ok(REGULAR);
    };
    let name = blur.attribute("style").unwrap_or("light");
    let style = BLURS.iter().position(|known| *known == name);
    let style = style.ok_or_else(|| format!("a blur of the style {name} is not supported yet"))?;
    Ok(style as u8)
}

/// How a nib has the style of a blur: with the older styles that come closest to it, for a
/// system that does not know it.
fn blur_values([material, automatic, plain]: [&'static str; 3], style: u8) -> Attributes {
    let kind = match style {
        10 => PROMINENT,
        6..=9 => REGULAR,
        _ => style,
    };
    let nearest = match kind {
        0..=3 => kind,
        PROMINENT | 15 => 0,
        REGULAR | 11..=14 => 1,
        _ => 2,
    };
    let mut values = Attributes::new();
    if style >= MATERIAL {
        values.push((material, number(style.into())));
    }
    if [REGULAR, PROMINENT].contains(&kind) {
        values.push((automatic, Value::Small(kind)));
    }
    values.push((plain, Value::Small(nearest)));
    values
}

/// Name the settings under `element` that `ibtool` leaves out.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    let id = element.attribute("id").unwrap_or_default();
    if let Some(vibrancy) = element.child("vibrancyEffect") {
        let blur = style(vibrancy.child("blurEffect"));
        if vibrancy.attribute("style").is_some() && blur.is_ok_and(|blur| blur < MATERIAL) {
            warnings.push(format!(
                "the style of the vibrancy of {id} is left out: it needs the blur of a system \
                 material"
            ));
        }
        let content = content_view(element);
        if content.is_some_and(|view| super::keyed(view, "color", "tintColor").is_some()) {
            warnings.push(format!(
                "the tint of the content of {id} is left out: a vibrant view has its own"
            ));
        }
    }
    for child in &element.children {
        left_out(child, warnings);
    }
}
