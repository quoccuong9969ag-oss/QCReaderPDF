//! Đọc và vẽ PDF bằng PDFium.
use anyhow::{Context, Result};
use image::RgbImage;
use pdfium_render::prelude::*;
use std::path::Path;

pub struct Pdf {
    pdfium: Pdfium,
}

impl Pdf {
    /// `thu_vien`: đường dẫn tới pdfium.dll hoặc libpdfium.so.
    pub fn mo(thu_vien: &Path) -> Result<Self> {
        let b = Pdfium::bind_to_library(thu_vien).with_context(|| format!("Không nạp được {}", thu_vien.display()))?;
        Ok(Self { pdfium: Pdfium::new(b) })
    }

    pub fn so_trang(&self, tep: &Path) -> Result<usize> {
        Ok(self.nap(tep)?.pages().len() as usize)
    }

    fn nap(&self, tep: &Path) -> Result<PdfDocument<'_>> {
        // Đọc bằng Rust để đường dẫn có dấu luôn mở được
        let d = std::fs::read(tep).with_context(|| format!("Không đọc được {}", tep.display()))?;
        self.pdfium.load_pdf_from_byte_vec(d, None).with_context(|| format!("Không mở được PDF {}", tep.display()))
    }

    pub fn ve_trang(&self, tep: &Path, trang: usize, dpi: f32) -> Result<RgbImage> {
        let tl = self.nap(tep)?;
        let p = tl.pages().get(trang as _)?;
        let anh = p.render_with_config(&PdfRenderConfig::new().scale_page_by_factor(dpi / 72.0))?;
        Ok(anh.as_image()?.to_rgb8())
    }
}
