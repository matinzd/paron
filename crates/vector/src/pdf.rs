//! Drawing the first page of a PDF with `hayro`.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use hayro::hayro_interpret::{InterpreterSettings, InterpreterWarning};
use hayro::hayro_syntax::page::Rotation;
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::TRANSPARENT;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, hayro_syntax};

use crate::{Bitmap, Canvas};

pub struct Pdf {
    document: hayro_syntax::Pdf,
    warnings: Arc<Mutex<BTreeSet<&'static str>>>,
}

impl fmt::Debug for Pdf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pdf")
            .field("warnings", &self.warnings)
            .finish_non_exhaustive()
    }
}

impl Pdf {
    pub fn read(bytes: Vec<u8>) -> Result<Self, String> {
        let document = hayro_syntax::Pdf::new(bytes).map_err(|error| error.to_string())?;
        let mut warnings = BTreeSet::new();
        match document.pages().len() {
            0 => return Err("the PDF has no page".to_string()),
            1 => {}
            _ => {
                warnings.insert("only its first page is used");
            }
        }
        Ok(Self {
            document,
            warnings: Arc::new(Mutex::new(warnings)),
        })
    }

    /// The size of its page in points, also when a part of it is cut off.
    pub fn page_size(&self) -> (f64, f64) {
        let area = self.document.pages()[0].media_box();
        (area.width(), area.height())
    }

    pub fn is_turned(&self) -> bool {
        !matches!(self.document.pages()[0].rotation(), Rotation::None)
    }

    pub fn warnings(&self) -> Vec<&'static str> {
        let warnings = self.warnings.lock();
        let warnings = warnings.unwrap_or_else(PoisonError::into_inner);
        warnings.iter().copied().collect()
    }

    /// The settings that note what is missing.
    fn settings(&self) -> InterpreterSettings {
        let note = |warnings: &Mutex<BTreeSet<_>>, warning| {
            let mut warnings = warnings.lock().unwrap_or_else(PoisonError::into_inner);
            warnings.insert(warning);
        };
        let (fonts, others) = (Arc::clone(&self.warnings), Arc::clone(&self.warnings));
        InterpreterSettings {
            font_resolver: Arc::new(move |_| {
                note(&fonts, "text in a font that is not in the PDF is not drawn");
                None
            }),
            warning_sink: Arc::new(move |warning| {
                if matches!(warning, InterpreterWarning::ImageDecodeFailure) {
                    note(&others, "an image in the PDF is damaged and not drawn");
                }
            }),
            ..InterpreterSettings::default()
        }
    }

    pub fn draw(&self, scale: u16) -> Result<Bitmap, String> {
        let page = &self.document.pages()[0];
        // `actool` does not look at the rotation or the unit of the page.
        let area = page.intersected_crop_box();
        let pixels = |points: f64| (points * f64::from(scale)).round();
        let canvas = Canvas::new(pixels(area.width()), pixels(area.height()))?;
        let (width, height) = (canvas.drawn_width() as u16, canvas.drawn_height() as u16);
        let scale = f64::from(scale) * f64::from(canvas.detail);
        // From the bottom left corner of the page, up.
        let bottom = f64::from(height) + area.y0 * scale;
        let transform = Affine::new([scale, 0.0, 0.0, -scale, -area.x0 * scale, bottom]);
        let mut context = RenderContext::new(width, height);
        hayro::render_into(
            page,
            &RenderCache::new(),
            &self.settings(),
            &RenderSettings {
                hinting: false,
                ..RenderSettings::default()
            },
            &mut context,
            transform,
        );
        context.flush();
        let mut drawn = Pixmap::new(width, height);
        context.render_with(
            &mut drawn,
            &mut Resources::default(),
            RasterizerSettings {
                target_init: TargetInit::Clear(TRANSPARENT),
                ..RasterizerSettings::default()
            },
        );
        Ok(canvas.bitmap(drawn.data_as_u8_slice()))
    }
}
