use super::*;

fn module() -> Vec<u8> {
    let mut bytes = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x03\x02\x01\0\x05\x03\x01\0\x01".to_vec();
    let mut exports = vec![4];
    for (name, kind) in [
        ("memory", 2),
        ("aion_input", 0),
        ("aion_call", 0),
        ("aion_output", 0),
    ] {
        exports.push(name.len() as u8);
        exports.extend(name.as_bytes());
        exports.extend([kind, 0]);
    }
    bytes.extend([7, exports.len() as u8]);
    bytes.extend(exports);
    bytes.extend([10, 4, 1, 2, 0, 11]);
    bytes
}

#[test]
fn only_a_complete_release_can_replace_this_games_site() -> Result<()> {
    let mut player = Player {
        app_id: "canopy".into(),
        title: "Wind & <Rain>".into(),
        manifest: "Cargo.toml".into(),
        package: "canopy".into(),
        feature: "scene".into(),
        entry: "canopy::game::Player".into(),
    };
    let root = env::temp_dir().join(format!("aion-web-publish-{}", std::process::id()));
    fs::create_dir(&root)?;
    let root = root.canonicalize()?;
    let game = root.join("game");
    let work = root.join("work");
    fs::create_dir(&game)?;
    let out = destination(&game, &work, &game.join("../site"))?;
    assert_eq!(out, root.join("site"));
    assert!(destination(&game, &work, &game.join("inside/site")).is_err());
    assert!(!game.join("inside").exists());
    assert!(destination(&game, &work, &game.join("../game/site")).is_err());
    assert!(destination(&game, &work, &work).is_err());
    let wasm = root.join("module");
    fs::write(&wasm, module())?;
    publish(&player, &wasm, &out, Build::Production)?;
    let html = fs::read_to_string(out.join("index.html"))?;
    assert!(html.contains("Wind &amp; &lt;Rain&gt;"));
    assert!(out.join("aion-web/web/player.mjs").is_file());
    assert!(out.join("aion-color/web/output.mjs").is_file());
    assert!(out.join("aion-input/web/input.mjs").is_file());
    player.title = "Clouds".into();
    let mut dev = module();
    dev.extend(b"\x00\x0c\x00Debug build");
    fs::write(&wasm, dev)?;
    assert!(
        publish(&player, &wasm, &out, Build::Production)
            .unwrap_err()
            .to_string()
            .contains("C12")
    );
    fs::write(&wasm, b"\0asm\x01\0\0\0")?;
    assert!(
        publish(&player, &wasm, &out, Build::Production)
            .unwrap_err()
            .to_string()
            .contains("C3")
    );
    fs::write(&wasm, module())?;
    fs::write(out.join("save"), "progress")?;
    assert!(publish(&player, &wasm, &out, Build::Production).is_err());
    assert_eq!(fs::read_to_string(out.join("save"))?, "progress");
    assert_eq!(fs::read_to_string(out.join("index.html"))?, html);
    fs::remove_file(out.join("save"))?;
    publish(&player, &wasm, &out, Build::Production)?;
    assert!(fs::read_to_string(out.join("index.html"))?.contains("Clouds"));
    fs::remove_dir_all(root)?;
    Ok(())
}
