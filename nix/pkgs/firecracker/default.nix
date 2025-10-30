{
  fetchFromGitHub,
  rustPlatform,
  pkgs,
}:

let
  mg-admin-spec = ./openapi/mg-admin-1.0.0-69e2d5.json;
  downstairs-repair-spec = ./openapi/downstairs-repair-1.0.0-178638.json;
  gateway-spec = ./openapi/gateway-3.0.0-dacda2.json;
  nexus-internal-spec = ./openapi/nexus-internal.json;
in

pkgs.firecracker.overrideAttrs (oldAttrs: rec {
  version = "1.14.0-crucible";
  src = ../../../.;
  doCheck = false;
  doInstallCheck = false;

  cargoDeps = rustPlatform.fetchCargoVendor {
    inherit src;
    hash = "sha256-igr350RhY2OfZWqCSAlFeyiJmNt/zW/eSpBxD07Wqw0=";
  };

  # For oxide openapi clients: Upstream oxide builds assume a workspace build
  # with relative folders, due to the way their OpenAPI proc-macros work. This isn't compatible
  # with a pure nix build. Patch in the openapi specs manually instead.
  postPatch = oldAttrs.postPatch + ''
    cp ${mg-admin-spec} $cargoDepsCopy/mg-admin-client-0.1.0/mg-admin.json
    cp ${downstairs-repair-spec} $cargoDepsCopy/repair-client-0.0.1/downstairs-repair.json
    cp ${gateway-spec} $cargoDepsCopy/gateway-client-0.1.0/gateway.json
    cp ${nexus-internal-spec} $cargoDepsCopy/nexus-client-0.1.0/nexus-internal.json

    substituteInPlace $cargoDepsCopy/mg-admin-client-0.1.0/src/lib.rs \
      --replace-fail '../openapi/mg-admin.json' 'mg-admin.json'
    substituteInPlace $cargoDepsCopy/repair-client-0.0.1/src/lib.rs \
      --replace-fail '../openapi/downstairs-repair/downstairs-repair-latest.json' 'downstairs-repair.json'
    substituteInPlace $cargoDepsCopy/gateway-client-0.1.0/src/lib.rs \
      --replace-fail '../../openapi/gateway/gateway-latest.json' 'gateway.json'
    substituteInPlace $cargoDepsCopy/nexus-client-0.1.0/src/lib.rs \
      --replace-fail '../../openapi/nexus-internal/nexus-internal-1.0.0-6d8ade.json' 'nexus-internal.json'
  '';

  env = {
    RUSTFLAGS = "--cfg tokio_unstable"; # Required for oxide-specific tokio runtime dependencies
    OPENSSL_LIB_DIR = "${pkgs.lib.getLib pkgs.openssl}/lib";
    OPENSSL_INCLUDE_DIR = "${pkgs.lib.getLib pkgs.openssl.dev}/include";

    # These are needed because the vergen environment variables get screwed up during the build
    # and we panic on upstairs start-up without it. Very much a hack.
    VERGEN_CARGO_DEBUG = "false";
    VERGEN_CARGO_OPT_LEVEL = "0";
  };
})
