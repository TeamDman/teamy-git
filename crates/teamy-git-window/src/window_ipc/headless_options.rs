/// Fixed pixel density of a virtual display. Native windows follow the monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadlessOptions {
    percent: u16,
}

impl HeadlessOptions {
    /// # Errors
    /// Rejects a scale override for native windows or unsupported densities.
    pub fn resolve(
        headless: bool,
        scale_percent: Option<u16>,
    ) -> Result<Option<Self>, &'static str> {
        if !headless {
            if scale_percent.is_some() {
                return Err("--scale-percent requires --headless");
            }
            return Ok(None);
        }
        let percent = scale_percent.unwrap_or(100);
        if !(100..=400).contains(&percent) {
            return Err("choose --scale-percent between 100 and 400");
        }
        Ok(Some(Self { percent }))
    }

    #[must_use]
    pub fn pixels_per_point(self) -> f32 {
        f32::from(self.percent) / 100.
    }
}

#[test]
fn native_follows_monitor_and_only_virtual_displays_accept_scale() {
    assert_eq!(HeadlessOptions::resolve(false, None), Ok(None));
    assert_eq!(
        HeadlessOptions::resolve(false, Some(100)).unwrap_err(),
        "--scale-percent requires --headless"
    );
    assert_eq!(
        HeadlessOptions::resolve(true, None),
        HeadlessOptions::resolve(true, Some(100))
    );
    assert_eq!(
        HeadlessOptions::resolve(true, Some(400)),
        Ok(Some(HeadlessOptions { percent: 400 }))
    );
}
