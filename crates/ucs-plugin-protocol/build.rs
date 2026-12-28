fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto_root = "../../proto";

    let proto_files = [
        "../../proto/ucs/plugin/v1/plugin.proto",
        "../../proto/ucs/plugin/v1/capability.proto",
        "../../proto/ucs/plugin/v1/lifecycle.proto",
        "../../proto/ucs/plugin/v1/account.proto",
        "../../proto/ucs/plugin/v1/auth.proto",
        "../../proto/ucs/plugin/v1/common.proto",
        "../../proto/ucs/plugin/v1/conversation.proto",
        "../../proto/ucs/plugin/v1/message.proto",
        "../../proto/ucs/plugin/v1/event.proto",
        "../../proto/ucs/plugin/v1/command.proto",
        "../../proto/ucs/plugin/v1/response.proto",
        "../../proto/ucs/plugin/v1/envelope.proto",
    ];

    println!("cargo:rerun-if-changed={proto_root}");

    tonic_prost_build::configure()
        .build_server(true)
        .build_client(true)
        .compile_protos(&proto_files, &[proto_root])?;

    Ok(())
}
