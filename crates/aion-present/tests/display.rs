use aion_present::{Want, capability::feature, display::*};

#[test]
fn requested_sync_never_leaks_into_delivery_or_observations() {
    assert_eq!(VSync::default(), VSync::Off);
    for requested in [VSync::Off, VSync::On] {
        for mask in 0..8 {
            let immediate = mask & 1 != 0;
            let mailbox = mask & 2 != 0;
            let callbacks = mask & 4 != 0;
            let offers = Offers::Wayland {
                immediate,
                mailbox,
                callbacks,
            };
            let plan = resolve(requested, &offers);
            let active = plan.applied(None);
            let cap = active.capabilities.get(feature::VSYNC).unwrap();
            assert_eq!(
                cap.wanted,
                if requested.enabled() {
                    Want::Preferred
                } else {
                    Want::Off
                }
            );
            assert_eq!(cap.selected.as_deref(), Some(plan.path.name()));
            assert_eq!(cap.reasons.is_empty(), cap.satisfied);
            assert!(!cap.unmet());
            match (requested, immediate, mailbox, callbacks) {
                (VSync::Off, true, _, _) => {
                    assert_eq!(
                        (active.path, active.delivery, active.pacing),
                        (Path::Immediate, Delivery::MayTear, Pacing::OnDemand)
                    );
                    assert!(cap.satisfied);
                }
                (VSync::Off, false, true, _) => {
                    assert_eq!(
                        (active.path, active.delivery, active.pacing),
                        (Path::Mailbox, Delivery::Synchronized, Pacing::OnDemand)
                    );
                    assert!(!cap.satisfied);
                }
                (VSync::On, _, true, true) => {
                    assert_eq!(
                        (active.path, active.delivery, active.pacing),
                        (
                            Path::Mailbox,
                            Delivery::Synchronized,
                            Pacing::DisplayCallback
                        )
                    );
                    assert!(cap.satisfied);
                }
                _ => {
                    assert_eq!(
                        (active.path, active.delivery, active.pacing),
                        (Path::Fifo, Delivery::Synchronized, Pacing::Backpressure)
                    );
                    assert!(!cap.satisfied);
                }
            }
        }
        for display_link in [false, true] {
            let plan = resolve(requested, &Offers::Metal { display_link });
            let active = plan.applied(None);
            assert_eq!(
                active.delivery == Delivery::Synchronized,
                requested.enabled()
            );
            assert_eq!(
                active.pacing.needs_callback(),
                requested.enabled() && display_link
            );
            assert_eq!(plan.reason.is_some(), requested.enabled() && !display_link);
        }
        let mut driver = Driver::new(requested);
        driver.apply(resolve(requested, &Offers::Browser), None);
        let status = driver.status();
        let active = status.active.as_ref().unwrap();
        assert_eq!(status.requested, requested);
        assert_eq!(
            (active.pacing, active.delivery),
            (Pacing::Browser, Delivery::Managed)
        );
        assert!(
            active
                .capabilities
                .get(feature::VSYNC)
                .unwrap()
                .reasons
                .len()
                == 1
        );
        assert!(driver.begin().is_none());
    }
}

#[test]
fn reconfiguration_drops_stale_callbacks_and_never_replays_a_backlog() {
    let mut d = Driver::new(VSync::On);
    let link = resolve(VSync::On, &Offers::Metal { display_link: true });
    let free = resolve(VSync::Off, &Offers::Metal { display_link: true });
    assert!(!d.ready());
    assert!(d.apply(link, Some(16_666_667)));
    let ticket = d.ticket();
    for _ in 0..100 {
        d.request_redraw();
    }
    assert!(!d.ready());
    assert!(d.grant(ticket));
    d.refresh(Some(0));
    assert!(d.status().active.as_ref().unwrap().refresh_ns.is_none());
    assert!(!d.grant(ticket));
    assert_eq!(d.begin().unwrap().get(), 1);
    d.defer();
    assert!(d.begin().is_none());
    let before_hide = d.ticket();
    d.set_visible(false);
    assert!(!d.grant(before_hide));
    d.set_visible(true);
    assert!(!d.grant(before_hide));
    let before_move = d.ticket();
    d.invalidate();
    assert!(d.apply(link, Some(6_060_606)));
    assert!(!d.grant(before_move));
    assert!(d.grant(d.ticket()));
    assert_eq!(d.begin().unwrap().get(), 2);
    assert!(d.begin().is_none());
    let before_toggle = d.ticket();
    d.set_vsync(VSync::Off);
    assert!(d.status().pending);
    assert_eq!(d.status().active.as_ref().unwrap().path, Path::DisplayLink);
    assert!(!d.apply(link, None));
    assert!(!d.grant(before_toggle));
    assert!(d.apply(free, None));
    assert!(!d.status().pending);
    assert_eq!(d.begin().unwrap().get(), 3);
    assert!(!d.ready());
    d.request_redraw();
    assert!(d.ready());
    d.set_vsync(VSync::On);
    assert!(d.apply(link, None));
    assert!(!d.grant(before_toggle));
    assert!(!d.ready());
    assert!(d.grant(d.ticket()));
    assert_eq!(d.begin().unwrap().get(), 4);
}
