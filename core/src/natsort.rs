use std::cmp::Ordering;

fn chunks(text: &str) -> Vec<(bool, &str)> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut previous_digit = None;
    for (index, character) in text.char_indices() {
        let digit = character.is_ascii_digit();
        if previous_digit.is_some_and(|previous| previous != digit) {
            result.push((previous_digit.unwrap_or(false), &text[start..index]));
            start = index;
        }
        previous_digit = Some(digit);
    }
    if start < text.len() {
        result.push((previous_digit.unwrap_or(false), &text[start..]));
    }
    result
}

fn compare_numbers(left: &str, right: &str) -> Ordering {
    let left_trimmed = left.trim_start_matches('0');
    let right_trimmed = right.trim_start_matches('0');
    left_trimmed
        .len()
        .cmp(&right_trimmed.len())
        .then_with(|| left_trimmed.cmp(right_trimmed))
}

pub fn compare(left: &str, right: &str) -> Ordering {
    let left_chunks = chunks(left);
    let right_chunks = chunks(right);
    for (a, b) in left_chunks.iter().zip(&right_chunks) {
        let order = match (a.0, b.0) {
            (true, true) => compare_numbers(a.1, b.1),
            _ => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    left_chunks
        .len()
        .cmp(&right_chunks.len())
        .then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::compare;

    #[test]
    fn orders_numbers_by_value() {
        let mut names = vec![
            "page10.jpg",
            "page2.jpg",
            "Page1.jpg",
            "page002b.jpg",
            "cover.jpg",
        ];
        names.sort_by(|a, b| compare(a, b));
        assert_eq!(
            names,
            vec![
                "cover.jpg",
                "Page1.jpg",
                "page2.jpg",
                "page002b.jpg",
                "page10.jpg"
            ]
        );
    }

    #[test]
    fn orders_folders_before_their_later_siblings() {
        let mut names = vec!["Ch 10/01.jpg", "Ch 2/10.jpg", "Ch 2/9.jpg"];
        names.sort_by(|a, b| compare(a, b));
        assert_eq!(names, vec!["Ch 2/9.jpg", "Ch 2/10.jpg", "Ch 10/01.jpg"]);
    }
}
