//! Which file of a packaged app is its icon.

/// The picture made to be shown without a plate that suits `px` best: the smallest one that is
/// big enough, or else the biggest. `stem` is the name of the logo without its extension.
pub fn unplated(stem: &str, files: impl Iterator<Item = String>, px: u32) -> Option<String> {
    let size = |f: &str| {
        let (own, rest) = (f.get(..stem.len())?, f.get(stem.len()..)?.to_lowercase());
        let marks = rest.strip_prefix('.')?.strip_suffix(".png")?;
        let mut marks = marks.split('_');
        let size = marks.next()?.strip_prefix("targetsize-")?.parse::<u32>().ok()?;
        (own.eq_ignore_ascii_case(stem) && marks.eq(["altform-unplated"])).then_some(size)
    };
    files.filter_map(|f| Some((size(&f)?, f))).min_by_key(|(s, _)| if *s >= px { (0, *s) } else { (1, u32::MAX - s) }).map(|(_, f)| f)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_smallest_picture_that_is_big_enough() {
        let files = [
            "Logo.scale-200.png",
            "Logo.targetsize-256.png",
            "Logo.targetsize-48_altform-unplated.png",
            "logo.targetsize-256_altform-unplated.png",
            "Logo.targetsize-96_altform-unplated_contrast-black.png",
            "Logo.targetsize-96_altform-lightunplated.png",
            "LogoWide.targetsize-96_altform-unplated.png",
        ];
        let pick = |px| unplated("Logo", files.iter().map(|f| f.to_string()), px);
        assert_eq!(pick(24).as_deref(), Some(files[2]));
        assert_eq!(pick(96).as_deref(), Some(files[3]));
        assert_eq!(pick(512).as_deref(), Some(files[3]));
        assert_eq!(unplated("Other", files.iter().map(|f| f.to_string()), 48), None);
    }
}
