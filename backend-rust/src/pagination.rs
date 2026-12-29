use serde::Serialize;

use crate::error::ApiError;

pub const MAX_PAGE_SIZE: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub page: i64,
    pub size: i64,
}

impl PageRequest {
    pub fn validate(page: i64, size: i64) -> Result<Self, ApiError> {
        if !(0..).contains(&page) || !(1..=MAX_PAGE_SIZE).contains(&size) {
            return Err(ApiError::BadRequest(
                "page must be non-negative and size must be between 1 and 100".to_string(),
            ));
        }
        Ok(Self { page, size })
    }

    pub fn offset(self) -> i64 {
        self.page.saturating_mul(self.size)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ApiPageResponse<T> {
    pub items: Vec<T>,
    pub page: i64,
    pub size: i64,
    pub total_elements: i64,
    pub total_pages: i64,
    pub has_next: bool,
    pub has_previous: bool,
}

impl<T> ApiPageResponse<T> {
    pub fn new(items: Vec<T>, req: PageRequest, total_elements: i64) -> Self {
        let total = total_elements.max(0);
        let total_pages = if total == 0 {
            0
        } else {
            (total + req.size - 1) / req.size
        };
        let has_next = req.page + 1 < total_pages;
        let has_previous = req.page > 0 && total_pages > 0;
        Self {
            items,
            page: req.page,
            size: req.size,
            total_elements: total,
            total_pages,
            has_next,
            has_previous,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_bounds() {
        assert!(PageRequest::validate(-1, 20).is_err());
        assert!(PageRequest::validate(0, 0).is_err());
        assert!(PageRequest::validate(0, 101).is_err());
        let ok = PageRequest::validate(2, 25).unwrap();
        assert_eq!(ok.offset(), 50);
    }

    #[test]
    fn computes_page_metadata() {
        let req = PageRequest::validate(0, 20).unwrap();
        let page = ApiPageResponse::new(vec![1, 2, 3], req, 45);
        assert_eq!(page.total_pages, 3);
        assert!(page.has_next);
        assert!(!page.has_previous);

        let last = ApiPageResponse::new(vec![1], PageRequest::validate(2, 20).unwrap(), 45);
        assert!(!last.has_next);
        assert!(last.has_previous);
    }
}
