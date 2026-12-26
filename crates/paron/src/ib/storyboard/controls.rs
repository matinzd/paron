//! The controls that UIKit draws itself, and the views that show progress.

use super::{
    Attributes, Frame, Graph, VIEW_PARTS, at, boolean, choice, colour_of, control_attributes,
    image_of, named_colour, number, number_attribute, picker, rect_text, refuse_others, same,
    text_of,
};
use crate::formats::xml::Element;
use crate::ib::colour;
use crate::ib::nib::Value;

/// The size of a switch from before [`SIZED_SWITCHES`](super::PlugIn::SIZED_SWITCHES).
const SWITCH: (f64, f64) = (79.0, 27.0);

/// Where such a switch is: its right side and its middle stay where they are.
pub(super) fn old_switch_frame((x, y, width, height): Frame) -> Frame {
    (
        (x + width - SWITCH.0).floor(),
        (y + (height - SWITCH.1) / 2.0).floor(),
        SWITCH.0,
        SWITCH.1,
    )
}

/// Where a view is in the nib. The wheels of a date picker have one size. A progress view is not less than 4 points high, and one of
/// a bar is a point less than that.
pub(super) fn least_size(element: &Element, (x, y, width, height): Frame) -> Frame {
    let height = match element.name.as_str() {
        "progressView" if element.attribute("progressViewStyle") == Some("bar") => {
            height.max(4.0) - 1.0
        }
        "progressView" => height.max(4.0),
        _ if picker::has_wheels(element) => return (x, y, 320.0, 216.0),
        _ => height,
    };
    (x, y, width, height)
}

/// The frame of a switch, which the loader also sets last, like a runtime attribute.
pub(super) fn size_attribute(graph: &mut Graph, element: &Element, object: usize) {
    if element.name != "switch" {
        return;
    }
    let (x, y, width, height) = graph.context.frame_of(element);
    let frame = rect_text((x, y, width, height));
    let frame = graph.string(&frame);
    let frame = graph.add(
        "NSValue",
        vec![("NS.special", Value::Small(3)), ("NS.rectval", at(frame))],
    );
    graph.runtime_attribute(object, "frame", at(frame));
}

/// What a control, with its `segments`, or a view that shows progress has after what every view has. The other
/// views have nothing here.
pub(super) fn attributes(
    graph: &mut Graph,
    element: &Element,
    segments: &[usize],
    attributes: &mut Attributes,
) -> Result<(), String> {
    let (add, keys): (AddSettings, &[&str]) = match element.name.as_str() {
        "control" => (|_| Ok(()), &[]),
        "switch" => (switch, &["title"]),
        "slider" => (slider, &["minimumValueImage", "maximumValueImage"]),
        "stepper" => (stepper, &[]),
        "pageControl" => (page_control, &[]),
        "progressView" => (progress_view, &["progressImage", "trackImage"]),
        "activityIndicatorView" => (activity_indicator, &[]),
        "segmentedControl" => (picker::segmented_control, &[]),
        "datePicker" => (
            picker::date_picker,
            &["locale", "date", "minimumDate", "maximumDate"],
        ),
        "pickerView" => (picker::picker_view, &[]),
        "colorWell" => (picker::color_well, &["title"]),
        "pasteControl" => (picker::paste_control, &[]),
        "refreshControl" => (picker::refresh_control, &[]),
        _ => return Ok(()),
    };
    let has_segments = element.name == "segmentedControl";
    let own: &[&str] = if has_segments { &["segments"] } else { &[] };
    let known = [&VIEW_PARTS, own].concat();
    refuse_others(element, &known, &[keys, &["toolTip"]].concat())?;
    if !["progressView", "activityIndicatorView", "pickerView"].contains(&element.name.as_str()) {
        control_attributes(graph, element, attributes)?;
    }
    add(&mut Settings {
        graph,
        element,
        segments,
        attributes,
    })
}

/// Writes the settings that one kind of element has.
type AddSettings = fn(&mut Settings) -> Result<(), String>;

/// The settings of one element, as they are written.
pub(super) struct Settings<'a, 'g> {
    pub(super) graph: &'a mut Graph<'g>,
    pub(super) element: &'a Element,
    /// The segments of a segmented control.
    pub(super) segments: &'a [usize],
    attributes: &'a mut Attributes,
}

impl Settings<'_, '_> {
    pub(super) fn is(&self, name: &str, value: &str) -> bool {
        self.element.attribute(name) == Some(value)
    }

    pub(super) fn push(&mut self, key: &'static str, value: Value) {
        self.attributes.push((key, value));
    }

    pub(super) fn extend(&mut self, key: &'static str, value: Option<Value>) {
        self.attributes.extend(value.map(|value| (key, value)));
    }

    /// The position of a setting among its choices, unless it is the first.
    pub(super) fn choice(&self, name: &str, choices: &[&str]) -> Result<Option<Value>, String> {
        choice(self.element, name, choices)
    }

    /// Write `written` if the document has `value` for the setting.
    pub(super) fn flag(&mut self, (name, value): (&str, &str), key: &'static str, written: bool) {
        if self.is(name, value) {
            self.push(key, boolean(written));
        }
    }

    /// The number a setting has if it is not `stock`, the one of a new object.
    fn number(&self, name: &str, unset: f64, stock: f64) -> Result<Option<f64>, String> {
        let value = number_attribute(self.element, name)?.unwrap_or(unset);
        Ok((!same(value, stock)).then_some(value))
    }

    pub(super) fn colour(&mut self, name: &str, key: &'static str) -> Result<bool, String> {
        let colour = colour_of(self.graph, self.element, name)?;
        self.attributes
            .extend(colour.map(|colour| (key, at(colour))));
        Ok(colour.is_some())
    }

    fn image(&mut self, name: &str, key: &'static str) -> Result<(), String> {
        let image = image_of(self.graph, self.element, name)?;
        self.attributes.extend(image.map(|image| (key, at(image))));
        Ok(())
    }
}

fn switch(settings: &mut Settings) -> Result<(), String> {
    if !settings.is("enabled", "NO") {
        settings.push("UISwitchEnabled", Value::Empty);
    }
    settings.flag(("on", "YES"), "UISwitchOn", true);
    settings.colour("onTintColor", "UISwitchOnTintColor")?;
    // A view in the bar of a controller can have the tint of the storyboard.
    let tint = settings
        .attributes
        .iter()
        .find(|(key, _)| *key == "UITintColor");
    let tint = tint.map(|(_, colour)| ("UISwitchTintColor", colour.clone()));
    settings.attributes.extend(tint);
    settings.colour("thumbTintColor", "UISwitchThumbTintColor")?;
    let styles = ["automatic", "checkbox", "sliding"];
    let style = choice(settings.element, "preferredStyle", &styles)?;
    settings
        .attributes
        .extend(style.map(|style| ("UISwitchStyle", style)));
    if let Some(title) = text_of(settings.element, "title")? {
        let title = settings.graph.text(settings.element, "title", &title)?;
        settings.push("UISwitchTitle", at(title));
    }
    Ok(())
}

fn slider(settings: &mut Settings) -> Result<(), String> {
    for (name, key, stock) in [
        ("value", "UIValue", 0.0),
        ("minValue", "UIMinValue", 0.0),
        ("maxValue", "UIMaxValue", 1.0),
    ] {
        if let Some(value) = settings.number(name, stock, stock)? {
            settings.push(key, Value::Number(value as f32));
        }
    }
    settings.flag(("continuous", "NO"), "UIContinuous", false);
    settings.image("minimumValueImage", "UIMinimumValueImage")?;
    settings.image("maximumValueImage", "UIMaximumValueImage")?;
    settings.colour("minimumTrackTintColor", "UIMinimumTintColor")?;
    settings.colour("maximumTrackTintColor", "UIMaximumTintColor")?;
    settings.colour("thumbTintColor", "UIThumbTintColor")?;
    let styles = ["automatic", "pad", "mac"];
    let style = choice(settings.element, "preferredBehavioralStyle", &styles)?;
    settings.push("UIBehavioralStyle", style.unwrap_or(Value::Small(0)));
    Ok(())
}

fn stepper(settings: &mut Settings) -> Result<(), String> {
    for (name, key, unset, stock) in [
        ("value", "UIValue", 0.0, 0.0),
        ("minimumValue", "UIMinimumValue", 0.0, 0.0),
        // A document says nothing for 0, and a new stepper goes to 100.
        ("maximumValue", "UIMaximumValue", 0.0, 100.0),
        ("stepValue", "UIStepValue", 1.0, 1.0),
    ] {
        if let Some(value) = settings.number(name, unset, stock)? {
            settings.push(key, Value::Double(value));
        }
    }
    settings.flag(("continuous", "NO"), "UIContinuous", false);
    settings.flag(("autorepeat", "NO"), "UIAutorepeat", false);
    settings.flag(("wraps", "YES"), "UIWraps", true);
    Ok(())
}

fn page_control(settings: &mut Settings) -> Result<(), String> {
    let pages = settings.number("numberOfPages", 0.0, 0.0)?.unwrap_or(0.0);
    let current = settings.number("currentPage", 0.0, 0.0)?.unwrap_or(0.0);
    if pages != 0.0 {
        settings.push("UINumberOfPages", number(pages as i64));
    }
    let current = current.min(pages - 1.0).max(0.0);
    settings.push("UICurrentPage", number(current as i64));
    settings.flag(("hidesForSinglePage", "YES"), "UIHideForSinglePage", true);
    settings.flag(
        ("defersCurrentPageDisplay", "YES"),
        "UIDefersCurrentPageDisplay",
        true,
    );
    settings.colour(
        "currentPageIndicatorTintColor",
        "UICurrentPageIndicatorTintColor",
    )?;
    settings.colour("pageIndicatorTintColor", "UIPageIndicatorTintColor")?;
    Ok(())
}

fn progress_view(settings: &mut Settings) -> Result<(), String> {
    let progress = settings.number("progress", 0.0, 0.0)?.unwrap_or(0.0);
    let progress = progress.clamp(0.0, 1.0);
    if progress != 0.0 {
        settings.push("UIProgress", Value::Number(progress as f32));
    }
    settings.image("progressImage", "UIProgressProgressImage")?;
    settings.colour("progressTintColor", "UIProgressProgressTintColor")?;
    let style = choice(settings.element, "progressViewStyle", &["default", "bar"])?;
    settings
        .attributes
        .extend(style.map(|style| ("UIProgressViewStyle", style)));
    settings.image("trackImage", "UIProgressTrackImage")?;
    settings.colour("trackTintColor", "UIProgressTrackTintColor")?;
    Ok(())
}

fn activity_indicator(settings: &mut Settings) -> Result<(), String> {
    // The style, the one that systems before iOS 13 know, and whether it has a colour of
    // its own.
    let (style, old_style, is_modern) = match settings.element.attribute("style") {
        None | Some("whiteLarge") => (0, 0, false),
        Some("white") => (1, 1, false),
        Some("gray") => (2, 2, false),
        Some("medium") => (100, 1, true),
        Some("large") => (101, 0, true),
        Some(other) => {
            return Err(format!(
                "the activity indicator style '{other}' is not supported yet"
            ));
        }
    };
    settings.push("UIActivityIndicatorViewStyle-Modern", Value::Small(style));
    settings.push("UIActivityIndicatorViewStyle", Value::Small(old_style));
    if !settings.is("hidesWhenStopped", "YES") {
        settings.push("UIHidesWhenStopped", Value::Flag);
    }
    settings.flag(("animating", "YES"), "UIAnimating", true);
    if settings.colour("color", "UIColor")? {
        settings.colour("color", "UITintColor")?;
        settings.push("UIDisableUpdateColorOnTraitCollectionChange", Value::Empty);
        return Ok(());
    }
    settings.push("UIColor", Value::Nil);
    let name = "secondaryLabelColor";
    if let Some(colour) = colour::system(name).filter(|_| is_modern) {
        let colour = named_colour(settings.graph, name, colour.components, colour.alpha);
        settings.push("UITintColor", at(colour));
    }
    Ok(())
}
