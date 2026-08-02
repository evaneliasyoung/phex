use anyhow::{Context, Result};
use indicatif::{ProgressBar, ProgressStyle};

pub(crate) struct Progress {
    bar: Option<ProgressBar>,
    finished: bool,
    label: &'static str,
}

impl Progress {
    pub(crate) fn new(total: usize, show: bool, label: &'static str) -> Result<Self> {
        let bar = if show {
            let total = u64::try_from(total).context("item count does not fit progress counter")?;
            let bar = ProgressBar::new(total);
            bar.set_style(
                ProgressStyle::with_template(
                    "{prefix} {spinner:.green} [{bar:40.cyan/blue}] {pos}/{len} {percent}% {msg}",
                )?
                .progress_chars("=>-"),
            );
            bar.set_prefix(label);
            Some(bar)
        } else {
            None
        };
        Ok(Self {
            bar,
            finished: false,
            label,
        })
    }

    pub(crate) fn bar(&self) -> Option<&ProgressBar> {
        self.bar.as_ref()
    }

    pub(crate) fn finish(&mut self) {
        if let Some(bar) = &self.bar {
            bar.finish();
        }
        self.finished = true;
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if (!self.finished)
            && let Some(bar) = &self.bar
        {
            bar.abandon_with_message(format!("{} failed", self.label));
        }
    }
}
