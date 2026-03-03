use std::io::Result;

fn main() -> Result<()> {
    let proto_files = &[
        "proto/game.proto",
        "proto/corepb.proto",
        "proto/userpb.proto",
        "proto/plantpb.proto",
        "proto/friendpb.proto",
        "proto/visitpb.proto",
        "proto/shoppb.proto",
        "proto/mallpb.proto",
        "proto/taskpb.proto",
        "proto/emailpb.proto",
        "proto/itempb.proto",
        "proto/notifypb.proto",
        "proto/qqvippb.proto",
        "proto/sharepb.proto",
        "proto/illustratedpb.proto",
        "proto/redpacketpb.proto",
    ];

    prost_build::Config::new()
        .btree_map(["."])
        .type_attribute(".", "#[derive(serde::Serialize, serde::Deserialize)]")
        .compile_protos(proto_files, &["proto/"])?;

    for f in proto_files {
        println!("cargo:rerun-if-changed={f}");
    }

    Ok(())
}
