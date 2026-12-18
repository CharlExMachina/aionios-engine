fn main() {
    let base = "Aionios";
    match aion_build::dev() {
        Some(dev) => {
            println!("{}", aion_build::title(dev, base));
            println!("{}", aion_build::label(dev, "example"));
        }
        None => println!("{base}"),
    }
}
