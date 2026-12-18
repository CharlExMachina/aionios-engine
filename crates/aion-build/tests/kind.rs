#[cfg(feature = "dev")]
#[test]
fn a_dev_build_has_the_token_and_decorates_title_and_label() {
    let dev = aion_build::dev().expect("a dev build has the token");
    assert_eq!(aion_build::title(dev, "Demo"), "Demo (debug)");
    assert_eq!(
        aion_build::label(dev, "Mac16,5 · 48 GB"),
        "Debug build · Mac16,5 · 48 GB"
    );
    let mut slot = aion_build::Slot::default();
    assert_eq!(slot.get(), None);
    slot.put(dev, 7);
    slot.put(dev, 8);
    assert_eq!(slot.get(), Some(&8));
}

#[cfg(not(feature = "dev"))]
#[test]
fn a_production_build_has_no_token_and_slots_hold_nothing() {
    assert_eq!(aion_build::dev(), None);
    assert_eq!(aion_build::Slot::<String>::default().get(), None);
    assert_eq!(size_of::<aion_build::Slot<String>>(), 0);
    assert!(!std::mem::needs_drop::<aion_build::Slot<String>>());
}
