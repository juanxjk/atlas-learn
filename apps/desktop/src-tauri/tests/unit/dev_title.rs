use super::*;

#[test]
fn the_title_names_the_branch_and_uncommitted_changes() {
    assert_eq!(title("feat/x", false), "Atlas Learn — feat/x");
    assert_eq!(
        title("feat/x", true),
        "Atlas Learn — feat/x · not committed"
    );
}

#[test]
fn a_folder_that_is_not_a_repository_has_no_title() {
    let dir = std::env::temp_dir().join("atlas-dev-title-none");
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(current(&dir), None);
}
