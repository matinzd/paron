//! Views that are not of UIKit: web pages, maps, and scenes of SceneKit, SpriteKit, Metal and
//! OpenGL. Each class writes its settings itself, so each has names of its own for them. The old
//! web view of UIKit is here too.

use super::{
    Attributes, Graph, VIEW_PARTS, at, boolean, choice, input, number, number_attribute,
    refuse_others, text_of,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The class of a view that this file knows.
pub(super) fn class(name: &str) -> Option<&'static str> {
    Some(match name {
        "arscnView" => "ARSCNView",
        "arskView" => "ARSKView",
        "glkView" => "GLKView",
        "mapView" => "MKMapView",
        "mtkView" => "MTKView",
        "sceneKitView" => "SCNView",
        "skView" => "SKView",
        "webView" => "UIWebView",
        "wkWebView" => "WKWebView",
        _ => return None,
    })
}

/// Whether a view draws a scene of SpriteKit.
pub(super) fn is_sprite_kit(element: &Element) -> bool {
    ["skView", "arskView"].contains(&element.name.as_str())
}

/// Whether a view draws a scene of SceneKit.
pub(super) fn is_scene_kit(element: &Element) -> bool {
    ["sceneKitView", "arscnView"].contains(&element.name.as_str())
}

/// What a view of these has after what every view has.
pub(super) fn attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let keys: &[&str] = match element.name.as_str() {
        "wkWebView" => &["configuration", "customUserAgent"],
        "mapView" => &["preferredConfiguration"],
        "webView" => &["dataDetectorTypes"],
        _ => &[],
    };
    refuse_others(element, &VIEW_PARTS, keys)?;
    attributes.extend(match element.name.as_str() {
        "webView" => old_web_view(element),
        "wkWebView" => web_view(graph, element)?,
        "mapView" => map_view(graph, element)?,
        "mtkView" => metal_view(graph, element)?,
        "glkView" => gl_view(element)?,
        _ if is_scene_kit(element) => scene_kit_view(graph, element)?,
        _ => sprite_kit_view(graph, element)?,
    });
    Ok(())
}

/// A `UIWebView`, which iOS 12 replaced. A new one finds phone numbers.
fn old_web_view(element: &Element) -> Attributes {
    let mut attributes = vec![("UIDelegate", Value::Nil)];
    if element.flag("scalesPageToFit", false) {
        attributes.push(("UIScalesPageToFit", Value::Empty));
    }
    let detectors = input::detectors(element).unwrap_or(1);
    if detectors != 0 {
        attributes.push(("UIDataDetectorTypes", Value::Small(detectors)));
    }
    attributes
}

/// A setting that is on or off, and what it is in a new view.
fn flag(element: &Element, name: &str, stock: bool) -> Value {
    boolean(element.flag(name, stock))
}

/// A setting with a name for each value, and the first if the document does not have it.
fn named(element: &Element, name: &str, choices: &[&str]) -> Result<Value, String> {
    Ok(choice(element, name, choices)?.unwrap_or(Value::Small(0)))
}

fn whole(element: &Element, name: &str, stock: i64) -> Result<Value, String> {
    let value = number_attribute(element, name)?;
    Ok(number(value.map_or(stock, |value| value as i64)))
}

fn text(graph: &mut Graph, element: &Element, name: &str) -> Result<Value, String> {
    let text = text_of(element, name)?.unwrap_or_default();
    Ok(at(graph.string(&text)))
}

fn web_view(graph: &mut Graph, element: &Element) -> Result<Attributes, String> {
    let configuration = element.child("wkWebViewConfiguration").ok_or(
        "a <wkWebView> has no configuration, and `ibtool` does not compile it without one",
    )?;
    Ok(vec![
        (
            "configuration",
            at(web_configuration(graph, configuration)?),
        ),
        (
            "allowsBackForwardNavigationGestures",
            flag(element, "allowsBackForwardNavigationGestures", false),
        ),
        ("customUserAgent", text(graph, element, "customUserAgent")?),
        (
            "allowsLinkPreview",
            flag(element, "allowsLinkPreview", true),
        ),
        (
            "findInteractionEnabled",
            flag(element, "findInteractionEnabled", false),
        ),
    ])
}

/// The kinds of data in a page that become links, one bit for each.
const DETECTORS: [&str; 7] = [
    "phoneNumber",
    "link",
    "address",
    "calendarEvent",
    "trackingNumber",
    "flightNumber",
    "lookupSuggestion",
];

fn web_configuration(graph: &mut Graph, element: &Element) -> Result<usize, String> {
    let known = [
        "audiovisualMediaTypes",
        "dataDetectorTypes",
        "wkPreferences",
    ];
    refuse_others(element, &known, &["applicationNameForUserAgent"])?;
    let preferences = element.child("wkPreferences").ok_or(
        "the configuration of a <wkWebView> has no preferences, and `ibtool` does not compile \
         it without them",
    )?;
    let is = |set: &Element, name: &str| set.flag(name, false);
    let detectors = element.child("dataDetectorTypes").map_or(0x7f, |types| {
        let bits = DETECTORS.iter().enumerate();
        let bits = bits.filter(|(_, name)| is(types, name) || is(types, "all"));
        bits.map(|(bit, _)| 1 << bit).sum()
    });
    // The nib only has whether any of them does.
    let needs_action = element
        .child("audiovisualMediaTypes")
        .is_none_or(|types| ["all", "audio", "video"].iter().any(|kind| is(types, kind)));
    let preferences = vec![
        (
            "minimumFontSize",
            Value::Double(number_attribute(preferences, "minimumFontSize")?.unwrap_or(0.0)),
        ),
        (
            "javaScriptCanOpenWindowsAutomatically",
            flag(preferences, "javaScriptCanOpenWindowsAutomatically", false),
        ),
        (
            "javaScriptEnabled",
            flag(preferences, "javaScriptEnabled", true),
        ),
        ("textInteractionEnabled", Value::Empty),
        ("shouldPrintBackgrounds", Value::Flag),
    ];
    let pool = graph.add("WKProcessPool", vec![]);
    let preferences = graph.add("WKPreferences", preferences);
    let controller = graph.add("WKUserContentController", vec![]);
    let store = vec![("isDefaultDataStore", Value::Empty)];
    let store = graph.add("WKWebsiteDataStore", store);
    let attributes = vec![
        ("processPool", at(pool)),
        ("preferences", at(preferences)),
        ("userContentController", at(controller)),
        ("websiteDataStore", at(store)),
        (
            "suppressesIncrementalRendering",
            flag(element, "suppressesIncrementalRendering", false),
        ),
        (
            "applicationNameForUserAgent",
            text(graph, element, "applicationNameForUserAgent")?,
        ),
        (
            "allowsAirPlayForMediaPlayback",
            flag(element, "allowsAirPlayForMediaPlayback", true),
        ),
        ("drawsBackground", Value::Empty),
        ("dataDetectorTypes", number(detectors)),
        (
            "allowsInlineMediaPlayback",
            flag(element, "allowsInlineMediaPlayback", false),
        ),
        ("allowsInlineMediaPlaybackAfterFullscreen", Value::Flag),
        (
            "mediaTypesRequiringUserActionForPlayback",
            boolean(needs_action),
        ),
        (
            "selectionGranularity",
            named(element, "selectionGranularity", &["dynamic", "character"])?,
        ),
        (
            "allowsPictureInPictureMediaPlayback",
            flag(element, "allowsPictureInPictureMediaPlayback", true),
        ),
        (
            "ignoresViewportScaleLimits",
            flag(element, "ignoresViewportScaleLimits", false),
        ),
        ("dragLiftDelay", Value::Small(0)),
        ("textInteractionGesturesEnabled", Value::Empty),
        ("longPressActionsEnabled", Value::Empty),
        ("systemPreviewEnabled", Value::Flag),
        (
            "shouldDecidePolicyBeforeLoadingQuickLookPreview",
            Value::Empty,
        ),
        ("scrollToTextFragmentMarkingEnabled", Value::Empty),
        ("multiRepresentationHEICInsertionEnabled", Value::Flag),
        ("scrollToTextFragmentIndicatorEnabled", Value::Empty),
    ];
    Ok(graph.add("WKWebViewConfiguration", attributes))
}

/// The kinds of a map, in the order of `MKMapType`.
const MAPS: [&str; 6] = [
    "standard",
    "satellite",
    "hybrid",
    "satelliteFlyover",
    "hybridFlyover",
    "mutedStandard",
];

/// What a map shows, in the way of iOS 16 and later.
struct Map {
    class: &'static str,
    /// Its place in [`MAPS`].
    kind: u8,
    is_realistic: bool,
    is_muted: bool,
    shows_traffic: bool,
}

impl Map {
    /// A map from before iOS 16 has only a type, which gives the rest.
    fn of(view: &Element) -> Result<Map, String> {
        let configuration = view
            .children
            .iter()
            .find(|child| child.is_for("preferredConfiguration"));
        let Some(map) = configuration else {
            let kind = MAPS
                .iter()
                .position(|kind| *kind == view.attribute("mapType").unwrap_or("standard"));
            let kind = kind.ok_or("this type of a <mapView> is not supported yet")? as u8;
            return Ok(Map {
                class: match kind {
                    1 | 3 => "MKImageryMapConfiguration",
                    2 | 4 => "MKHybridMapConfiguration",
                    _ => "MKStandardMapConfiguration",
                },
                kind,
                is_realistic: [3, 4].contains(&kind),
                is_muted: kind == 5,
                shows_traffic: view.flag("showsTraffic", false),
            });
        };
        refuse_others(map, &[], &[])?;
        let is_realistic = choice(map, "elevationStyle", &["flat", "realistic"])?.is_some();
        let shows_traffic = map.flag("showsTraffic", false);
        let (class, kind, is_muted) = match map.name.as_str() {
            "standardMapConfiguration" => {
                let is_muted = choice(map, "emphasisStyle", &["default", "muted"])?.is_some();
                let kind = if is_muted { 5 } else { 0 };
                ("MKStandardMapConfiguration", kind, is_muted)
            }
            "hybridMapConfiguration" => {
                let kind = if is_realistic { 4 } else { 2 };
                ("MKHybridMapConfiguration", kind, false)
            }
            "imageryMapConfiguration" => {
                let kind = if is_realistic { 3 } else { 1 };
                ("MKImageryMapConfiguration", kind, false)
            }
            other => return Err(format!("a <{other}> of a <mapView> is not supported yet")),
        };
        Ok(Map {
            class,
            kind,
            is_realistic,
            is_muted,
            shows_traffic: shows_traffic && map.name != "imageryMapConfiguration",
        })
    }
}

fn map_view(graph: &mut Graph, element: &Element) -> Result<Attributes, String> {
    let map = Map::of(element)?;
    let is_picture = map.class == "MKImageryMapConfiguration";
    let mut configuration = vec![
        (
            "MKMapConfigurationElevationStyle",
            Value::Small(map.is_realistic.into()),
        ),
        (
            "MKMapConfigurationShowsTraffic",
            boolean(map.shows_traffic && !is_picture),
        ),
        ("MKMapConfigurationShowsHiking", Value::Flag),
        ("MKMapConfigurationShowsTopographicFeatures", Value::Flag),
        ("MKMapConfigurationPointOfInterestFilter", Value::Nil),
    ];
    if map.class == "MKStandardMapConfiguration" {
        let emphasis = Value::Small(map.is_muted.into());
        configuration.push(("MKStandardMapConfigurationEmphasisStyle", emphasis));
    }
    let on = |name| flag(element, name, true);
    let off = |name| flag(element, name, false);
    let pitch_button = match element.attribute("pitchButtonVisibility") {
        None | Some("hidden") => 1,
        Some("adaptive") => 0,
        Some("visible") => 2,
        Some(other) => {
            return Err(format!(
                "pitchButtonVisibility=\"{other}\" is not supported yet"
            ));
        }
    };
    Ok(vec![
        ("MKDelegate", Value::Nil),
        ("MKMapType", Value::Small(map.kind)),
        ("MKZoomEnabled", on("zoomEnabled")),
        ("MKScrollEnabled", on("scrollEnabled")),
        ("MKShowsUserLocation", off("showsUserLocation")),
        ("MKPitchEnabled", on("pitchEnabled")),
        ("MKRotateEnabled", on("rotateEnabled")),
        ("MKShowsBuildings", Value::Empty),
        ("MKShowsTraffic", boolean(map.shows_traffic)),
        ("MKShowsCompass", on("showsCompass")),
        ("MKShowsScaleKey", off("showsScale")),
        ("MKShowsPointsOfInterest", on("showsPointsOfInterest")),
        ("MKPointOfInterestFilter", Value::Nil),
        (
            "MKPreferredConfiguration",
            at(graph.add(map.class, configuration)),
        ),
        ("MKPitchButtonVisibility", Value::Small(pitch_button)),
        ("MKShowsUserTrackingButton", off("showsUserTrackingButton")),
    ])
}

/// The number that Metal gives a format of pixels.
fn pixel_format(element: &Element, name: &str, known: &[(&str, i64)]) -> Result<i64, String> {
    let Some(format) = element.attribute(name) else {
        return Ok(known[0].1);
    };
    known
        .iter()
        .find(|(known, _)| *known == format)
        .map(|(_, number)| *number)
        .ok_or_else(|| format!("{name}=\"{format}\" is not supported yet"))
}

fn metal_view(graph: &mut Graph, element: &Element) -> Result<Attributes, String> {
    let colour = pixel_format(
        element,
        "colorPixelFormat",
        &[
            ("BGRA8Unorm", 80),
            ("BGRA8Unorm_sRGB", 81),
            ("BGRA10_XR", 552),
            ("BGRA10_XR_sRGB", 553),
            ("BGR10_XR", 554),
            ("BGR10_XR_sRGB", 555),
        ],
    )?;
    let depth = pixel_format(
        element,
        "depthStencilPixelFormat",
        &[
            ("Depth32Float", 252),
            ("Invalid", 0),
            ("Stencil8", 253),
            ("Depth32Float_Stencil8", 260),
        ],
    )?;
    let off = |name| flag(element, name, false);
    let on = |name| flag(element, name, true);
    let clear = super::colour_parts(graph, element, "clearColor")?.unwrap_or_default();
    let clear = clear.map(f64::to_le_bytes).concat();
    let clear = graph.add("NSData", vec![("NS.bytes", Value::Bytes(clear))]);
    let clear_stencil = number_attribute(element, "clearStencil")?.unwrap_or(0.0);
    let clear_depth = number_attribute(element, "clearDepth")?.unwrap_or(1.0);
    Ok(vec![
        ("MTKViewNumberColorPixelFormatsCoderKey", Value::Small(1)),
        (
            "MTKViewColorPixelFormatArrayCoderKey",
            Value::Bytes(colour.to_le_bytes().to_vec()),
        ),
        ("MTKViewDrawableAttachmentIndexCoderKey", Value::Small(0)),
        ("MTKViewColorPixelFormatCoderKey", number(colour)),
        ("MTKViewDepthStencilPixelFormatCoderKey", number(depth)),
        (
            "MTKViewSampleCountCoderKey",
            whole(element, "sampleCount", 1)?,
        ),
        ("MTKViewClearColorCoderKey", at(clear)),
        (
            "MTKViewClearDepthCoderKey",
            Value::Number(clear_depth as f32),
        ),
        (
            "MTKViewClearStencilCoderKey",
            number(i64::from(clear_stencil as i64 as u32)),
        ),
        (
            "MTKViewPreferredFramesPerSecondCoderKey",
            whole(element, "preferredFramesPerSecond", 60)?,
        ),
        (
            "MTKViewEnableSetNeedsDisplayCoderKey",
            off("enableSetNeedsDisplay"),
        ),
        ("MTKViewPausedCoderKey", off("paused")),
        ("MTKViewFramebufferOnlyCoderKey", Value::Empty),
        ("MTKViewPresentsWithTransactionCoderKey", Value::Flag),
        (
            "MTKViewAutoResizeDrawableCoderKey",
            on("autoResizeDrawable"),
        ),
    ])
}

fn gl_view(element: &Element) -> Result<Attributes, String> {
    let formats = ["RGBA8888", "RGB565", "SRGBA8888"];
    Ok(vec![
        (
            "GLKViewDrawableColorFormatCoderKey",
            named(element, "drawableColorFormat", &formats)?,
        ),
        (
            "GLKViewDrawableDepthFormatCoderKey",
            named(element, "drawableDepthFormat", &["none", "16", "24"])?,
        ),
        (
            "GLKViewDrawableStencilFormatCoderKey",
            named(element, "drawableStencilFormat", &["none", "8"])?,
        ),
        (
            "GLKViewDrawableMultisampleCoderKey",
            named(element, "drawableMultisample", &["none", "4X"])?,
        ),
        (
            "GLKViewEnableSetNeedsDisplayCoderKey",
            flag(element, "enableSetNeedsDisplay", true),
        ),
    ])
}

/// `ibtool` reads only a number here, and takes a name for 0, which is Metal.
fn rendering_api(element: &Element) -> i64 {
    let api = element.attribute("preferredRenderingAPI");
    api.and_then(|api| api.parse().ok()).unwrap_or(0)
}

fn scene_kit_view(graph: &mut Graph, element: &Element) -> Result<Attributes, String> {
    let off = |name| flag(element, name, false);
    let background = super::colour_of(graph, element, "backgroundColor")?;
    let scene = element.attribute("sceneName");
    let scene = scene.map(|scene| at(graph.string(scene)));
    Ok(vec![
        ("loops", flag(element, "loops", true)),
        ("playing", off("playing")),
        (
            "autoenablesDefaultLighting",
            off("autoenablesDefaultLighting"),
        ),
        ("jitteringEnabled", off("jitteringEnabled")),
        ("temporalAntialiasingEnabled", Value::Flag),
        ("allowsCameraControl", off("allowsCameraControl")),
        ("backgroundColor", background.map_or(Value::Nil, at)),
        ("ibSceneName", scene.unwrap_or(Value::Nil)),
        ("ibWantsMultisampling", off("wantsMultisampling")),
        ("ibPreferredRenderingAPI", number(rendering_api(element))),
    ])
}

fn sprite_kit_view(graph: &mut Graph, element: &Element) -> Result<Attributes, String> {
    let (x, y, width, height) = graph.context.frame_of(element);
    let scene = element.attribute("sceneName").map(|scene| {
        let key = graph.string("_ib_SceneName");
        [key, graph.string(scene)]
    });
    // Each view has its own, empty or not.
    let info = super::inlined(scene.as_ref().map_or(&[], |entry| &entry[..]));
    let info = graph.push("NSMutableDictionary", info, false);
    Ok(vec![
        ("_version", Value::Small(1)),
        ("_frame", super::rect(x, y, width, height)),
        ("_info", at(info)),
        ("_scene", Value::Nil),
        (
            "_preferredFramesPerSecond",
            whole(element, "preferredFramesPerSecond", 60)?,
        ),
        ("_paused", flag(element, "paused", false)),
        ("_asynchronous", flag(element, "asynchronous", true)),
        (
            "_allowsTransparency",
            flag(element, "allowsTransparency", false),
        ),
        (
            "_ignoresSiblingOrder",
            flag(element, "ignoresSiblingOrder", false),
        ),
        (
            "_shouldCullNonVisibleNodes",
            flag(element, "shouldCullNonVisibleNodes", true),
        ),
    ])
}

/// Name the settings under `element` that `ibtool` leaves out.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    let is = |name: &str| element.flag(name, false);
    // Each with the value that is the same as none.
    let flags: &[(&str, bool)] = match element.name.as_str() {
        "mtkView" => &[
            ("framebufferOnly", true),
            ("presentsWithTransaction", false),
        ],
        "mapView" => &[("showsBuildings", true)],
        "webView" => &[
            ("allowsInlineMediaPlayback", false),
            ("keyboardDisplayRequiresUserAction", true),
            ("mediaPlaybackAllowsAirPlay", true),
            ("mediaPlaybackRequiresUserAction", true),
            ("suppressesIncrementalRendering", false),
        ],
        "wkWebViewConfiguration" => &[("supportIncrementalRendering", true)],
        "imageryMapConfiguration" => &[("showsTraffic", false)],
        _ => &[],
    };
    let others: &[(&str, &str)] = match element.name.as_str() {
        "mtkView" => &[("drawableAttachmentIndex", "0")],
        "webView" => &[
            ("gapBetweenPages", "0.0"),
            ("pageLength", "0.0"),
            ("paginationBreakingMode", "page"),
            ("paginationMode", "unpaginated"),
        ],
        _ => &[],
    };
    let flags = flags
        .iter()
        .filter(|(name, stock)| element.flag(name, *stock) != *stock);
    let others = others.iter().filter(|(name, stock)| {
        let value = element.attribute(name);
        value.is_some_and(|value| value != *stock)
    });
    let mut lost: Vec<&str> = flags.map(|(name, _)| *name).collect();
    lost.extend(others.map(|(name, _)| *name));
    lost.sort_unstable();
    if !lost.is_empty() {
        let id = element.attribute("id").map(|id| format!(" {id}"));
        warnings.push(format!(
            "left out, because a nib has no place for it: {} of a <{}>{}",
            lost.join(", "),
            element.name,
            id.unwrap_or_default()
        ));
    }
    if element.name == "webView" {
        warnings.push(format!(
            "the <webView> {} is a UIWebView, which is deprecated since iOS 12.0: use WKWebView",
            element.attribute("id").unwrap_or_default()
        ));
    }
    if element.name == "audiovisualMediaTypes" && is("audio") != is("video") && !is("all") {
        warnings.push(
            "a web view that waits for the user to play only sound or only video waits for both"
                .to_string(),
        );
    }
    if let Some(api) = element.attribute("preferredRenderingAPI")
        && api != "metal"
        && rendering_api(element) == 0
        && api != "0"
    {
        warnings.push(format!(
            "the scene of a <{}> is drawn with Metal, not with {api}: a nib has no place for that name",
            element.name
        ));
    }
    for child in &element.children {
        left_out(child, warnings);
    }
}
