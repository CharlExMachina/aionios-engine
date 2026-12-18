#[cfg(feature = "dev")]
#[test]
fn a_dev_build_has_the_token_and_decorates_title_and_label() {
    let dev = aion_build::dev().expect("a dev build has the token");
    assert_eq!(aion_build::title(dev, "Demo"), "Demo (debug)");
    assert_eq!(
        aion_build::label(dev, "Mac16,5 · 48 GB"),
        "Debug build · Mac16,5 · 48 GB"
    );
}

#[cfg(not(feature = "dev"))]
#[test]
fn a_production_build_has_no_token() {
    assert_eq!(aion_build::dev(), None);
}
