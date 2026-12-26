//! The content configuration of a table cell, which Interface Builder calls "Automatic": two
//! texts in one of the styles of `UIListContentConfiguration`.

use super::{
    Frame, Graph, at, clear, directional_margins, font, keyed, label_colour, named_colour, number,
    number_attribute, point, rect, text_of, text_style, truth,
};
use crate::formats::xml::Element;
use crate::ib::colour;
use crate::ib::nib::Value;

/// The element that has the texts and the style.
const ELEMENT: &str = "listContentConfiguration";

/// The property of the cell that it is for.
pub(super) const KEY: &str = "contentConfiguration";

/// The attributes that change something. `ibtool` ignores the others, such as an image.
const ATTRIBUTES: [&str; 8] = [
    "key",
    "style",
    "text",
    "secondaryText",
    "prefersSideBySideTextAndSecondaryText",
    "imageToTextPadding",
    "textToSecondaryTextHorizontalPadding",
    "textToSecondaryTextVerticalPadding",
];

const BODY: &str = "UICTFontTextStyleBody";

/// The styles, in the order of the numbers that a nib has for them.
const STYLES: [&str; 12] = [
    "cell",
    "subtitleCell",
    "valueCell",
    "plainHeader",
    "plainFooter",
    "groupedHeader",
    "groupedFooter",
    "sidebarCell",
    "sidebarSubtitleCell",
    "sidebarHeader",
    "accompaniedSidebarCell",
    "accompaniedSidebarSubtitleCell",
];

/// What a style decides. It is the place of the style in [`STYLES`].
struct Style(u8);

impl Style {
    fn of(configuration: &Element) -> Result<Style, String> {
        let name = configuration.attribute("style").unwrap_or("cell");
        let number = STYLES.iter().position(|style| *style == name);
        number
            .map(|number| Style(number as u8))
            .ok_or_else(|| format!("the style '{name}' of a <{ELEMENT}> is not supported yet"))
    }

    fn name(&self) -> &'static str {
        STYLES[usize::from(self.0)]
    }

    /// The space around the texts: top, leading, bottom, trailing.
    fn margins(&self) -> [f64; 4] {
        match self.name() {
            "cell" | "valueCell" => [11.0, 16.0, 11.0, 8.0],
            "subtitleCell" => [4.0, 16.0, 4.0, 8.0],
            "groupedHeader" => [17.0, 8.0, 6.0, 8.0],
            "groupedFooter" => [6.0, 8.0, 12.0, 8.0],
            "sidebarCell" | "sidebarHeader" | "accompaniedSidebarCell" => [11.0, 8.0, 11.0, 8.0],
            _ => [4.0, 8.0, 4.0, 8.0],
        }
    }

    fn is_header_or_footer(&self) -> bool {
        (3..=6).contains(&self.0)
    }

    fn is_sidebar(&self) -> bool {
        self.0 >= 7
    }

    fn has_grey_text(&self) -> bool {
        self.is_header_or_footer() || self.name() == "sidebarHeader"
    }

    fn has_grey_second_text(&self) -> bool {
        self.0 >= 2
    }
}

/// The configuration of a cell that has one.
pub(super) fn of(cell: &Element) -> Option<&Element> {
    keyed(cell, ELEMENT, KEY).filter(|_| cell.name == "tableViewCell")
}

/// Leave out what `ibtool` leaves out: the configuration of a cell that the program asks for,
/// and the content view of a cell with a configuration.
pub(super) fn settle(element: &mut Element) -> Result<(), String> {
    let is_kept = element.name == "tableViewCell";
    element
        .children
        .retain(|child| child.name != ELEMENT || is_kept);
    if element.name == "prototypes" {
        for cell in &mut element.children {
            cell.children.retain(|child| child.name != ELEMENT);
        }
    }
    if of(element).is_some() {
        if let Some(content) = element.child("tableViewCellContentView") {
            check_content(content)?;
        }
        element
            .children
            .retain(|child| child.name != "tableViewCellContentView");
    }
    element.children.iter_mut().try_for_each(settle)
}

/// Refuse what the app would miss of a content view that is not in the nib. `ibtool` keeps
/// these parts, but not the views that they belong to.
fn check_content(element: &Element) -> Result<(), String> {
    for child in &element.children {
        if ["connections", "accessibility"].contains(&child.name.as_str()) {
            return Err(format!(
                "the <{}> of the <{}> {} is not supported yet, because the content configuration \
                 of the cell replaces its content view",
                child.name,
                element.name,
                element.attribute("id").unwrap_or_default()
            ));
        }
        check_content(child)?;
    }
    Ok(())
}

/// Say what [`settle`] leaves out.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    for child in &element.children {
        let is_lost = child.child(ELEMENT).is_some()
            && (child.name != "tableViewCell" || element.name == "prototypes");
        let id = child.attribute("id").unwrap_or_default();
        if is_lost {
            warnings.push(format!(
                "left out, because only a table cell that is not a prototype can have it: the \
                 content configuration of the <{}> {id}",
                child.name
            ));
        } else if let Some(configuration) = of(child) {
            let attributes = configuration.attributes.keys().map(String::as_str);
            let children = configuration.children.iter();
            let children = children.filter(|part| part.name != "string");
            let ignored: Vec<_> = attributes
                .filter(|name| !ATTRIBUTES.contains(name))
                .chain(children.map(|part| part.name.as_str()))
                .collect();
            if !ignored.is_empty() {
                warnings.push(format!(
                    "left out, because `ibtool` ignores it too: {} of the content configuration \
                     of the cell {id}",
                    ignored.join(", ")
                ));
            }
            let content = child.child("tableViewCellContentView");
            let parts = content.into_iter().flat_map(|content| &content.children);
            let parts: Vec<_> = parts
                .filter(|part| !["rect", "autoresizingMask"].contains(&part.name.as_str()))
                .map(|part| format!("<{}>", part.name))
                .collect();
            if !parts.is_empty() {
                warnings.push(format!(
                    "left out, because the cell {id} has a content configuration: {} of its \
                     content view",
                    parts.join(", ")
                ));
            }
        }
        left_out(child, warnings);
    }
}

/// Where the line under a cell starts.
pub(super) fn separator_start(cell: &Element, configuration: &Element) -> Result<f64, String> {
    let [_, leading, ..] = Style::of(configuration)?.margins();
    let own = directional_margins(cell).map(|margins| number_attribute(margins, "leading"));
    let own = own.transpose()?.flatten().unwrap_or(0.0);
    Ok(leading.max(own))
}

/// The view that shows the texts of a cell. It is there in place of the content view.
pub(super) fn view(
    graph: &mut Graph,
    cell: &Element,
    configuration: &Element,
    (_, _, width, height): Frame,
) -> Result<usize, String> {
    let style = Style::of(configuration)?;
    let [top, leading, bottom, trailing] = style.margins();
    let image = image_properties(graph)?;
    let text = |graph: &mut Graph, name: &str| {
        let text = text_of(configuration, name)?;
        let text = text.map(|text| graph.text(cell, &format!("{KEY}.{name}"), &text));
        text.transpose()
    };
    let first = text(graph, "text")?;
    let font = text_style_font(graph, BODY)?;
    let first = text_properties(graph, &style, first, font, false);
    let second = text(graph, "secondaryText")?;
    let font = match style.has_grey_second_text() {
        // `ibtool` has the same font twice for this one.
        true if style.name() != "sidebarHeader" => font,
        true => text_style_font(graph, BODY)?,
        false => text_style_font(graph, "UICTFontTextStyleCaption1")?,
    };
    let second = text_properties(graph, &style, second, font, true);
    let margins = graph.string(&format!("{{{top}, {leading}, {bottom}, {trailing}}}"));
    let padding = |name: &str| -> Result<Value, String> {
        let padding = number_attribute(configuration, name)?;
        Ok(Value::Double(padding.unwrap_or(0.0)))
    };
    let side_by_side = "prefersSideBySideTextAndSecondaryText";
    let is_side_by_side = configuration.attribute(side_by_side) == Some("YES");
    let style_number = || Value::Small(style.0);
    let configured = graph.add(
        "UIListContentConfiguration",
        vec![
            ("imageProperties", at(image)),
            ("textProperties", at(first)),
            ("secondaryTextProperties", at(second)),
            ("axesPreservingSuperviewLayoutMargins", Value::Small(1)),
            (
                "hasCustomized-axesPreservingSuperviewLayoutMargins",
                Value::Flag,
            ),
            ("directionalLayoutMargins", at(margins)),
            ("hasCustomized-directionalLayoutMargins", Value::Flag),
            (side_by_side, truth(is_side_by_side)),
            (
                "hasCustomized-prefersSideBySideTextAndSecondaryText",
                Value::Empty,
            ),
            ("imageToTextPadding", padding("imageToTextPadding")?),
            ("hasCustomized-imageToTextPadding", Value::Empty),
            (
                "textToSecondaryTextHorizontalPadding",
                padding("textToSecondaryTextHorizontalPadding")?,
            ),
            (
                "hasCustomized-textToSecondaryTextHorizontalPadding",
                Value::Empty,
            ),
            (
                "textToSecondaryTextVerticalPadding",
                padding("textToSecondaryTextVerticalPadding")?,
            ),
            (
                "hasCustomized-textToSecondaryTextVerticalPadding",
                Value::Empty,
            ),
            ("enforcesMinimumHeight", truth(!style.is_header_or_footer())),
            ("hasCustomized-enforcesMinimumHeight", Value::Flag),
            ("alpha", Value::Double(1.0)),
            ("defaultStyle", style_number()),
            ("defaultStyle_v2", style_number()),
            ("isSidebarStyle", truth(style.is_sidebar())),
        ],
    );
    let attributes = vec![
        ("UIBounds", rect(0.0, 0.0, width, height)),
        ("UICenter", point(width / 2.0, height / 2.0)),
        ("UIDeepDrawRect", Value::Empty),
        ("UIOpaque", Value::Empty),
        ("UIAutoresizeSubviews", Value::Empty),
        ("UIViewLayoutMargins", rect(top, leading, bottom, trailing)),
        ("UIViewPreservesSuperviewMargins", Value::Empty),
        // The leading and the trailing edge.
        ("UIViewPreservesSpecificSuperviewMargins", Value::Small(10)),
        ("UIViewLayoutMarginsAreDirectional", Value::Empty),
        ("UIViewSemanticContentAttribute", Value::Small(0)),
        ("UIViewLargeContentStoredProperties", Value::Nil),
        ("configuration", at(configured)),
    ];
    Ok(graph.push("UIListContentView", attributes, false))
}

/// The look of an image. Interface Builder has no setting for one.
fn image_properties(graph: &mut Graph) -> Result<usize, String> {
    let body = graph.string(BODY);
    let symbol = vec![
        ("UISymbolScale", Value::Small(3)),
        ("UITextStyle", at(body)),
    ];
    let symbol = graph.add("UIImageSymbolConfiguration", symbol);
    let stroke = clear(graph);
    let zero = || Value::Small(0);
    Ok(graph.add(
        "UIListContentImageProperties",
        vec![
            ("image", Value::Nil),
            ("preferredSymbolConfiguration", at(symbol)),
            ("hasCustomized-preferredSymbolConfiguration", Value::Flag),
            ("tintColor", Value::Nil),
            ("hasCustomized-tintColor", Value::Flag),
            ("tintColorTransformerIdentifier", zero()),
            ("hasCustomized-tintColorTransformerIdentifier", Value::Flag),
            ("cornerRadius", Value::Double(0.0)),
            ("hasCustomized-cornerRadius", Value::Flag),
            ("reservedLayoutSize", point(0.0, 0.0)),
            ("hasCustomized-reservedLayoutSize", Value::Flag),
            ("maximumSize", point(0.0, 0.0)),
            ("hasCustomized-maximumSize", Value::Flag),
            ("accessibilityIgnoresInvertColors", Value::Flag),
            (
                "hasCustomized-accessibilityIgnoresInvertColors",
                Value::Flag,
            ),
            ("strokeColor", at(stroke)),
            ("hasCustomized-strokeColor", Value::Flag),
            ("strokeColorTransformerIdentifier", zero()),
            (
                "hasCustomized-strokeColorTransformerIdentifier",
                Value::Flag,
            ),
            ("strokeWidth", Value::Double(0.0)),
            ("hasCustomized-strokeWidth", Value::Flag),
        ],
    ))
}

/// One of the two texts with its look, which only the style decides.
fn text_properties(
    graph: &mut Graph,
    style: &Style,
    text: Option<usize>,
    font: usize,
    is_second: bool,
) -> usize {
    let is_grey = match is_second {
        true => style.has_grey_second_text(),
        false => style.has_grey_text(),
    };
    let colour = match colour::system("secondaryLabelColor").filter(|_| is_grey) {
        Some(grey) => named_colour(graph, "secondaryLabelColor", grey.components, grey.alpha),
        None => label_colour(graph),
    };
    let is_sidebar = style.is_sidebar();
    let zero = || Value::Small(0);
    graph.add(
        "UIListContentTextProperties",
        vec![
            ("text", text.map_or(Value::Nil, at)),
            ("font", at(font)),
            ("hasCustomized-font", Value::Flag),
            ("color", at(colour)),
            ("hasCustomized-color", Value::Flag),
            ("colorTransformerIdentifier", zero()),
            ("hasCustomized-colorTransformerIdentifier", Value::Flag),
            ("alignment", zero()),
            ("hasCustomized-alignment", Value::Flag),
            ("lineBreakMode", Value::Small(4)),
            ("hasCustomized-lineBreakMode", Value::Flag),
            ("attributedText", Value::Nil),
            ("numberOfLines", Value::Small(is_sidebar.into())),
            ("hasCustomized-numberOfLines", Value::Flag),
            ("adjustsFontSizeToFitWidth", truth(is_sidebar)),
            ("hasCustomized-adjustsFontSizeToFitWidth", Value::Flag),
            (
                "minimumScaleFactor",
                Value::Double(if is_sidebar { 0.9 } else { 0.0 }),
            ),
            ("hasCustomized-minimumScaleFactor", Value::Flag),
            ("allowsDefaultTighteningForTruncation", truth(is_sidebar)),
            (
                "hasCustomized-allowsDefaultTighteningForTruncation",
                Value::Flag,
            ),
            ("adjustsFontForContentSizeCategory", Value::Empty),
            (
                "hasCustomized-adjustsFontForContentSizeCategory",
                Value::Flag,
            ),
            (
                "showsExpansionTextWhenTruncated",
                truth(!style.is_header_or_footer()),
            ),
            ("hasCustomized-showsExpansionTextWhenTruncated", Value::Flag),
            (
                "transform",
                Value::Small((style.name() == "groupedHeader" && !is_second).into()),
            ),
            ("hasCustomized-transform", Value::Flag),
            ("marqueeWhenAncestorFocused", Value::Flag),
            ("hasCustomized-marqueeWhenAncestorFocused", Value::Flag),
        ],
    )
}

/// The font of a text style at its usual size. Another view has only the name of the style.
/// No two configurations share one.
fn text_style_font(graph: &mut Graph, name: &str) -> Result<usize, String> {
    let (style, size, smallest) = text_style(name)?;
    let entries = [
        graph.string("NSCTFontSizeCategoryAttribute"),
        graph.add("NSNumber", vec![("NS.intval", Value::Small(3))]),
        graph.string("NSCTFontUIUsageAttribute"),
        graph.string(style),
        graph.string("NSFontSizeAttribute"),
        graph.add("NSNumber", vec![("NS.dblval", Value::Double(size))]),
    ];
    let entries = graph.collection("NSDictionary", &entries);
    let descriptor = graph.push(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(entries)),
            ("UIFontDescriptorOptions", number(0x8000_8404)),
        ],
        false,
    );
    let first = ("UIFontDescriptor", at(descriptor));
    Ok(font(graph, ".SFUI-Regular", first, size, smallest, 0))
}
