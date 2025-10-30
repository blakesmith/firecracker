{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs =
    { nixpkgs, flake-utils, ... }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
      in
      {
        packages.default = pkgs.callPackage ./nix/pkgs/firecracker { };

        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            rustc
            cargo
            clippy
            firectl
            clang
            cmake
            rustfmt
            squashfsTools
            libseccomp
            libbfd
            linuxHeaders
            wget
          ];

          LIBCLANG_PATH = "${pkgs.lib.getLib pkgs.libclang}/lib";
          OPENSSL_LIB_DIR = "${pkgs.lib.getLib pkgs.openssl}/lib";
          OPENSSL_INCLUDE_DIR = "${pkgs.lib.getLib pkgs.openssl.dev}/include";

          shellHook = ''
            alias rustdoc='xdg-open ${pkgs.rustc.doc}/share/doc/docs/html/index.html'
          '';
        };
      }
    );
}
