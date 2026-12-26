{
    description = "Template for KDE Plasma, and an optional development shell";

    inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

    outputs =
        { self, nixpkgs }:
        let
            systems = [
                "x86_64-linux"
                "aarch64-linux"
                "aarch64-darwin"
            ];
            # A flake may be pinned to any source revision between releases.
            version = builtins.concatStringsSep "." (
                builtins.match "([0-9]{4})([0-9]{2})([0-9]{2}).*" self.lastModifiedDate
            );
            app = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/package.nix {
                src = self;
                inherit version;
            };
        in
        {
            packages.x86_64-linux.default = app;
            checks.x86_64-linux.default = app;
            devShells = nixpkgs.lib.genAttrs systems (
                system:
                let
                    pkgs = nixpkgs.legacyPackages.${system};
                in
                {
                    default = pkgs.mkShell {
                        packages = [
                            pkgs.git
                            pkgs.prek
                            pkgs.rustup
                            pkgs.cargo-llvm-cov
                            pkgs.cargo-mutants
                            pkgs.llvmPackages_21.clang-tools
                        ]
                        ++ nixpkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
                            pkgs.cmake
                            pkgs.pkg-config
                            pkgs.cppcheck
                            pkgs.jq
                            pkgs.qt6.qtbase
                            pkgs.qt6.qtwayland
                            pkgs.qt6.qtsvg
                            pkgs.kdePackages.kstatusnotifieritem
                        ];
                    };
                }
            );
        };
}
