use super::*;

fn fixture(wrap: u8) -> LayaAtlas {
    let json = format!(
        r#"{{"meta":{{"image":"page.png","scale":"2"}},"frames":{{
        "b.png":{{"frame":{{"x":0,"y":0,"w":20,"h":10}},"spriteSourceSize":{{"x":4,"y":2}},"sourceSize":{{"w":40,"h":20}}}},
        "a.png":{{"frame":{{"x":20,"y":0,"w":16,"h":8}},"spriteSourceSize":{{"x":8,"y":4}},"sourceSize":{{"w":40,"h":20}}}}
    }},"animation":{{"interval":50,"repeatDelay":25,"wrapMode":{wrap},"frameDelays":[10,20]}}}}"#
    );
    let (data, _) = parse(json.as_bytes()).unwrap();
    LayaAtlas {
        data: Arc::new(data),
        pages: vec![Handle::default()],
    }
}

#[test]
fn atlas_preserves_export_order_density_trim_and_independent_axis_sizing() {
    let atlas = fixture(0);
    assert_eq!(atlas.data.frames[0].rect, Rect::new(0., 0., 20., 10.));
    assert_eq!(atlas.data.frames[0].source, Vec2::new(20., 10.));
    assert_eq!(
        atlas.geometry(0, Vec2::new(80., 10.)),
        (Vec2::new(8., 1.), Vec2::new(40., 5.))
    );
    assert_eq!(
        atlas.geometry(1, Vec2::new(80., 10.)),
        (Vec2::new(16., 2.), Vec2::new(32., 4.))
    );
    assert!(parse(br#"{"frames":{},"meta":{"scale":0}}"#).is_err());
    assert!(parse(br#"{"frames":null}"#).is_err());
    let (data, pages) = parse(br#"{"frames":[],"meta":{}}"#).unwrap();
    assert_eq!(pages, vec![None]);
    assert_eq!(data.interval, 50.);
}

#[test]
fn frame_animation_obeys_reverse_delay_ping_pong_and_one_step_per_update() {
    let mut store = fairygui_core::ObjectStore::new();
    let owner = store.create(fairygui_core::package::ObjectType::Text);
    let mut player = InlineAtlasPlayer::new(owner, fixture(0), Vec2::new(20., 10.), None);
    assert!(!player.advance(0.03125));
    assert!(player.advance(0.03125));
    assert_eq!(player.frame, 1);
    assert!(!player.advance(0.0625));
    assert!(player.advance(0.03125));
    assert_eq!(player.frame, 0);
    let mut reverse = InlineAtlasPlayer::new(owner, fixture(1), Vec2::ONE, None);
    assert_eq!(reverse.frame, 1);
    assert!(reverse.advance(0.0625));
    assert_eq!(reverse.frame, 0);
    assert!(!reverse.advance(0.05));
    assert!(reverse.advance(0.03));
    assert_eq!(reverse.frame, 1);
    let mut ping = InlineAtlasPlayer::new(owner, fixture(2), Vec2::ONE, None);
    for expected in [1, 0, 1, 0, 1, 0] {
        assert!(ping.advance(10.));
        assert_eq!(ping.frame, expected);
    }
}

#[test]
fn atlas_loader_loads_real_png_dependencies_relative_to_the_atlas() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures").into(),
            ..default()
        },
    ))
    .init_asset::<Image>()
    .init_asset::<LayaAtlas>()
    .init_asset_loader::<LayaAtlasLoader>()
    .register_asset_loader(bevy::image::ImageLoader::new(
        bevy::image::CompressedImageFormats::NONE,
    ));
    let handle: Handle<LayaAtlas> = app
        .world()
        .resource::<AssetServer>()
        .load("inline-animation.atlas");
    let multi: Handle<LayaAtlas> = app
        .world()
        .resource::<AssetServer>()
        .load("nested/multi.atlas");
    let fallback: Handle<LayaAtlas> = app.world().resource::<AssetServer>().load("fallback.atlas");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        app.update();
        if [&handle, &multi, &fallback].into_iter().all(|handle| {
            app.world()
                .resource::<Assets<LayaAtlas>>()
                .get(handle)
                .is_some_and(|atlas| {
                    atlas.ready(|page| app.world().resource::<Assets<Image>>().contains(page))
                })
        }) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "atlas and its image dependency must load"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let atlas = app
        .world()
        .resource::<Assets<LayaAtlas>>()
        .get(&handle)
        .unwrap();
    assert_eq!(atlas.data.frames.len(), 2);
    let page = app
        .world()
        .resource::<Assets<Image>>()
        .get(&atlas.pages[0])
        .unwrap();
    assert_eq!(page.size(), UVec2::new(8, 4));
    assert_eq!(
        app.world()
            .resource::<AssetServer>()
            .get_path(atlas.pages[0].id())
            .unwrap()
            .path()
            .to_str(),
        Some("inline-animation.png")
    );
    assert_eq!(&page.data.as_ref().unwrap()[..4], &[255, 0, 0, 255]);
    let atlas = app
        .world()
        .resource::<Assets<LayaAtlas>>()
        .get(&multi)
        .unwrap();
    assert_eq!(atlas.pages.len(), 2);
    assert_ne!(atlas.pages[0], atlas.pages[1]);
    assert_eq!(atlas.data.frames[1].page, 1);
    assert_eq!(
        app.world()
            .resource::<AssetServer>()
            .get_path(atlas.pages[1].id())
            .unwrap()
            .path(),
        std::path::Path::new("nested/second.png")
    );
    let atlas = app
        .world()
        .resource::<Assets<LayaAtlas>>()
        .get(&fallback)
        .unwrap();
    assert_eq!(
        app.world()
            .resource::<AssetServer>()
            .get_path(atlas.pages[0].id())
            .unwrap()
            .path()
            .to_str(),
        Some("fallback.png")
    );
}

#[test]
fn playback_matches_2376_native_frame_animation_clock_states() {
    let mut store = fairygui_core::ObjectStore::new();
    let owner = store.create(fairygui_core::package::ObjectType::Text);
    let mut player = None;
    let mut cases = 0;
    let mut states = 0;
    for line in include_str!("../../tests/fixtures/atlas-animation-reference.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
    {
        let columns: Vec<_> = line.split_whitespace().collect();
        if columns[0] == "case" {
            let count: usize = columns[1].parse().unwrap();
            let data = AtlasData {
                scale: 1.,
                frames: vec![
                    AtlasFrame {
                        page: 0,
                        rect: Rect::new(0., 0., 8., 8.),
                        offset: Vec2::ZERO,
                        source: Vec2::splat(8.)
                    };
                    count
                ],
                wrap: columns[2].parse().unwrap(),
                interval: columns[3].parse().unwrap(),
                repeat_delay: columns[4].parse().unwrap(),
                delays: columns[5]
                    .split(',')
                    .map(|value| value.parse().unwrap())
                    .collect(),
            };
            player = Some(InlineAtlasPlayer::new(
                owner,
                LayaAtlas {
                    pages: vec![Handle::default()],
                    data: Arc::new(data),
                },
                Vec2::ONE,
                None,
            ));
            cases += 1;
        } else {
            let player = player.as_mut().unwrap();
            player.advance(columns[1].parse().unwrap());
            assert_eq!(
                player.frame,
                columns[2].parse::<usize>().unwrap(),
                "case {cases}, {line}"
            );
            assert_eq!(player.reversed, columns[3] == "1", "case {cases}, {line}");
            assert!(
                (player.elapsed - columns[4].parse::<f64>().unwrap()).abs() < 1e-6,
                "case {cases}, {line}"
            );
            states += 1;
        }
    }
    assert_eq!((cases, states), (108, 2376));
}

#[test]
fn array_index_keys_follow_javascript_enumeration_before_other_exported_names() {
    let raw = br#"{"frames":{
        "9":{"frame":{"x":9,"y":0,"w":2,"h":2}},
        "a":{"frame":{"x":1,"y":0,"w":2,"h":2}},
        "2":{"frame":{"x":2,"y":0,"w":2,"h":2}},
        "01":{"frame":{"x":3,"y":0,"w":2,"h":2}}
    }}"#;
    let (data, _) = parse(raw).unwrap();
    assert_eq!(
        data.frames
            .iter()
            .map(|frame| frame.rect.min.x)
            .collect::<Vec<_>>(),
        vec![2., 9., 1., 3.]
    );
}
