fn main() {
    let protoc = protoc_bin_vendored::protoc_bin_path().expect("failed to locate bundled protoc");
    std::env::set_var("PROTOC", protoc);

    tonic_build::configure()
        .compile_protos(&["proto/internal.proto"], &["proto"])
        .expect("failed to compile gRPC protos");

    println!("cargo:rerun-if-changed=proto/internal.proto");
    println!("cargo:rerun-if-changed=build.rs");
}
