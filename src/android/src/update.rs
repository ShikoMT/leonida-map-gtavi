//! Updating from the app: what is known about the latest version and what the button does.

use crate::android_bridge::UpdateEvent;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Step {
    #[default]
    Idle,
    Checking,
    Downloading(u8),
}

#[derive(Debug, Clone, Default)]
pub struct Updates {
    /// Latest published version, once it was checked
    pub latest: Option<String>,
    pub offline: bool,
    pub step: Step,
    /// The check was asked for with the button (the one at the start stays quiet)
    pub asked: bool,
}

/// Something worth telling the user.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Notice {
    Available,
    UpToDate,
    Offline,
    Failed,
}

/// "3.0.10" > "v3.0.9". Anything that is not a version is never newer.
pub fn is_newer(remote: &str, local: &str) -> bool {
    let nums = |s: &str| -> Option<Vec<u32>> {
        let core = s.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
        let mut v = core.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>()?;
        v.resize(4, 0);
        Some(v)
    };
    matches!((nums(remote), nums(local)), (Some(r), Some(l)) if r > l)
}

impl Updates {
    pub fn available(&self) -> Option<&str> {
        self.latest.as_deref().filter(|v| is_newer(v, VERSION))
    }

    pub fn apply(&mut self, ev: UpdateEvent) -> Option<Notice> {
        match ev {
            UpdateEvent::Version(v) => {
                self.latest = Some(v);
                self.offline = false;
                self.step = Step::Idle;
                let asked = std::mem::take(&mut self.asked);
                if self.available().is_some() {
                    Some(Notice::Available)
                } else {
                    asked.then_some(Notice::UpToDate)
                }
            }
            UpdateEvent::Offline => {
                self.offline = true;
                self.step = Step::Idle;
                std::mem::take(&mut self.asked).then_some(Notice::Offline)
            }
            UpdateEvent::Progress(p) => {
                self.step = Step::Downloading(p);
                None
            }
            UpdateEvent::Confirm | UpdateEvent::Cancelled => {
                self.step = Step::Idle;
                None
            }
            UpdateEvent::Failed(why) => {
                log::warn!("LEONIDA_UPDATE_FAILED {why}");
                self.step = Step::Idle;
                Some(Notice::Failed)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_version_is_offered() {
        assert!(is_newer("3.0.10", "v3.0.9") && is_newer("3.1", "3.0.9"));
        assert!(!is_newer("3.0.2", "3.0.2") && !is_newer("2.9.9", "3.0.0") && !is_newer("", "3.0.0") && !is_newer("rara", "3.0.0"));
        let mut u = Updates::default();
        assert_eq!(u.apply(UpdateEvent::Version(VERSION.into())), None);
        assert_eq!(u.available(), None);
        assert_eq!(u.apply(UpdateEvent::Version("99.0.0".into())), Some(Notice::Available));
        assert_eq!(u.available(), Some("99.0.0"));
    }

    #[test]
    fn a_check_at_the_start_without_internet_stays_quiet() {
        let mut u = Updates::default();
        assert_eq!(u.apply(UpdateEvent::Offline), None);
        u.asked = true;
        assert_eq!(u.apply(UpdateEvent::Offline), Some(Notice::Offline));
    }

    #[test]
    fn the_button_comes_back_after_a_failure_or_a_no() {
        for ev in [UpdateEvent::Failed("x".into()), UpdateEvent::Cancelled, UpdateEvent::Confirm] {
            let mut u = Updates::default();
            u.apply(UpdateEvent::Progress(40));
            assert_eq!(u.step, Step::Downloading(40));
            u.apply(ev);
            assert_eq!(u.step, Step::Idle);
        }
    }
}
