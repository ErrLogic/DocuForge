use std::str::FromStr;

const MAX_SELECTION_ITEMS: usize = 1024;

/// One-based pages and inclusive ranges, stored in source order without duplicates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSelection {
    ranges: Vec<(u32, u32)>,
}

/// A page list that could not be parsed.
#[derive(Debug, thiserror::Error)]
pub enum PageSelectionError {
    /// An item is empty, reversed, or contains an invalid page number.
    #[error("item {0} must be a positive page number or an inclusive range such as 3-5")]
    InvalidItem(usize),
    /// Too many comma-separated items were provided.
    #[error("select at most {MAX_SELECTION_ITEMS} page numbers or ranges")]
    TooManyItems,
}

impl FromStr for PageSelection {
    type Err = PageSelectionError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut ranges = Vec::new();
        for (index, item) in value.split(',').enumerate() {
            if index == MAX_SELECTION_ITEMS {
                return Err(PageSelectionError::TooManyItems);
            }
            let (start, end) = item.split_once('-').unwrap_or((item, item));
            let (Ok(start), Ok(end)) = (start.trim().parse::<u32>(), end.trim().parse::<u32>())
            else {
                return Err(PageSelectionError::InvalidItem(index + 1));
            };
            if start == 0 || end < start {
                return Err(PageSelectionError::InvalidItem(index + 1));
            }
            ranges.push((start, end));
        }

        ranges.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
        for (start, end) in ranges {
            if let Some(last) = merged.last_mut()
                && start <= last.1.saturating_add(1)
            {
                last.1 = last.1.max(end);
            } else {
                merged.push((start, end));
            }
        }
        Ok(Self { ranges: merged })
    }
}

impl PageSelection {
    /// Count of distinct selected pages before checking against a source PDF.
    pub fn page_count(&self) -> u32 {
        self.ranges.iter().map(|(start, end)| end - start + 1).sum()
    }

    pub(super) fn contains(&self, page: u32) -> bool {
        let index = self.ranges.partition_point(|&(_, end)| end < page);
        self.ranges
            .get(index)
            .is_some_and(|&(start, _)| start <= page)
    }

    pub(super) fn out_of_bounds(&self, page_count: u32) -> Option<(u32, u32)> {
        self.ranges
            .iter()
            .copied()
            .find(|&(_, end)| end > page_count)
    }
}
