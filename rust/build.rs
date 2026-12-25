fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=app.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        println!("cargo:rerun-if-changed=assets/NOTICE.txt");
        let version = [
            concat!("APP_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
            concat!("APP_MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
            concat!("APP_PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
            concat!("APP_VERSION=\"", env!("CARGO_PKG_VERSION"), "\""),
        ];
        embed_resource::compile("app.rc", version)
            .manifest_required()
            .expect("compile Windows resources");
        // Rasterize both palettes once at build time so the pane has a backdrop
        // immediately, even in an unoptimized debug build.
        println!("cargo:rerun-if-changed=assets/bay.svg");
        println!("cargo:rerun-if-changed=assets/night.css");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        for (name, style_sheet) in [
            ("day.png", None),
            (
                "night.png",
                Some(include_str!("assets/night.css").to_owned()),
            ),
        ] {
            use resvg::{tiny_skia, usvg};
            let tree = usvg::Tree::from_str(
                include_str!("assets/bay.svg"),
                &usvg::Options {
                    style_sheet,
                    ..Default::default()
                },
            )
            .unwrap();
            let mut pixels = tiny_skia::Pixmap::new(2000, 1400).unwrap();
            resvg::render(
                &tree,
                tiny_skia::Transform::from_scale(2., 2.),
                &mut pixels.as_mut(),
            );
            pixels.save_png(out.join(name)).unwrap();
        }
    }
}
