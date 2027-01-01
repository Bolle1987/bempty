// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

fn main() {
    println!("cargo:rerun-if-changed=res/app.rc");
    println!("cargo:rerun-if-changed=res/app.manifest");
    println!("cargo:rerun-if-changed=res/bempty.ico");
    println!("cargo:rerun-if-changed=res/update.ico");
    let version = [
        concat!("APP_VERSION=", env!("CARGO_PKG_VERSION_MAJOR"), ",", env!("CARGO_PKG_VERSION_MINOR"), ",", env!("CARGO_PKG_VERSION_PATCH"), ",0"),
        concat!("APP_VERSION_TEXT=\"", env!("CARGO_PKG_VERSION"), "\""),
    ];
    embed_resource::compile("res/app.rc", version).manifest_required().expect("res/app.rc");
}
