//! Minimal PDF writer for page exports.
//!
//! Every PDF page carries one JPEG image XObject (`/DCTDecode`), so the
//! encoder runs once per page and the PDF itself stays small. PDF media boxes
//! are limited to 14400 units (200 in) per side, so taller pages are split
//! into several PDF pages at that boundary.

use crate::exporter::{self, ExportOptions, ExportResult};
use crate::render::{render_items, FontCache};
use crate::util;
use rayon::prelude::*;
use serde_json::Value;
use std::path::Path;

/// PDF spec limit for a media box side, in points (1/72 inch).
pub const MAX_PDF_UNITS: u32 = 14_400;

struct PdfImage {
    width: u32,
    height: u32,
    jpeg: Vec<u8>,
}

/// One PDF page per manga page, rendered and encoded in parallel.
pub fn export_pdf_pages(
    image: &image::RgbImage,
    items: &[Value],
    out_dir: &Path,
    options: &ExportOptions,
    pages: &[(u32, u32, u32)],
) -> Result<ExportResult, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;
    let quality = options.quality.clamp(30, 100);
    let results: Vec<Result<Vec<PdfImage>, String>> = pages
        .par_iter()
        .map_init(FontCache::new, |fonts, (y, height, width)| {
            if exporter::cancelled() {
                return Err("Экспорт отменён".into());
            }
            let top = (*y).min(image.height().saturating_sub(1));
            let height = (*height).min(image.height().saturating_sub(top)).max(1);
            let page_width = (*width).min(image.width()).max(1);
            let mut canvas = util::rgba_region(image, 0, top, page_width, height);
            render_items(&mut canvas, items, top as i32, fonts);
            let dynamic = exporter::scaled(
                image::DynamicImage::ImageRgba8(canvas).to_rgb8().into(),
                options.scale,
            );
            pdf_images(&dynamic, quality)
        })
        .collect();
    let mut images = Vec::new();
    for result in results {
        images.extend(result?);
    }
    if images.is_empty() {
        return Err("PDF: нет страниц".into());
    }
    let mut cuts = vec![0u32];
    for (y, height, _) in pages {
        let top = (*y).min(image.height().saturating_sub(1));
        let height = (*height).min(image.height().saturating_sub(top)).max(1);
        cuts.push(cuts.last().copied().unwrap_or(0) + height);
    }
    write_pdf(out_dir, options, &images, cuts)
}

/// Whole image as a single PDF page (single-page exports and long formats).
pub fn export_pdf_strip(
    image: &image::RgbImage,
    items: &[Value],
    out_dir: &Path,
    options: &ExportOptions,
    item_offset_y: i32,
) -> Result<ExportResult, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;
    let mut canvas = util::rgba_region(image, 0, 0, image.width(), image.height());
    let mut fonts = FontCache::new();
    render_items(&mut canvas, items, item_offset_y, &mut fonts);
    let dynamic = exporter::scaled(
        image::DynamicImage::ImageRgba8(canvas).to_rgb8().into(),
        options.scale,
    );
    let images = pdf_images(&dynamic, options.quality.clamp(30, 100))?;
    if images.is_empty() {
        return Err("PDF: нет страниц".into());
    }
    write_pdf(out_dir, options, &images, vec![0, image.height()])
}

fn pdf_images(image: &image::DynamicImage, quality: u8) -> Result<Vec<PdfImage>, String> {
    let mut rgb = image.to_rgb8();
    if rgb.width() > MAX_PDF_UNITS {
        let width = MAX_PDF_UNITS;
        let height =
            ((rgb.height() as f64 * width as f64 / rgb.width() as f64).round() as u32).max(1);
        rgb = image::imageops::resize(&rgb, width, height, image::imageops::FilterType::Lanczos3);
    }
    let mut images = Vec::new();
    let mut top = 0u32;
    while top < rgb.height() {
        let height = (rgb.height() - top).min(MAX_PDF_UNITS);
        let chunk = image::imageops::crop_imm(&rgb, 0, top, rgb.width(), height).to_image();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, quality)
            .encode_image(&chunk)
            .map_err(|error| format!("Не удалось закодировать JPEG для PDF: {error}"))?;
        images.push(PdfImage {
            width: rgb.width(),
            height,
            jpeg,
        });
        top += height;
    }
    Ok(images)
}

fn write_pdf(
    out_dir: &Path,
    options: &ExportOptions,
    images: &[PdfImage],
    cuts: Vec<u32>,
) -> Result<ExportResult, String> {
    let name = exporter::sanitize_archive_name(&options.archive_name);
    let path = out_dir.join(format!("{name}.pdf"));
    let bytes = build_pdf(images);
    exporter::write_atomic(&path, &bytes)?;
    Ok(ExportResult {
        files: vec![path],
        zip_path: None,
        cuts,
    })
}

fn write_object(out: &mut Vec<u8>, offsets: &mut [usize], number: usize, body: &str) {
    offsets[number - 1] = out.len();
    out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
}

fn write_stream_object(
    out: &mut Vec<u8>,
    offsets: &mut [usize],
    number: usize,
    header: &str,
    stream: &[u8],
) {
    offsets[number - 1] = out.len();
    out.extend_from_slice(format!("{number} 0 obj\n{header}\nstream\n").as_bytes());
    out.extend_from_slice(stream);
    out.extend_from_slice(b"\nendstream\nendobj\n");
}

fn build_pdf(images: &[PdfImage]) -> Vec<u8> {
    let object_count = 2 + images.len() * 3;
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize; object_count];

    write_object(
        &mut out,
        &mut offsets,
        1,
        "<< /Type /Catalog /Pages 2 0 R >>",
    );
    let kids: Vec<String> = (0..images.len())
        .map(|index| format!("{} 0 R", 3 + index * 3))
        .collect();
    write_object(
        &mut out,
        &mut offsets,
        2,
        &format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            images.len()
        ),
    );

    for (index, image) in images.iter().enumerate() {
        let page = 3 + index * 3;
        let image_object = page + 1;
        let content_object = page + 2;
        write_object(
            &mut out,
            &mut offsets,
            page,
            &format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] \
                 /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
                image.width, image.height, image_object, content_object
            ),
        );
        write_stream_object(
            &mut out,
            &mut offsets,
            image_object,
            &format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} \
                 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>",
                image.width,
                image.height,
                image.jpeg.len()
            ),
            &image.jpeg,
        );
        let content = format!("q {} 0 0 {} 0 0 cm /Im0 Do Q", image.width, image.height);
        write_stream_object(
            &mut out,
            &mut offsets,
            content_object,
            &format!("<< /Length {} >>", content.len()),
            content.as_bytes(),
        );
    }

    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", object_count + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            object_count + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn page(width: u32, height: u32) -> image::DynamicImage {
        image::DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb([10, 20, 30])))
    }

    fn count(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .filter(|window| *window == needle)
            .count()
    }

    #[test]
    fn pdf_embeds_jpeg_streams_with_dctdecode() {
        let images = pdf_images(&page(64, 96), 80).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(&images[0].jpeg[0..2], &[0xFF, 0xD8], "JPEG magic");
        let bytes = build_pdf(&images);
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        assert_eq!(count(&bytes, b"/DCTDecode"), 1);
        assert_eq!(count(&bytes, b"/FlateDecode"), 0);
        assert_eq!(count(&bytes, b"/Type /Page "), 1);
        assert_eq!(count(&bytes, b"/MediaBox [0 0 64 96]"), 1);
    }

    #[test]
    fn pdf_splits_pages_above_the_media_box_limit() {
        let images = pdf_images(&page(32, MAX_PDF_UNITS * 2 + 5), 80).unwrap();
        assert_eq!(images.len(), 3);
        assert_eq!(images[0].height, MAX_PDF_UNITS);
        assert_eq!(images[1].height, MAX_PDF_UNITS);
        assert_eq!(images[2].height, 5);
        let bytes = build_pdf(&images);
        assert_eq!(count(&bytes, b"/Type /Page "), 3);
        assert_eq!(count(&bytes, b"/DCTDecode"), 3);
        assert!(count(&bytes, b"/MediaBox [0 0 32 14400]") >= 2);
    }

    #[test]
    fn pdf_scales_pages_wider_than_the_media_box_limit() {
        let images = pdf_images(&page(MAX_PDF_UNITS + 100, 10), 80).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].width, MAX_PDF_UNITS);
        assert_eq!(images[0].height, 10);
    }

    #[test]
    fn pdf_pages_keep_page_order_and_cuts() {
        let dir = std::env::temp_dir().join(format!("zps-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let strip = RgbImage::from_pixel(40, 120, Rgb([200, 10, 10]));
        let options = ExportOptions {
            format: "pdf".into(),
            max_height: 4000,
            quality: 90,
            scale: 1.0,
            zip: false,
            archive_name: "chapter".into(),
            page_index: None,
            mobile_width: None,
            text_boost: None,
            page_wise: true,
            page_start: None,
            page_end: None,
        };
        let pages = [(0u32, 30u32, 40u32), (30, 40, 40), (70, 50, 40)];
        let result = export_pdf_pages(&strip, &[], &dir, &options, &pages).unwrap();
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].file_name().unwrap(), "chapter.pdf");
        assert_eq!(result.cuts, vec![0, 30, 70, 120]);
        let bytes = std::fs::read(&result.files[0]).unwrap();
        assert_eq!(count(&bytes, b"/Type /Page "), 3);
        assert_eq!(count(&bytes, b"/MediaBox [0 0 40 30]"), 1);
        assert_eq!(count(&bytes, b"/MediaBox [0 0 40 40]"), 1);
        assert_eq!(count(&bytes, b"/MediaBox [0 0 40 50]"), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Poppler must open the file, see one image per page and render pages at
    /// their pixel size. Requires `pdfinfo`, `pdfimages`, `pdftoppm`.
    #[test]
    #[ignore]
    fn real_pdf_opens_in_poppler() {
        if std::env::var("ZPS_PDF_CHECK").is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("zps-pdf-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let strip = RgbImage::from_pixel(120, 380, Rgb([180, 60, 40]));
        let options = ExportOptions {
            format: "pdf".into(),
            max_height: 4000,
            quality: 85,
            scale: 1.0,
            zip: false,
            archive_name: "smoke".into(),
            page_index: None,
            mobile_width: None,
            text_boost: None,
            page_wise: true,
            page_start: None,
            page_end: None,
        };
        let pages = [(0u32, 200u32, 120u32), (200, 180, 120)];
        let result = export_pdf_pages(&strip, &[], &dir, &options, &pages).unwrap();
        let path = &result.files[0];

        let info = std::process::Command::new("pdfinfo")
            .arg(path)
            .output()
            .expect("pdfinfo");
        let text = String::from_utf8_lossy(&info.stdout);
        assert!(
            text.lines()
                .any(|line| line.split_whitespace().eq(["Pages:", "2"])),
            "{text}"
        );
        assert!(text.contains("120 x 200 pts"), "{text}");

        let list = std::process::Command::new("pdfimages")
            .arg("-list")
            .arg(path)
            .output()
            .expect("pdfimages");
        let list = String::from_utf8_lossy(&list.stdout);
        assert_eq!(list.matches("jpeg").count(), 2, "{list}");

        let prefix = dir.join("render");
        let status = std::process::Command::new("pdftoppm")
            .args(["-png", "-r", "72"])
            .arg(path)
            .arg(&prefix)
            .status()
            .expect("pdftoppm");
        assert!(status.success());
        let first = image::open(dir.join("render-1.png")).unwrap();
        let second = image::open(dir.join("render-2.png")).unwrap();
        assert_eq!((first.width(), first.height()), (120, 200));
        assert_eq!((second.width(), second.height()), (120, 180));

        let tall = RgbImage::from_pixel(120, MAX_PDF_UNITS * 2 + 10, Rgb([10, 200, 10]));
        let mut tall_options = options.clone();
        tall_options.archive_name = "tall".into();
        let tall_result = export_pdf_strip(&tall, &[], &dir, &tall_options, 0).unwrap();
        let tall_info = std::process::Command::new("pdfinfo")
            .arg(&tall_result.files[0])
            .output()
            .expect("pdfinfo");
        let tall_text = String::from_utf8_lossy(&tall_info.stdout);
        assert!(
            tall_text
                .lines()
                .any(|line| line.split_whitespace().eq(["Pages:", "3"])),
            "{tall_text}"
        );
        assert!(tall_text.contains("120 x 14400 pts"), "{tall_text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_refuses_to_overwrite_an_existing_file() {
        let dir = std::env::temp_dir().join(format!("zps-pdf-noclobber-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chapter.pdf");
        std::fs::write(&path, b"ORIGINAL").unwrap();
        let strip = RgbImage::from_pixel(8, 8, Rgb([1, 2, 3]));
        let options = ExportOptions {
            format: "pdf".into(),
            max_height: 4000,
            quality: 90,
            scale: 1.0,
            zip: false,
            archive_name: "chapter".into(),
            page_index: None,
            mobile_width: None,
            text_boost: None,
            page_wise: true,
            page_start: None,
            page_end: None,
        };
        let error =
            export_pdf_pages(&strip, &[], &dir, &options, &[(0, 8, 8)]).expect_err("must refuse");
        assert!(error.contains("уже существует"));
        assert_eq!(std::fs::read(&path).unwrap(), b"ORIGINAL");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
