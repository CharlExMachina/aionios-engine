use aion_inspect::{
    gi::compare,
    hdr::{Config, Encoding, analyze},
    scene::render,
};
use image::{GrayImage, Luma, Rgb, Rgb32FImage};
fn row(pixels: &[[f32; 3]]) -> Rgb32FImage {
    Rgb32FImage::from_fn(pixels.len() as u32, 1, |x, _| Rgb(pixels[x as usize]))
}
#[test]
fn a_single_channel_maximum_is_not_a_blown_white_pixel() {
    let f = row(&[
        [1., 136. / 255., 51. / 255.],
        [1., 250. / 255., 188. / 255.],
        [1., 1., 1.],
    ]);
    let mut cfg = Config::new(Encoding::Srgb);
    cfg.probes = vec![[0, 0], [1, 0]];
    let r = analyze(&f, cfg).unwrap().report;
    assert_eq!(r.units, "relative");
    assert_eq!(r.at_ceiling, [3, 1, 1]);
    assert_eq!(r.at_ceiling_all, 1);
    assert!((r.probes[1].luminance / r.probes[0].luminance - 2.385).abs() < 0.002);
    assert_eq!(r.brightest.xy, [2, 0]);
    assert_eq!(r.histogram.iter().sum::<u64>(), 3);
}
#[test]
fn absolute_peak_channel_gamut_and_invalid_values_are_distinct() {
    let f = row(&[
        [0., 0., 0.],
        [1100., 0., 0.],
        [1400.; 3],
        [-5., 100., 20.],
        [f32::NAN, 0., 0.],
    ]);
    let r = analyze(&f, Config::new(Encoding::Linear2020))
        .unwrap()
        .report;
    assert_eq!(r.units, "signal_cd_m2");
    assert_eq!(r.invalid, 1);
    assert_eq!(r.negative, 1);
    assert_eq!(r.above_peak_rgb, 2);
    assert_eq!(r.above_peak_y, 1);
    assert_eq!(r.gamut_709_p3_2020_outside, [2, 0, 1, 1]);
    assert_eq!(r.brightest.xy, [2, 0]);
    let mut cfg = Config::new(Encoding::Srgb);
    cfg.roi = Some([u32::MAX, 0, 2, 1]);
    assert!(analyze(&f, cfg).is_err());
    assert!(analyze(&row(&[[1.1; 3]]), Config::new(Encoding::Pq2020)).is_err());
}
#[test]
fn pq_ramp_is_monotonic_in_linear_light() {
    let f = Rgb32FImage::from_fn(1024, 1, |x, _| Rgb([x as f32 / 1023.; 3]));
    let mut cfg = Config::new(Encoding::Pq2020);
    cfg.probes = (0..1024).map(|i| [i, 0]).collect();
    let r = analyze(&f, cfg).unwrap().report;
    assert!(r.probes.windows(2).all(|p| p[0].luminance < p[1].luminance));
    assert!((r.max_y - 10_000.).abs() < 1e-6);
    assert_eq!(r.above_peak_y, 254);
}
#[test]
fn rgb_error_catches_hue_shifts_and_mask_limits_leak_detection() {
    let base = row(&[[0.; 3], [1.; 3], [0.; 3]]);
    let mask = GrayImage::from_fn(3, 1, |x, _| Luma([if x == 0 { 255 } else { 0 }]));
    let bad = row(&[[0.1; 3], [0.4, 1., 1.], [0.7; 3]]);
    let c = compare(&base, &bad, Some(&mask), Some(&base), 0.1).unwrap();
    assert_eq!(c.report.guarded_pixels, 1);
    assert_eq!(c.report.leak_xy, Some([0, 0]));
    assert!((c.report.max_leak_y.unwrap() - 0.1).abs() < 1e-7);
    assert_eq!(c.report.worst_xy, [2, 0]);
    assert_eq!(c.report.temporal_rmse.unwrap(), c.report.rgb_rmse);
    assert!(compare(&base, &bad, Some(&GrayImage::new(3, 1)), None, 0.1).is_err());
    assert!(compare(&base, &row(&[[0.; 3]]), None, None, 0.1).is_err());
    let eq = compare(&base, &base, None, None, 0.1).unwrap();
    assert_eq!(eq.report.relative_rmse, Some(0.));
    assert_eq!(eq.report.max_leak_y, None);
}
#[test]
fn light_transport_bounces_in_the_open_room_and_never_in_the_sealed_compartment() {
    let scene = render(64, 64, 7).unwrap();
    let guarded: Vec<_> = scene.iter().filter(|p| p.guard).collect();
    assert!(guarded.len() > 100);
    assert!(
        guarded
            .iter()
            .all(|p| p.direct.length_squared() == 0. && p.indirect.length_squared() == 0.)
    );
    assert!(
        scene
            .iter()
            .any(|p| p.direct.length_squared() == 0. && p.indirect.max_element() > 0.05)
    );
}
