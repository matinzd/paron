//! Controls that let the user pick something: a segment, a date, a row, a colour, or what is
//! on the pasteboard. Also the control that refreshes a table.

use super::controls::Settings;
use super::{
    Graph, at, attributed_text, colour_of, id_of, keyed, number, number_attribute, point, rect,
    refuse_others, text_of,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The segments of a segmented control as objects, in the order of the document.
pub(super) fn segments(graph: &mut Graph, control: &Element) -> Result<Vec<usize>, String> {
    let segments = elements(control).iter().enumerate();
    segments
        .map(|(index, element)| segment(graph, control, index, element))
        .collect()
}

fn elements(control: &Element) -> &[Element] {
    let segments = control.child("segments");
    segments.map_or(&[], |segments| &segments.children)
}

fn segment(
    graph: &mut Graph,
    control: &Element,
    index: usize,
    element: &Element,
) -> Result<usize, String> {
    refuse_others(element, &[], &["title", "image", "contentOffset"])?;
    // The control gives it a width. UIKit draws all of them 32 points high.
    let mut attributes = vec![
        ("UIBounds", rect(0.0, 0.0, 0.0, 32.0)),
        ("UICenter", point(0.0, 16.0)),
        ("UIDeepDrawRect", Value::Empty),
    ];
    if element.attribute("enabled") == Some("NO") {
        attributes.push(("UIUserInteractionDisabled", Value::Empty));
    }
    attributes.extend([
        ("UIAutoresizeSubviews", Value::Empty),
        ("UIViewSemanticContentAttribute", Value::Small(0)),
        ("UIViewLargeContentStoredProperties", Value::Nil),
    ]);
    let title = text_of(element, "title")?.ok_or_else(|| {
        format!(
            "a <segment> of {} has no title, which stops ibtool too. A segment with only an \
             image has an empty one",
            control.attribute("id").unwrap_or_default()
        )
    })?;
    let info = match super::image_of(graph, element, "image")? {
        Some(image) => image,
        None => graph.text(control, &format!("segmentTitles[{index}]"), &title)?,
    };
    attributes.push(("UISegmentInfo", at(info)));
    if let Some(width) = number_attribute(element, "width")?.filter(|width| *width != 0.0) {
        attributes.push(("UISegmentWidth", Value::Number(width as f32)));
    }
    if let Some(offset) = keyed(element, "size", "contentOffset") {
        let part = |name| Ok::<_, String>(number_attribute(offset, name)?.unwrap_or_default());
        let offset = (part("width")?, part("height")?);
        if offset != (0.0, 0.0) {
            attributes.push(("UISegmentContentOffset", point(offset.0, offset.1)));
        }
    }
    attributes.push(("UISegmentStyle", Value::Small(5)));
    // The place a segment had when it was added after the ones before it.
    let position = [None, Some(3)].get(index).copied().unwrap_or(Some(1));
    attributes.extend(position.map(|position| ("UISegmentPosition", Value::Small(position))));
    Ok(graph.add("UISegment", attributes))
}

/// The segment that is selected, if there is one.
fn selected(control: &Element) -> Result<Option<usize>, String> {
    let index = number_attribute(control, "selectedSegmentIndex")?;
    let index = index
        .filter(|index| *index >= 0.0)
        .map(|index| index as usize);
    Ok(index.filter(|index| *index < elements(control).len()))
}

/// The segments as the control draws them: the selected one is over the others.
pub(super) fn drawn(control: &Element, segments: &[usize]) -> Result<Vec<usize>, String> {
    let mut drawn = segments.to_vec();
    if let Some(selected) = selected(control)? {
        let selected = drawn.remove(selected);
        drawn.push(selected);
    }
    Ok(drawn)
}

pub(super) fn segmented_control(settings: &mut Settings) -> Result<(), String> {
    settings.flag(("momentary", "YES"), "UIMomentary", true);
    let segments = settings.segments;
    let segments = settings.graph.collection("NSMutableArray", segments);
    settings.push("UISegments", at(segments));
    settings.flag(
        ("apportionsSegmentWidthsByContent", "YES"),
        "UIUseProportionalWidthSegments",
        true,
    );
    let selected = selected(settings.element)?.map_or(-1, |index| index as i64);
    settings.push("UISelectedSegmentIndex", number(selected));
    settings.flag(("springLoaded", "YES"), "UISpringLoaded", true);
    settings.colour(
        "selectedSegmentTintColor",
        "UISegmentedControlSelectedSegmentTintColor",
    )?;
    Ok(())
}

/// Whether a date picker has the wheels of a system before iOS 14, which have one size.
pub(super) fn has_wheels(element: &Element) -> bool {
    element.name == "datePicker" && element.attribute("style") == Some("wheels")
}

/// Whether a date picker is only a small field with the date.
pub(super) fn is_compact(element: &Element) -> bool {
    element.name == "datePicker" && element.attribute("style") == Some("compact")
}

/// Whether a date picker is a timer that counts down.
pub(super) fn is_timer(element: &Element) -> bool {
    element.name == "datePicker" && element.attribute("datePickerMode") == Some("countDownTimer")
}

pub(super) fn date_picker(settings: &mut Settings) -> Result<(), String> {
    let style = settings.choice("style", &["automatic", "wheels", "compact", "inline"])?;
    settings.extend("UIPickerStyle", style);
    let mode = match settings.element.attribute("datePickerMode") {
        Some("time") => Some(0),
        Some("date") => Some(1),
        None | Some("dateAndTime") => None,
        Some("countDownTimer") => Some(3),
        Some(other) => return Err(format!("datePickerMode=\"{other}\" is not supported yet")),
    };
    settings.extend("UIDatePickerMode", mode.map(Value::Small));
    if let Some(locale) = keyed(settings.element, "locale", "locale") {
        let identifier = locale.attribute("localeIdentifier").unwrap_or_default();
        let identifier = settings.graph.string(identifier);
        let locale = vec![("NS.identifier", at(identifier))];
        let locale = settings.graph.add("NSLocale", locale);
        settings.push("UILocale", at(locale));
    }

    let minutes = number_attribute(settings.element, "minuteInterval")?;
    let minutes = minutes.unwrap_or_default() as i16;
    let is_timer = is_timer(settings.element);
    let is_fixed = settings.is("useCurrentDate", "NO");
    if is_timer {
        // The shortest time that it can count.
        if minutes != 0 {
            let duration = Value::Number(f32::from(minutes) * 60.0);
            settings.push("UICountDownDuration", duration);
        }
    } else {
        if is_fixed {
            let date = date(settings, "date")?.ok_or_else(|| {
                format!(
                    "the date picker {} does not use the current date, but it has no date",
                    id_of(settings.element).unwrap_or_default()
                )
            })?;
            settings.push("UIDate", at(date));
        }
        for (name, key) in [
            ("minimumDate", "UIMinimumDate"),
            ("maximumDate", "UIMaximumDate"),
        ] {
            let date = date(settings, name)?;
            settings.extend(key, date.map(at));
        }
    }
    // A new date picker goes by one minute. One that has only days has none.
    let minutes = if mode == Some(1) { 0 } else { minutes };
    if minutes != 1 {
        settings.push("UIMinuteInterval", number(minutes.into()));
    }
    if is_timer || is_fixed {
        settings.push("UIDatePickerUseCurrentDateDuringDecoding", Value::Flag);
    }
    Ok(())
}

fn date(settings: &mut Settings, name: &str) -> Result<Option<usize>, String> {
    let Some(date) = keyed(settings.element, "date", name) else {
        return Ok(None);
    };
    let time = number_attribute(date, "timeIntervalSinceReferenceDate")?.ok_or_else(|| {
        format!("the {name} of a date picker has no timeIntervalSinceReferenceDate")
    })?;
    let time = vec![("NS.time", Value::Double(time))];
    Ok(Some(settings.graph.add("NSDate", time)))
}

pub(super) fn picker_view(settings: &mut Settings) -> Result<(), String> {
    settings.push("UIAllowSelectingCells", Value::Empty);
    Ok(())
}

pub(super) fn color_well(settings: &mut Settings) -> Result<(), String> {
    if !settings.colour("selectedColor", "UIColorWellColor")? {
        settings.push("UIColorWellColor", Value::Nil);
    }
    let supports_alpha = match settings.is("supportsAlpha", "NO") {
        true => Value::Flag,
        false => Value::Empty,
    };
    settings.push("UIColorWellSupportsAlpha", supports_alpha);
    let title = text_of(settings.element, "title")?;
    let title = title.map_or(Value::Nil, |title| at(settings.graph.string(&title)));
    settings.push("UIColorWellTitle", title);
    Ok(())
}

pub(super) fn paste_control(settings: &mut Settings) -> Result<(), String> {
    let mode = settings.choice("displayMode", &["iconAndLabel", "iconOnly", "labelOnly"])?;
    let context = &settings.graph.context;
    let is_new_xib = context.is_xib() && !super::layout::is_old(context.minimum_os);
    let style = match settings.element.attribute("cornerStyle") {
        Some("fixed") => -1,
        Some("dynamic") => 0,
        Some("small") => 1,
        Some("medium") => 2,
        Some("large") => 3,
        Some("capsule") => 4,
        Some(other) => return Err(format!("cornerStyle=\"{other}\" is not supported yet")),
        // Except in a xib for iOS 17 or later, a control without any setting has the style
        // of a new one.
        None if !is_new_xib
            && mode.is_none()
            && settings.element.attribute("cornerRadius").is_none()
            && keyed(settings.element, "color", "baseBackgroundColor").is_none() =>
        {
            0
        }
        None => -2,
    };
    let configuration = vec![
        (
            "UIPasteControlConfigurationDisplayMode",
            mode.unwrap_or(Value::Small(0)),
        ),
        ("UIPasteControlConfigurationCornerStyle", number(style)),
        ("UIPasteControlConfigurationBaseBackgroundColor", Value::Nil),
        ("UIPasteControlConfigurationBaseForegroundColor", Value::Nil),
        ("UIPasteControlConfigurationImagePlacement", Value::Small(2)),
        (
            "UIPasteControlConfigurationCornerRadius",
            Value::Number(0.0),
        ),
    ];
    let class = "_UIImmutablePasteControlConfiguration";
    let configuration = settings.graph.add(class, configuration);
    settings.push("UIPasteControlConfiguration", at(configuration));
    settings.push("UIPasteControlTarget", Value::Nil);
    Ok(())
}

pub(super) fn refresh_control(settings: &mut Settings) -> Result<(), String> {
    settings.push("UIRefreshControlStyle", Value::Small(2));
    let is_own = keyed(settings.element, "color", "tintColor").is_some();
    let document = settings.graph.context.document.filter(|_| !is_own);
    let tint = colour_of(
        settings.graph,
        document.unwrap_or(settings.element),
        "tintColor",
    )?;
    if let Some(tint) = tint {
        settings.push("UITintColor", at(tint));
    }
    let title = attributed_text(settings.graph, settings.element, "attributedTitle")?;
    if let Some(title) = title {
        let title = title.refresh_object(settings.graph)?;
        settings.push("UIAttributedTitle", at(title));
    }
    Ok(())
}

/// Put the refresh control of a table view controller in its table, which has it in the nib.
/// One that the document already has there is refused, because `ibtool` leaves it out.
pub(super) fn place_refresh_controls(element: &mut Element) -> Result<(), String> {
    if refresh_control_of(element).is_some() {
        return Err(format!(
            "the <refreshControl> of the table {} is not supported yet. Only a table view \
             controller can have one",
            id_of(element)?
        ));
    }
    element
        .children
        .iter_mut()
        .try_for_each(place_refresh_controls)?;
    if element.name != "tableViewController" {
        return Ok(());
    }
    let is_refresh = |child: &Element| {
        child.name == "refreshControl" && child.attribute("key") == Some("refreshControl")
    };
    let is_table =
        |child: &Element| child.name == "tableView" && child.attribute("key") == Some("view");
    let control = element.children.iter().position(is_refresh);
    // The controller refuses one that has no table to go to.
    if let Some(control) = control.filter(|_| element.children.iter().any(is_table)) {
        let control = element.children.remove(control);
        put_last_in_collections(element, id_of(&control)?);
        let table = element.children.iter_mut().find(|child| is_table(child));
        table.expect("found above").children.push(control);
    }
    Ok(())
}

/// Put an object after the others in each outlet collection of the views in `element`.
fn put_last_in_collections(element: &mut Element, id: &str) {
    if element.name == "connections" {
        element.children.sort_by_key(|connection| {
            connection.name == "outletCollection" && connection.attribute("destination") == Some(id)
        });
    }
    for child in &mut element.children {
        put_last_in_collections(child, id);
    }
}

/// The refresh control of a table that [`place_refresh_controls`] has put there.
pub(super) fn refresh_control_of(table: &Element) -> Option<&Element> {
    keyed(table, "refreshControl", "refreshControl").filter(|_| table.name == "tableView")
}

/// What the nib of a control does not have, though the document says it.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    let has = |name: &str| element.attribute(name).is_some();
    let mut settings = Vec::new();
    match element.name.as_str() {
        "pasteControl" => {
            let colours = ["baseForegroundColor", "baseBackgroundColor"].into_iter();
            settings.extend(colours.filter(|name| keyed(element, "color", name).is_some()));
            settings.extend(has("cornerRadius").then_some("cornerRadius"));
        }
        // One that is off always has the same alpha.
        "segmentedControl" => {
            let is_off = element.attribute("enabled") == Some("NO");
            settings.extend((is_off && has("alpha")).then_some("alpha"));
            let has_both = |segment: &Element| {
                let title = text_of(segment, "title").ok().flatten();
                let has_image = segment.attribute("image").is_some()
                    || keyed(segment, "imageReference", "image").is_some();
                has_image && title.is_some_and(|title| !title.is_empty())
            };
            let titles = elements(element).iter().any(has_both);
            settings.extend(titles.then_some("the title of a segment with an image"));
        }
        // The nib has the shortest time that a timer can count.
        "datePicker" if is_timer(element) => {
            let number = |name| number_attribute(element, name).ok().flatten();
            let shortest = number("minuteInterval").unwrap_or_default() * 60.0;
            let duration =
                number("countDownDuration").filter(|duration| (duration - shortest).abs() >= 1.0);
            settings.extend(duration.map(|_| "countDownDuration"));
        }
        _ => {}
    }
    if !settings.is_empty() {
        warnings.push(format!(
            "left out, because a nib has no place for it: {} of the <{}> {}",
            settings.join(", "),
            element.name,
            element.attribute("id").unwrap_or_default()
        ));
    }
    for child in &element.children {
        left_out(child, warnings);
    }
}
