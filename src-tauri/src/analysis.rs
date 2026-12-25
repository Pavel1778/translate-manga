//! Fast chapter analysis for the app: page kinds, chapter map and smart-crop
//! proposals. No OCR runs here, so the result must never be presented as OCR
//! recall or as an applied crop: proposals are preview-only and protection is
//! incomplete until bubbles are known.

use crate::{chapter, smart_crop, stitcher};
use image::RgbImage;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CropInfo {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub removed_fraction: f32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisPage {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub kind: String,
    pub kind_confidence: f32,
    pub crop: Option<CropInfo>,
    pub crop_reason: String,
    pub crop_confidence: f32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterAnalysis {
    pub pages: usize,
    pub strip_width: u32,
    pub strip_height: u32,
    pub chapter_map_valid: bool,
    pub chapter_map_error: Option<String>,
    pub kinds: BTreeMap<String, usize>,
    pub proposals: usize,
    pub pages_detail: Vec<AnalysisPage>,
    pub note: String,
}

pub fn analyze_chapter(folder: &Path) -> Result<ChapterAnalysis, String> {
    let stitched = stitcher::stitch_folder(folder, false)?;
    let mut stats = Vec::with_capacity(stitched.page_infos.len());
    let mut inputs = Vec::with_capacity(stitched.page_infos.len());
    for (index, page) in stitched.page_infos.iter().enumerate() {
        inputs.push((index, page.width, page.height, page.y));
        stats.push(chapter::page_stats(&page_image(&stitched.image, page)));
    }
    // OCR has not run yet, so the reading direction is unknown; the map assumes
    // left-to-right and the UI must show that.
    let map = chapter::build_chapter_map(&inputs, &stats, chapter::ReadingDirection::LeftToRight);
    let map_error = map.validate().err();

    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut pages_detail = Vec::with_capacity(stitched.page_infos.len());
    let mut proposals = 0usize;
    for (index, page) in stitched.page_infos.iter().enumerate() {
        let node = map.page(index);
        let kind = node
            .map(|node| format!("{:?}", node.kind))
            .unwrap_or_else(|| "Unknown".to_string());
        let kind_confidence = node.map(|node| node.kind_confidence).unwrap_or(0.0);
        *kinds.entry(kind.clone()).or_insert(0) += 1;
        let crop_image = page_image(&stitched.image, page);
        // No protected boxes yet: the proposal cannot know about a bubble OCR
        // has not found, so `protection_complete` stays false by construction.
        let proposal =
            smart_crop::propose_crop(&crop_image, index, &[], smart_crop::CropMode::Smart, 12);
        if !proposal.rejected {
            proposals += 1;
        }
        pages_detail.push(AnalysisPage {
            index,
            name: page.name.clone(),
            width: page.width,
            height: page.height,
            kind,
            kind_confidence,
            crop: proposal.rect.map(|rect| CropInfo {
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: rect.h,
                removed_fraction: proposal.removed_fraction,
            }),
            crop_reason: proposal.reason,
            crop_confidence: proposal.confidence,
        });
    }

    Ok(ChapterAnalysis {
        pages: stitched.page_infos.len(),
        strip_width: stitched.image.width(),
        strip_height: stitched.image.height(),
        chapter_map_valid: map_error.is_none(),
        chapter_map_error: map_error,
        kinds,
        proposals,
        pages_detail,
        note: "Предложения обрезки не применяются; защищённые области неизвестны \
               без OCR, направление чтения принято слева направо."
            .to_string(),
    })
}

fn page_image(stitched: &RgbImage, page: &stitcher::PageInfo) -> RgbImage {
    let top = page.y.min(stitched.height().saturating_sub(1));
    let height = page
        .height
        .min(stitched.height().saturating_sub(top))
        .max(1);
    let width = page.width.min(stitched.width()).max(1);
    image::imageops::crop_imm(stitched, 0, top, width, height).to_image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn analyse_reports_pages_and_never_claims_protection() {
        let dir = std::env::temp_dir().join(format!("zps-analysis-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        for (index, color) in [[255u8, 255, 255], [20, 20, 20]].iter().enumerate() {
            let page = RgbImage::from_pixel(40, 30, Rgb(*color));
            page.save(dir.join(format!("{:03}.png", index + 1)))
                .expect("save");
        }
        let report = analyze_chapter(&dir).expect("analysis");
        assert_eq!(report.pages, 2);
        assert!(report.chapter_map_valid, "{report:?}");
        assert!(report.proposals <= report.pages);
        assert_eq!(report.pages_detail.len(), 2);
        assert!(report.note.contains("не применяются"));
        for page in &report.pages_detail {
            assert!(page.crop_confidence <= 1.0);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
