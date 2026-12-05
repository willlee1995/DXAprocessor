use chrono::{Duration, NaiveDate};

/// Same day windows as the web form: today, 7, 14, 60, or no date filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudyWindow {
    Today,
    LastDays(i64),
    All,
}

impl StudyWindow {
    pub const CHOICES: [StudyWindow; 5] = [
        StudyWindow::Today,
        StudyWindow::LastDays(7),
        StudyWindow::LastDays(14),
        StudyWindow::LastDays(60),
        StudyWindow::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StudyWindow::Today => "Today",
            StudyWindow::LastDays(7) => "7 days",
            StudyWindow::LastDays(14) => "14 days",
            StudyWindow::LastDays(60) => "60 days",
            StudyWindow::LastDays(_) => "Days",
            StudyWindow::All => "All",
        }
    }
}

/// DICOM StudyDate range `YYYYMMDD-YYYYMMDD`, or `None` when the query is unfiltered.
///
/// `today` is the workstation's local date, matching the web client's `dayjs()`.
pub fn study_date_query(window: StudyWindow, today: NaiveDate) -> Option<String> {
    match window {
        StudyWindow::All => None,
        StudyWindow::Today => {
            let day = today.format("%Y%m%d");
            Some(format!("{day}-{day}"))
        }
        StudyWindow::LastDays(days) => {
            let start = today - Duration::days(days);
            Some(format!(
                "{}-{}",
                start.format("%Y%m%d"),
                today.format("%Y%m%d")
            ))
        }
    }
}

pub fn local_today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_match_the_web_form() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert_eq!(
            study_date_query(StudyWindow::Today, today).as_deref(),
            Some("20261206-20261206")
        );
        assert_eq!(
            study_date_query(StudyWindow::LastDays(7), today).as_deref(),
            Some("20261129-20261206")
        );
        assert_eq!(
            study_date_query(StudyWindow::LastDays(14), today).as_deref(),
            Some("20261122-20261206")
        );
        assert_eq!(study_date_query(StudyWindow::All, today), None);
    }
}
